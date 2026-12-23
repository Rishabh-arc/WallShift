//! Thumbnail and preview cache, plus an image dimension probe.
//!
//! Small JPEG copies are stored under `%LOCALAPPDATA%\WallShift\thumbs`,
//! keyed by image ID and modification time. Originals are only read.

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, OnceLock};

use crate::scanner::ImageEntry;

/// Longest edge of a thumbnail in pixels.
pub const THUMB_MAX_EDGE: u32 = 480;

/// Longest edge of the preview shown on the dashboard and in the detail panel.
/// Kept well below 4K on purpose: decoding a full wallpaper into the webview
/// costs tens of megabytes of memory for every visible image.
pub const PREVIEW_MAX_EDGE: u32 = 1280;

const JPEG_QUALITY: u8 = 80;

/// At most this many images are decoded at the same time. The collection grid
/// requests many thumbnails at once; decoding every 4K image in parallel spiked
/// CPU and memory.
const MAX_PARALLEL_DECODES: usize = 2;

struct DecodeGate {
    active: Mutex<usize>,
    ready: Condvar,
}

static DECODE_GATE: OnceLock<DecodeGate> = OnceLock::new();

struct GateGuard;

impl Drop for GateGuard {
    fn drop(&mut self) {
        if let Some(gate) = DECODE_GATE.get() {
            let mut active = gate.active.lock().unwrap_or_else(|e| e.into_inner());
            *active = active.saturating_sub(1);
            gate.ready.notify_one();
        }
    }
}

fn enter_decode_gate() -> GateGuard {
    let gate = DECODE_GATE.get_or_init(|| DecodeGate {
        active: Mutex::new(0),
        ready: Condvar::new(),
    });
    let mut active = gate.active.lock().unwrap_or_else(|e| e.into_inner());
    while *active >= MAX_PARALLEL_DECODES {
        active = gate.ready.wait(active).unwrap_or_else(|e| e.into_inner());
    }
    *active += 1;
    GateGuard
}

/// Decode an image by its content, not by its file extension.
///
/// Some files are named `.png` but contain JPEG data. `image::open` trusts the
/// extension and fails on them, so their preview was missing. `with_guessed_format`
/// reads the file header instead.
pub fn decode_image(path: &str) -> Result<image::DynamicImage, String> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| format!("could not open {path}: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("could not read {path}: {e}"))?;
    reader
        .decode()
        .map_err(|e| format!("could not decode {path}: {e}"))
}

/// Return the path of the cached thumbnail for `image`, generating it on the
/// first call. Errors on a missing or corrupt file; never panics.
pub fn ensure_thumb(image: &ImageEntry) -> Result<PathBuf, String> {
    ensure_scaled(image, THUMB_MAX_EDGE, "")
}

/// Return the path of the cached mid-size preview for `image`, generating it
/// on the first call.
pub fn ensure_preview(image: &ImageEntry) -> Result<PathBuf, String> {
    ensure_scaled(image, PREVIEW_MAX_EDGE, "-preview")
}

fn ensure_scaled(image: &ImageEntry, max_edge: u32, suffix: &str) -> Result<PathBuf, String> {
    if !Path::new(&image.path).exists() {
        return Err(format!("image file is missing: {}", image.path));
    }
    let dir = crate::paths::thumbs_dir();
    let target = target_path(&dir, image, suffix);
    if target.exists() {
        return Ok(target);
    }

    let _permit = enter_decode_gate();
    // Another request may have written the same cache file while we waited.
    if target.exists() {
        return Ok(target);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create thumbnail folder: {e}"))?;

    let decoded = decode_image(&image.path)?;
    // Convert to RGB before JPEG encoding: PNG files with an alpha channel or
    // 16-bit samples cannot be written as JPEG as-is.
    let thumb = image::DynamicImage::ImageRgb8(decoded.thumbnail(max_edge, max_edge).to_rgb8());

    let mut buffer: Vec<u8> = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buffer, JPEG_QUALITY);
    encoder
        .encode_image(&thumb)
        .map_err(|e| format!("could not encode thumbnail for {}: {e}", image.path))?;

    let tmp = target.with_extension("jpg.tmp");
    std::fs::write(&tmp, &buffer).map_err(|e| format!("could not write thumbnail: {e}"))?;
    std::fs::rename(&tmp, &target).map_err(|e| format!("could not finalize thumbnail: {e}"))?;
    Ok(target)
}

