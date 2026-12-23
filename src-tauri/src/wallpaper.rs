#[cfg(target_os = "windows")]
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::logging;
use crate::settings::WallpaperStyle;

/// Registry values written to `HKCU\Control Panel\Desktop` for each style:
/// `(WallpaperStyle, TileWallpaper)`.
pub fn registry_values(style: WallpaperStyle) -> (&'static str, &'static str) {
    match style {
        WallpaperStyle::Fill => ("10", "0"),
        WallpaperStyle::Fit => ("6", "0"),
        WallpaperStyle::Stretch => ("2", "0"),
        WallpaperStyle::Center => ("0", "0"),
        WallpaperStyle::Tile => ("0", "1"),
        WallpaperStyle::Span => ("22", "0"),
    }
}

/// Turn a source image path into the file the Windows wallpaper API can show.
///
/// - Existing JPEG/PNG/BMP files are returned as they are.
/// - SVG is rasterized to a cached PNG (never modifies the original).
/// - WebP is converted to a cached PNG, because the API does not decode WebP.
pub fn resolve_display_path(path: &str) -> Result<PathBuf, String> {
    let source = Path::new(path);
    if !source.exists() {
        return Err(format!("wallpaper file is missing: {path}"));
    }
    let extension = source
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "svg" => {
            let (width, height) = screen_size();
            crate::svg::render_to_cached_png(path, width, height, crate::svg::FitMode::Cover)
        }
        "webp" => convert_webp(source),
        _ => {
            // Windows accepts a corrupt image path without an error and just
            // keeps the old wallpaper, so check the header before applying.
            // Read the header format instead of trusting the extension, so a
            // JPEG saved as `.png` is still accepted.
            let result = image::ImageReader::open(source)
                .and_then(|reader| reader.with_guessed_format())
                .map_err(|err| err.to_string())
                .and_then(|reader| reader.into_dimensions().map_err(|err| err.to_string()));
            if let Err(err) = result {
                return Err(format!("not a readable image {path}: {err}"));
            }
            Ok(source.to_path_buf())
        }
    }
}

fn convert_webp(source: &Path) -> Result<PathBuf, String> {
    let modified = std::fs::metadata(source)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|dur| dur.as_secs())
        .unwrap_or(0);
    let id = crate::scanner::image_id(source);
    let dir = crate::paths::convert_cache_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("could not create conversion cache folder: {e}"))?;
    let target = dir.join(format!("{id:016x}-{modified:x}.png"));
    if target.exists() {
        return Ok(target);
    }

    let image = crate::thumbs::decode_image(&source.to_string_lossy())
        .map_err(|e| format!("could not decode WebP {}: {e}", source.display()))?;
    let tmp = target.with_extension("png.tmp");
    image
        .save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(|e| format!("could not write converted PNG {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &target)
        .map_err(|e| format!("could not finalize converted PNG {}: {e}", target.display()))?;
    Ok(target)
}

/// Write the display style to the current user's desktop registry key.
pub fn save_style(style: WallpaperStyle) -> Result<(), String> {
    let (wallpaper_style, tile_wallpaper) = registry_values(style);
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let desktop = hkcu
            .open_subkey_with_flags("Control Panel\\Desktop", winreg::enums::KEY_SET_VALUE)
            .map_err(|e| format!("could not open desktop settings: {e}"))?;
        desktop
            .set_value("WallpaperStyle", &wallpaper_style)
            .map_err(|e| format!("could not save wallpaper style: {e}"))?;
        desktop
            .set_value("TileWallpaper", &tile_wallpaper)
            .map_err(|e| format!("could not save tile setting: {e}"))?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (wallpaper_style, tile_wallpaper);
    }
    Ok(())
}

/// Apply `path` as the desktop wallpaper with the given display style.
///
/// Returns an error when the change definitely did not happen (missing file,
/// failed SVG rasterization or WebP conversion, failed API call).
///
/// This function is safe to call from any thread, but it must never be called
/// on the Tauri main/UI thread — see the note on the broadcast below.
pub fn set_wallpaper(path: &str, style: WallpaperStyle) -> Result<(), String> {
    let display: PathBuf = resolve_display_path(path).map_err(|err| {
        let message = format!("cannot show wallpaper {path}: {err}");
        logging::error(&message);
        message
    })?;
    let display_text = display.to_string_lossy().into_owned();

    if let Err(err) = save_style(style) {
        logging::warn(format!("could not save wallpaper style: {err}"));
    }

    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            SendNotifyMessageW, SystemParametersInfoW, HWND_BROADCAST, SPI_SETDESKWALLPAPER,
            SPIF_UPDATEINIFILE, WM_SETTINGCHANGE,
        };

        let mut path_u16: Vec<u16> = std::ffi::OsStr::new(&display_text).encode_wide().collect();
        path_u16.push(0);

        // Deliberately *without* SPIF_SENDWININICHANGE: that flag makes
        // SystemParametersInfo broadcast WM_SETTINGCHANGE with a blocking
        // SendMessage to HWND_BROADCAST, which only returns once every
        // top-level window on the system — our own webview windows included —
        // has answered. One busy or hung window therefore stalls the caller for
        // seconds or indefinitely; when the caller was the UI thread the whole
        // window stopped pumping messages and Windows replaced it with an
        // unresponsive "ghost" window (blank frame with a spinner), which is
        // what made the app look hung in a corner until it was restarted.
        let result = unsafe {
            SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(path_u16.as_mut_ptr() as *mut _),
                SPIF_UPDATEINIFILE,
            )
        };

        if let Err(err) = result {
            return Err(format!(
                "SystemParametersInfoW failed for {display_text}: {err}"
            ));
        }

        // Tell the rest of the system about the change without waiting for a
        // reply: SendNotifyMessage never blocks the calling thread, so an
        // unresponsive application can no longer hang us.
        let _ = unsafe {
            SendNotifyMessageW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(SPI_SETDESKWALLPAPER.0 as usize),
                LPARAM(0),
            )
        };

        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        println!(
            "Wallpaper setting only implemented for Windows in this version. Path: {}",
            display_text
        );
        Ok(())
    }
}

