//! Lazy loading of the bundled ONNX Runtime shared library.
//!
//! `ort` is built with `load-dynamic`: no ONNX Runtime code is linked into the
//! executable. The official Microsoft library (staged by
//! `scripts/fetch-onnxruntime.mjs` and bundled next to the app) is loaded the
//! first time a local ONNX model is used.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Absolute candidate paths to the ONNX Runtime shared library, in priority order.
fn library_candidates(exe_dir: &Path) -> impl Iterator<Item = PathBuf> {
    [
        exe_dir.join("../Resources/libonnxruntime.dylib"),
        // Developer ID packages sign the nested library in Contents/Frameworks.
        exe_dir.join("../Frameworks/libonnxruntime.dylib"),
        exe_dir.join("libonnxruntime.dylib"),
        #[cfg(any(debug_assertions, test))]
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ort/libonnxruntime.dylib"),
    ]
    .into_iter()
}

/// Load the bundled ONNX Runtime library. Must be called before any other `ort`
/// API. Safe to call repeatedly; the outcome of the first call is cached.
pub fn ensure_loaded() -> Result<(), String> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    INIT.get_or_init(|| {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Cannot locate executable: {}", e))?;
        let exe_dir = exe
            .parent()
            .ok_or("Executable has no parent directory")?;

        let library = library_candidates(exe_dir)
            .find(|p| p.exists())
            .ok_or_else(|| {
                let searched = library_candidates(exe_dir)
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "ONNX Runtime not found. Looked in: {} — reinstall WhisperBuddy to restore it",
                    searched
                )
            })?;

        ort::init_from(&library)
            .map_err(|e| format!("Failed to load ONNX Runtime from {}: {}", library.display(), e))?
            .commit();
        log::info!("ONNX Runtime loaded from {}", library.display());
        Ok(())
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_the_library_in_both_mac_package_layouts() {
        let base = Path::new("/Example.app/Contents/MacOS");
        let mut paths = library_candidates(base);
        assert_eq!(paths.next().unwrap(), base.join("../Resources/libonnxruntime.dylib"));
        assert_eq!(paths.next().unwrap(), base.join("../Frameworks/libonnxruntime.dylib"));
    }
}
