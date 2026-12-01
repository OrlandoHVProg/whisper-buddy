import AVFoundation
import CoreMedia
import Foundation
import Speech

private let framesPerChunk = 1_600

private struct Span: Encodable, Sendable {
    let text: String
    let start_ms: Int
    let end_ms: Int
}

private struct Event: Encodable, Sendable {
    let engine: String
    let lang: String
    let track: String
    let kind: String
    let text: String
    let start_ms: Int
    let end_ms: Int
    let observed_ms: Double
    let spans: [Span]
}

private enum Variant: String {
    case fast = "apple"
    case balanced = "apple-balanced"

    func transcriber(locale: Locale) -> SpeechTranscriber {
        let preset = SpeechTranscriber.Preset.timeIndexedProgressiveTranscription
        guard self == .balanced else { return SpeechTranscriber(locale: locale, preset: preset) }
        return SpeechTranscriber(
            locale: locale,
            transcriptionOptions: preset.transcriptionOptions,
            reportingOptions: preset.reportingOptions.subtracting([.fastResults]),
            attributeOptions: preset.attributeOptions
        )
    }
}

private enum BenchmarkError: LocalizedError {
    case usage
    case unsupportedLocale(String)
    case missingAssets(String)
    case incompatibleAudio(String)
    case mismatchedTrackDurations
    case oversizedPCM

    var errorDescription: String? {
        switch self {
        case .usage: return "Usage: apple-benchmark [--balanced] <fixture-directory> [es|en]"
        case .unsupportedLocale(let identifier): return "Unsupported Apple locale: \(identifier)"
        case .missingAssets(let identifier): return "Missing installed Apple model: \(identifier)"
        case .incompatibleAudio(let description): return "Expected compatible mono 16 kHz PCM WAV audio: \(description)"
        case .mismatchedTrackDurations: return "The mic and remote WAV durations must match"
        case .oversizedPCM: return "The PCM file is too large for this benchmark"
        }
    }
}

private func log(_ value: String) {
    FileHandle.standardError.write(Data((value + "\n").utf8))
}

private func milliseconds(_ stamp: CMTime) -> Int {
    let seconds = stamp.seconds
    return seconds.isFinite ? Int((1_000 * seconds).rounded()) : 0
}

private func elapsed(from start: UInt64) -> Double {
    Double(DispatchTime.now().uptimeNanoseconds - start) / 1_000_000
}

private struct Track {
    let name: String
    let transcriber: SpeechTranscriber
    let analyzer: SpeechAnalyzer
    let inputs: [AnalyzerInput]
    let continuation: AsyncStream<AnalyzerInput>.Continuation
    let frameCount: Int

    static func load(name: String, url: URL, locale: Locale, variant: Variant) async throws -> Track {
        let transcriber = variant.transcriber(locale: locale)
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        let formats = await transcriber.availableCompatibleAudioFormats
        let nativeFile = try AVAudioFile(forReading: url)
        let native = nativeFile.fileFormat
        guard native.sampleRate == 16_000, native.channelCount == 1, native.commonFormat == .pcmFormatInt16 else {
            throw BenchmarkError.incompatibleAudio(url.lastPathComponent)
        }

        let compatible = formats.filter { format in
            format.sampleRate == native.sampleRate && format.channelCount == native.channelCount
        }
        guard let format = compatible.first(where: { $0 == native }) ?? compatible.first else {
            throw BenchmarkError.incompatibleAudio("Apple formats: \(formats)")
        }

        // AVAudioFile converts to the analyzer's PCM representation without changing
        // the sample rate or timestamps of the already mono 16 kHz fixture.
        let file = try AVAudioFile(forReading: url, commonFormat: format.commonFormat, interleaved: format.isInterleaved)
        guard file.length > 0, file.length <= Int64(Int32.max), file.processingFormat == format else {
            throw BenchmarkError.incompatibleAudio(file.processingFormat.description)
        }
        var offset = 0
        var inputs = [AnalyzerInput]()
        while offset < Int(file.length) {
            let count = AVAudioFrameCount(min(framesPerChunk, Int(file.length) - offset))
            guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: count) else {
                throw BenchmarkError.oversizedPCM
            }
            try file.read(into: buffer, frameCount: count)
            guard buffer.frameLength > 0 else {
                throw BenchmarkError.incompatibleAudio("Premature end of \(url.lastPathComponent)")
            }
            let start = CMTime(value: Int64(offset), timescale: 16_000)
            inputs.append(AnalyzerInput(buffer: buffer, bufferStartTime: start))
            offset += Int(buffer.frameLength)
        }