/// Primary-screen size in pixels, used to rasterize SVG wallpapers.
/// Falls back to 1920x1080 when the metrics are unavailable.
#[cfg(target_os = "windows")]
fn screen_size() -> (u32, u32) {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        if w > 0 && h > 0 {
            (w as u32, h as u32)
        } else {
            (1920, 1080)
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn screen_size() -> (u32, u32) {
    (1920, 1080)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "wallshift-wall-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn style_registry_values_match_windows_styles() {
        assert_eq!(registry_values(WallpaperStyle::Fill), ("10", "0"));
        assert_eq!(registry_values(WallpaperStyle::Fit), ("6", "0"));
        assert_eq!(registry_values(WallpaperStyle::Stretch), ("2", "0"));
        assert_eq!(registry_values(WallpaperStyle::Center), ("0", "0"));
        assert_eq!(registry_values(WallpaperStyle::Tile), ("0", "1"));
        assert_eq!(registry_values(WallpaperStyle::Span), ("22", "0"));
    }

    #[test]
    fn resolve_display_path_returns_existing_jpg() {
        let dir = temp_dir("jpg");
        let file = dir.join("photo.jpg");
        let img = image::RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30]));
        img.save(&file).unwrap();
        let resolved = resolve_display_path(file.to_str().unwrap()).unwrap();
        assert_eq!(resolved, file);
    }

    #[test]
    fn resolve_display_path_rejects_corrupt_jpg() {
        let dir = temp_dir("corruptjpg");
        let file = dir.join("bad.jpg");
        fs::write(&file, b"this is not an image").unwrap();
        let err = resolve_display_path(file.to_str().unwrap()).unwrap_err();
        assert!(err.contains("not a readable image"), "unexpected error: {err}");
    }

    #[test]
    fn resolve_display_path_rejects_missing_file() {
        let dir = temp_dir("missing");
        let file = dir.join("nope.jpg");
        let err = resolve_display_path(file.to_str().unwrap()).unwrap_err();
        assert!(err.contains("missing"), "unexpected error: {err}");
    }

    #[test]
    fn resolve_display_path_converts_webp_to_cached_png() {
        let dir = temp_dir("webp");
        let file = dir.join("sample.webp");
        let img = image::RgbImage::from_pixel(2, 2, image::Rgb([10, 20, 30]));
        img.save_with_format(&file, image::ImageFormat::WebP)
            .expect("writing test webp");

        let first = resolve_display_path(file.to_str().unwrap()).unwrap();
        assert_eq!(first.extension().and_then(|e| e.to_str()), Some("png"));
        let bytes = fs::read(&first).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");

        let m1 = fs::metadata(&first).unwrap().modified().unwrap();
        let second = resolve_display_path(file.to_str().unwrap()).unwrap();
        let m2 = fs::metadata(&second).unwrap().modified().unwrap();
        assert_eq!(first, second);
        assert_eq!(m1, m2, "cached conversion must not be rewritten");
    }

    #[test]
    fn resolve_display_path_rejects_corrupt_webp() {
        let dir = temp_dir("badwebp");
        let file = dir.join("broken.webp");
        fs::write(&file, b"not an image").unwrap();
        let err = resolve_display_path(file.to_str().unwrap()).unwrap_err();
        assert!(err.contains("WebP"), "unexpected error: {err}");
    }

    #[test]
    fn resolve_display_path_rasterizes_svg() {
        let dir = temp_dir("svg");
        let file = dir.join("tiny.svg");
        fs::write(
            &file,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="teal"/></svg>"#,
        )
        .unwrap();
        let resolved = resolve_display_path(file.to_str().unwrap()).unwrap();
        assert_eq!(resolved.extension().and_then(|e| e.to_str()), Some("png"));
        let bytes = fs::read(&resolved).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }
}
