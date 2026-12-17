#[path = "build/ffmpeg.rs"]
mod ffmpeg;
#[path = "build/onnxruntime.rs"]
mod onnxruntime;

fn main() {
    // GPU Acceleration Detection and Build Guidance
    detect_and_report_gpu_capabilities();

    #[cfg(target_os = "macos")]
    {
        println!("cargo:rustc-link-lib=framework=AVFoundation");
        println!("cargo:rustc-link-lib=framework=Cocoa");
        println!("cargo:rustc-link-lib=framework=Foundation");

        // Let the enhanced_macos crate handle its own Swift compilation
        // The swift-rs crate build will be handled in the enhanced_macos crate's build.rs
    }

    // Download and bundle FFmpeg binary at build-time to eliminate runtime download delays
    ffmpeg::ensure_ffmpeg_binary();
    onnxruntime::ensure_onnxruntime_runtime();

    #[cfg(target_os = "windows")]
    stage_dev_runtime_resources();

    tauri_build::build()
}

/// `tauri dev` does not copy Windows bundle resources or `externalBin` binaries
/// into the target directory, but the app loads them relative to its own
/// executable. Stage the Python-free runtime pieces next to the dev executable
/// so `pnpm tauri:dev` behaves like the bundled app:
/// - `ffmpeg.exe` (runtime looks up `ffmpeg.exe`, not the targeted externalBin name)
/// - `templates/*.json` (summary templates directory)
#[cfg(target_os = "windows")]
fn stage_dev_runtime_resources() {
    use std::path::{Path, PathBuf};

    let (Ok(manifest_dir), Ok(out_dir)) = (
        std::env::var("CARGO_MANIFEST_DIR"),
        std::env::var("OUT_DIR"),
    ) else {
        return;
    };
    let manifest_dir = PathBuf::from(manifest_dir);
    // OUT_DIR = <target>/<profile>/build/<pkg>-<hash>/out, so the directory
    // holding the built executable is three levels up.
    let Some(exe_dir) = Path::new(&out_dir).ancestors().nth(3).map(Path::to_path_buf) else {
        return;
    };

    let ffmpeg_source = manifest_dir
        .join("binaries")
        .join("ffmpeg-x86_64-pc-windows-msvc.exe");
    let ffmpeg_target = exe_dir.join("ffmpeg.exe");
    if !stage_file(&ffmpeg_source, &ffmpeg_target) {
        println!(
            "cargo:warning=Failed to stage ffmpeg.exe next to the executable at {}",
            ffmpeg_target.display()
        );
    }

    let templates_source = manifest_dir.join("templates");
    let templates_target = exe_dir.join("templates");
    if let Ok(entries) = std::fs::read_dir(&templates_source) {
        if let Err(error) = std::fs::create_dir_all(&templates_target) {
            println!(
                "cargo:warning=Failed to create templates directory at {}: {error}",
                templates_target.display()
            );
            return;
        }
        for entry in entries.flatten() {
            let source = entry.path();
            if source.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let target = templates_target.join(entry.file_name());
            if !stage_file(&source, &target) {
                println!(
                    "cargo:warning=Failed to stage template {} next to the executable",
                    target.display()
                );
            }
        }
    }
}

/// Copy `source` to `target` unless `target` already has the same length and
/// is at least as new as `source`. Returns false only when the copy failed.
/// Avoids re-copying ~100 MB (ffmpeg, ONNX Runtime DLLs) on every build-script
/// run when nothing changed.
pub(crate) fn stage_file(source: &std::path::Path, target: &std::path::Path) -> bool {
    if let (Ok(source_meta), Ok(target_meta)) =
        (std::fs::metadata(source), std::fs::metadata(target))
    {
        let same_len = source_meta.len() == target_meta.len();
        let target_is_current = match (source_meta.modified(), target_meta.modified()) {
            (Ok(source_time), Ok(target_time)) => target_time >= source_time,
            _ => false,
        };
        if same_len && target_is_current {
            return true;
        }
    }
    std::fs::copy(source, target).is_ok()
}

/// Detects GPU acceleration capabilities and provides build guidance
fn detect_and_report_gpu_capabilities() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    println!("cargo:warning=🚀 Building Meetily for: {}", target_os);

    match target_os.as_str() {
        "macos" => {
            println!("cargo:warning=✅ macOS: Metal GPU acceleration ENABLED by default");
            #[cfg(feature = "coreml")]
            println!("cargo:warning=✅ CoreML acceleration ENABLED");
        }
        "windows" => {
            if cfg!(feature = "cuda") {
                println!("cargo:warning=✅ Windows: CUDA GPU acceleration ENABLED");
            } else if cfg!(feature = "vulkan") {
                println!("cargo:warning=✅ Windows: Vulkan GPU acceleration ENABLED");
            } else if cfg!(feature = "openblas") {
                println!("cargo:warning=✅ Windows: OpenBLAS CPU optimization ENABLED");
            } else {
                println!("cargo:warning=⚠️  Windows: Using CPU-only mode (no GPU or BLAS acceleration)");
                println!("cargo:warning=💡 For NVIDIA GPU: cargo build --release --features cuda");
                println!("cargo:warning=💡 For AMD/Intel GPU: cargo build --release --features vulkan");
                println!("cargo:warning=💡 For CPU optimization: cargo build --release --features openblas");

                // Try to detect NVIDIA GPU
                if which::which("nvidia-smi").is_ok() {
                    println!("cargo:warning=🎯 NVIDIA GPU detected! Consider rebuilding with --features cuda");
                }
            }
        }
        "linux" => {
            if cfg!(feature = "cuda") {
                println!("cargo:warning=✅ Linux: CUDA GPU acceleration ENABLED");
            } else if cfg!(feature = "vulkan") {
                println!("cargo:warning=✅ Linux: Vulkan GPU acceleration ENABLED");
            } else if cfg!(feature = "hipblas") {
                println!("cargo:warning=✅ Linux: AMD ROCm (HIP) acceleration ENABLED");
            } else if cfg!(feature = "openblas") {
                println!("cargo:warning=✅ Linux: OpenBLAS CPU optimization ENABLED");
            } else {
                println!("cargo:warning=⚠️  Linux: Using CPU-only mode (no GPU or BLAS acceleration)");
                println!("cargo:warning=💡 For NVIDIA GPU: cargo build --release --features cuda");
                println!("cargo:warning=💡 For AMD GPU: cargo build --release --features hipblas");
                println!("cargo:warning=💡 For other GPUs: cargo build --release --features vulkan");
                println!("cargo:warning=💡 For CPU optimization: cargo build --release --features openblas");

                // Try to detect NVIDIA GPU
                if which::which("nvidia-smi").is_ok() {
                    println!("cargo:warning=🎯 NVIDIA GPU detected! Consider rebuilding with --features cuda");
                }

                // Try to detect AMD GPU
                if which::which("rocm-smi").is_ok() {
                    println!("cargo:warning=🎯 AMD GPU detected! Consider rebuilding with --features hipblas");
                }
            }
        }
        _ => {
            println!("cargo:warning=ℹ️  Unknown platform: {}", target_os);
        }
    }

    // Performance guidance
    if !cfg!(feature = "cuda") && !cfg!(feature = "vulkan") && !cfg!(feature = "hipblas") && !cfg!(feature = "openblas") && target_os != "macos" {
        println!("cargo:warning=📊 Performance: CPU-only builds are significantly slower than GPU/BLAS builds");
        println!("cargo:warning=📚 See README.md for GPU/BLAS setup instructions");
    }
}
