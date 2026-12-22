fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_whisperbuddy_macos_integrations();
    }

    tauri_build::build();
}

fn build_whisperbuddy_macos_integrations() {
    use std::{env, path::PathBuf, process::Command};

    let sources = [
        ("whisperbuddy", "integrations_macos"),
        ("whisperbuddy", "overlay_macos"),
        ("whisperbuddy", "summary_pdf_macos"),
        ("credentials", "macos_broker_check"),
    ];
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let archive = out.join("libwhisperbuddy_macos.a");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        other => panic!("Unsupported macOS target: {other:?}"),
    };
    let minimum = env::var("MACOSX_DEPLOYMENT_TARGET").unwrap_or_else(|_| "14.2".into());
    let objects = sources.map(|(directory, name)| {
        let source = format!("src/{directory}/{name}.m");
        let object = out.join(format!("{name}.o"));
        let status = Command::new("xcrun")
            .args([
                "--sdk",
                "macosx",
                "clang",
                "-arch",
                arch,
                "-fobjc-arc",
                "-fblocks",
            ])
            .arg(format!("-mmacosx-version-min={minimum}"))
            .args(["-O2", "-c", &source, "-o"])
            .arg(&object)
            .status()
            .expect("could not run macOS clang");
        assert!(status.success(), "could not compile {source}");
        println!("cargo:rerun-if-changed={source}");
        object
    });
    // Replace any old archive so a previous member cannot keep an obsolete symbol.
    if archive.exists() {
        std::fs::remove_file(&archive).expect("could not replace the macOS integrations archive");
    }
    let status = Command::new("xcrun")
        .args(["--sdk", "macosx", "ar", "crs"])
        .arg(&archive)
        .args(&objects)
        .status()
        .expect("could not run macOS ar");
    assert!(status.success(), "could not archive macOS integrations");

    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    println!("cargo:rerun-if-changed=src/credentials/macos_broker_signing.h");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=whisperbuddy_macos");
    for framework in [
        "AppKit",
        "Foundation",
        "CoreGraphics",
        "CoreML",
        "CoreMedia",
        "CoreVideo",
        "CoreText",
        "EventKit",
        "ImageIO",
        "NaturalLanguage",
        "PDFKit",
        "Security",
        "Vision",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    println!("cargo:rustc-link-lib=framework=ScreenCaptureKit");
}