fn target_path(dir: &Path, image: &ImageEntry, suffix: &str) -> PathBuf {
    dir.join(format!(
        "{:016x}-{}{}.jpg",
        image.id, image.modified, suffix
    ))
}

/// Pixel size read from the file header only, without decoding pixels.
pub fn dimensions(image: &ImageEntry) -> Option<(u32, u32)> {
    image::ImageReader::open(&image.path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wallshift-thumb-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn entry(path: &Path) -> ImageEntry {
        ImageEntry {
            id: crate::scanner::image_id(path),
            path: path.to_string_lossy().into_owned(),
            folder: String::new(),
            file_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            size: 0,
            modified: 1,
            format: path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_lowercase(),
        }
    }

    #[test]
    fn thumb_is_generated_cached_and_bounded() {
        let dir = temp_dir("bounded");
        let file = dir.join("wide.png");
        let img = image::RgbImage::from_pixel(1600, 900, image::Rgb([40, 80, 120]));
        img.save(&file).unwrap();

        let thumb_path = ensure_thumb(&entry(&file)).expect("thumbnail");
        assert!(thumb_path.exists());
        let (w, h) = image::image_dimensions(&thumb_path).unwrap();
        assert!(w.max(h) <= THUMB_MAX_EDGE, "thumbnail {w}x{h} too large");
        assert_eq!(w, 480);
        assert_eq!(h, 270);

        let m1 = std::fs::metadata(&thumb_path).unwrap().modified().unwrap();
        let second = ensure_thumb(&entry(&file)).unwrap();
        let m2 = std::fs::metadata(&second).unwrap().modified().unwrap();
        assert_eq!(thumb_path, second);
        assert_eq!(m1, m2, "cached thumbnail must not be rewritten");
    }

    #[test]
    fn thumb_returns_error_for_corrupt_image() {
        let dir = temp_dir("corrupt");
        let file = dir.join("bad.jpg");
        std::fs::write(&file, b"oops").unwrap();
        assert!(ensure_thumb(&entry(&file)).is_err());
    }

    #[test]
    fn dimensions_reads_size_without_full_decode() {
        let dir = temp_dir("dims");
        let file = dir.join("small.png");
        let img = image::RgbImage::from_pixel(300, 200, image::Rgb([1, 2, 3]));
        img.save(&file).unwrap();
        assert_eq!(dimensions(&entry(&file)), Some((300, 200)));
    }

    #[test]
    fn thumb_handles_alpha_and_mislabeled_extension() {
        let dir = temp_dir("robust");

        // PNG with an alpha channel (must still encode as JPEG).
        let rgba = dir.join("alpha.png");
        image::RgbaImage::from_pixel(1200, 800, image::Rgba([10, 20, 30, 0]))
            .save(&rgba)
            .unwrap();
        assert!(ensure_thumb(&entry(&rgba)).is_ok());

        // JPEG bytes stored under a .png name.
        let jpg = dir.join("photo.jpg");
        image::RgbImage::from_pixel(100, 80, image::Rgb([1, 2, 3]))
            .save(&jpg)
            .unwrap();
        let mislabeled = dir.join("photo.png");
        std::fs::copy(&jpg, &mislabeled).unwrap();
        assert!(ensure_thumb(&entry(&mislabeled)).is_ok());
        assert_eq!(dimensions(&entry(&mislabeled)), Some((100, 80)));
    }

    #[test]
    fn preview_is_generated_and_bounded() {
        let dir = temp_dir("preview");
        let file = dir.join("big.png");
        image::RgbImage::from_pixel(2560, 1440, image::Rgb([40, 80, 120]))
            .save(&file)
            .unwrap();
        let preview = ensure_preview(&entry(&file)).expect("preview");
        assert!(preview.exists());
        let (w, h) = image::image_dimensions(&preview).unwrap();
        assert_eq!((w, h), (1280, 720));
    }
}