        try await analyzer.prepareToAnalyze(in: format)
        let (stream, continuation) = AsyncStream<AnalyzerInput>.makeStream()
        try await analyzer.start(inputSequence: stream)
        return Track(name: name, transcriber: transcriber, analyzer: analyzer, inputs: inputs, continuation: continuation, frameCount: offset)
    }

    func results(language: String, variant: Variant, since start: UInt64) async throws -> [Event] {
        var events = [Event]()
        for try await result in transcriber.results {
            let observed = elapsed(from: start)
            let text = result.text
            let spans = text.runs.compactMap { run -> Span? in
                guard let range = run.audioTimeRange else { return nil }
                return Span(
                    text: String(text[run.range].characters),
                    start_ms: milliseconds(range.start),
                    end_ms: milliseconds(range.end)
                )
            }
            events.append(Event(
                engine: variant.rawValue,
                lang: language,
                track: name,
                kind: result.isFinal ? "final" : "partial",
                text: String(text.characters),
                start_ms: milliseconds(result.range.start),
                end_ms: milliseconds(result.range.end),
                observed_ms: observed,
                spans: spans
            ))
        }
        return events
    }
}

private func run(language: String, variant: Variant, directory: URL) async throws -> [Event] {
    let languageID = language == "en" ? "en-US" : "es-ES"
    guard let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale(identifier: languageID)) else {
        throw BenchmarkError.unsupportedLocale(languageID)
    }
    let probe = variant.transcriber(locale: locale)
    let available = await SpeechTranscriber.installedLocales
    let status = await AssetInventory.status(forModules: [probe])
    log("\(languageID) asset status \(status), installed \(available.map(\.identifier))")
    if status != .installed {
        if let request = try await AssetInventory.assetInstallationRequest(supporting: [probe]) {
            log("\(languageID) resolving asset reservation")
            try await request.downloadAndInstall()
        }
        guard await AssetInventory.status(forModules: [probe]) == .installed else {
            throw BenchmarkError.missingAssets(languageID)
        }
    }
    let preparedAt = DispatchTime.now().uptimeNanoseconds
    let mic = try await Track.load(name: "mic", url: directory.appendingPathComponent("\(language)-mic.wav"), locale: locale, variant: variant)
    let remote = try await Track.load(name: "remote", url: directory.appendingPathComponent("\(language)-remote.wav"), locale: locale, variant: variant)
    guard mic.frameCount == remote.frameCount, mic.inputs.count == remote.inputs.count else {
        throw BenchmarkError.mismatchedTrackDurations
    }

    let clock = ContinuousClock()
    let firstTick = clock.now
    let origin = DispatchTime.now().uptimeNanoseconds
    let preparation = elapsed(from: preparedAt)
    log("\(languageID), preheated: \(Int(preparation)) ms, \(mic.frameCount) frames per track")
    async let micResults = mic.results(language: language, variant: variant, since: origin)
    async let remoteResults = remote.results(language: language, variant: variant, since: origin)
    var maximumFeedLag = 0.0

    // Deliver each block after the time needed to acquire it from a live source.
    var framesSent = 0
    for (left, right) in zip(mic.inputs, remote.inputs) {
        framesSent += Int(left.buffer.frameLength)
        let target = Double(framesSent) / 16.0
        try await clock.sleep(until: firstTick.advanced(by: .nanoseconds(Int64(framesSent) * 62_500)), tolerance: .milliseconds(1))
        maximumFeedLag = max(maximumFeedLag, elapsed(from: origin) - target)
        mic.continuation.yield(left)
        remote.continuation.yield(right)
    }
    mic.continuation.finish()
    remote.continuation.finish()

    async let micFinish: Void = mic.analyzer.finalizeAndFinishThroughEndOfInput()
    async let remoteFinish: Void = remote.analyzer.finalizeAndFinishThroughEndOfInput()
    _ = try await (micFinish, remoteFinish)
    let pair = try await (micResults, remoteResults)
    let events = (pair.0 + pair.1).sorted { $0.observed_ms < $1.observed_ms }
    let elapsedTotal = elapsed(from: origin)
    log("\(languageID), two analyzers: \(events.count) events, maximum pacing lag \(Int(maximumFeedLag.rounded())) ms, wall \(Int(elapsedTotal.rounded())) ms")
    return events
}

@main
private struct Benchmark {
    static func main() async {
        do {
            var args = Array(CommandLine.arguments.dropFirst())
            let variant: Variant = args.first == "--balanced" ? .balanced : .fast
            if variant == .balanced { args.removeFirst() }
            guard (1...2).contains(args.count), args.count < 2 || ["es", "en"].contains(args[1]) else {
                throw BenchmarkError.usage
            }
            let fixture = URL(fileURLWithPath: args[0], isDirectory: true)
            let languages = args.count == 2 ? [args[1]] : ["es", "en"]
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
            for language in languages {
                let events = try await run(language: language, variant: variant, directory: fixture)
                for event in events {
                    let encoded = try encoder.encode(event)
                    FileHandle.standardOutput.write(encoded)
                    FileHandle.standardOutput.write(Data([10]))
                }
            }
        } catch {
            log("Apple benchmark failed: \(error.localizedDescription) [\(error)]")
            exit(1)
        }
    }
}
