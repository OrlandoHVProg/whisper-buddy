import AVFoundation
import CoreAudio
import Foundation

struct FixtureError: LocalizedError {
    let errorDescription: String?

    init(_ message: String) {
        errorDescription = message
    }
}

func requireSuccess(_ status: OSStatus, _ operation: String) throws {
    guard status == noErr else { throw FixtureError("\(operation): Core Audio devolvió \(status)") }
}

func audioDevices() throws -> [AudioDeviceID] {
    var property = AudioObjectPropertyAddress(
        mSelector: kAudioHardwarePropertyDevices, mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    let system = AudioObjectID(kAudioObjectSystemObject)
    var size: UInt32 = 0
    try requireSuccess(AudioObjectGetPropertyDataSize(system, &property, 0, nil, &size), "Enumerar dispositivos")
    guard size >= MemoryLayout<AudioDeviceID>.size else { return [] }
    var devices = [AudioDeviceID](repeating: 0, count: Int(size) / MemoryLayout<AudioDeviceID>.size)
    let status = devices.withUnsafeMutableBytes { buffer in
        AudioObjectGetPropertyData(system, &property, 0, nil, &size, buffer.baseAddress!)
    }
    try requireSuccess(status, "Leer dispositivos")
    return Array(devices.prefix(Int(size) / MemoryLayout<AudioDeviceID>.size))
}

func name(of device: AudioDeviceID) throws -> String {
    var property = AudioObjectPropertyAddress(
        mSelector: kAudioObjectPropertyName, mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain
    )
    var value: Unmanaged<CFString>?
    var size = UInt32(MemoryLayout.size(ofValue: value))
    try requireSuccess(AudioObjectGetPropertyData(device, &property, 0, nil, &size, &value), "Leer nombre")
    guard let value else { throw FixtureError("Dispositivo sin nombre: \(device)") }
    return value.takeRetainedValue() as String
}

func hasOutput(_ device: AudioDeviceID) -> Bool {
    var property = AudioObjectPropertyAddress(
        mSelector: kAudioDevicePropertyStreams, mScope: kAudioObjectPropertyScopeOutput,
        mElement: kAudioObjectPropertyElementMain
    )
    var size: UInt32 = 0
    return AudioObjectGetPropertyDataSize(device, &property, 0, nil, &size) == noErr && size > 0
}

final class Player {
    private let file: AVAudioFile
    private let engine = AVAudioEngine()
    private let node = AVAudioPlayerNode()

    init(path: String, device: AudioDeviceID) throws {
        file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
        guard let unit = engine.outputNode.audioUnit else { throw FixtureError("No hay unidad de salida") }
        var id = device
        let size = UInt32(MemoryLayout.size(ofValue: id))
        try requireSuccess(
            AudioUnitSetProperty(unit, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &id, size),
            "Seleccionar salida \(device)"
        )
        engine.attach(node)
        engine.connect(node, to: engine.mainMixerNode, format: file.processingFormat)
        try engine.start()
    }

    func play(at time: AVAudioTime, start: Double, duration: Double?) throws -> Double {
        let rate = file.processingFormat.sampleRate
        let frame = AVAudioFramePosition(start * rate)
        guard frame < file.length else { throw FixtureError("El inicio queda fuera del WAV") }
        let remaining = file.length - frame
        let count = duration.map { min(remaining, AVAudioFramePosition($0 * rate)) } ?? remaining
        guard count > 0, count <= AVAudioFramePosition(UInt32.max) else {
            throw FixtureError("Duración fuera del intervalo admitido")
        }
        node.scheduleSegment(file, startingFrame: frame, frameCount: AVAudioFrameCount(count), at: nil)
        node.play(at: time)
        return Double(count) / rate
    }
}

func run() throws {
    let arguments = Array(CommandLine.arguments.dropFirst())
    let devices = try audioDevices().filter(hasOutput).map { (id: $0, name: try name(of: $0)) }
    if arguments == ["--list"] {
        for device in devices { print(device.name) }
        return
    }
    guard (3...5).contains(arguments.count) else {
        throw FixtureError("Uso: whisperbuddy-play-tracks --list | <directorio WAVs> <salida mic> <salida remota> [inicio segundos] [duración segundos]")
    }
    let directory = URL(fileURLWithPath: arguments[0])
    let names = Array(arguments[1...2])
    guard names[0] != names[1] else { throw FixtureError("Elige dos dispositivos de salida distintos") }
    let selected = try names.map { requested in
        let matching = devices.filter { $0.name == requested }
        guard matching.count == 1 else { throw FixtureError("La salida «\(requested)» no es única o no existe") }
        return matching[0].id
    }
    let times = try arguments.dropFirst(3).map { argument in
        guard let seconds = Double(argument), seconds.isFinite, (0...3600).contains(seconds) else {
            throw FixtureError("El tiempo debe estar entre 0 y 3600 segundos")
        }
        return seconds
    }
    let start = times.first ?? 0
    let duration = times.count == 2 ? times[1] : nil
    let files = ["mic.wav", "remote.wav"]
    let players = try zip(files, selected).map { file, device in
        try Player(path: directory.appendingPathComponent(file).path, device: device)
    }
    let delay = 1.0
    let startTimestamp = Date().timeIntervalSince1970 + delay
    let time = AVAudioTime(hostTime: mach_absolute_time() + AVAudioTime.hostTime(forSeconds: delay))
    let lengths = try players.map { try $0.play(at: time, start: start, duration: duration) }
    let status = String(format: "%.6f", startTimestamp)
    print("Micrófono → \(names[0]); remoto → \(names[1]). Inicio en un segundo (Unix \(status)).")
    fflush(stdout)
    withExtendedLifetime(players) {
        Thread.sleep(forTimeInterval: (lengths.max() ?? 0) + 1.2)
    }
}

do {
    try run()
} catch {
    FileHandle.standardError.write(Data("\(error.localizedDescription)\n".utf8))
    exit(EXIT_FAILURE)
}
