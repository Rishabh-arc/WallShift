//! Thumbnail cache and image dimension probe.
//!
//! Thumbnails are small JPEG copies stored under `%LOCALAPPDATA%\WallShift\
//! thumbs`, keyed by image ID and modification time. Originals are only read.

use std::path::{Path, PathBuf};

use crate::scanner::ImageEntry;

/// Longest edge of a thumbnail in pixels.
pub const THUMB_MAX_EDGE: u32 = 480;

const JPEG_QUALITY: u8 = 80;

/// Return the path of the cached thumbnail for `image`, generating it on the
/// first call. Errors on a missing or corrupt file; never panics.
pub fn ensure_thumb(image: &ImageEntry) -> Result<PathBuf, String> {
    if !Path::new(&image.path).exists() {
        return Err(format!("image file is missing: {}", image.path));
    }
    let dir = crate::paths::thumbs_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create thumbnail folder: {e}"))?;
    let target = dir.join(format!("{:016x}-{}.jpg", image.id, image.modified));
    if target.exists() {
        return Ok(target);
    }

    let decoded = image::open(&image.path)
        .map_err(|e| format!("could not decode {}: {e}", image.path))?;
    let thumb = decoded.thumbnail(THUMB_MAX_EDGE, THUMB_MAX_EDGE);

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

/// Pixel size read from the file header only, without decoding pixels.
pub fn dimensions(image: &ImageEntry) -> Option<(u32, u32)> {
    image::image_dimensions(&image.path).ok()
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
}
