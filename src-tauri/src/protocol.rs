//! Custom `wshift://` protocol that serves thumbnails and original images to
//! the UI. Everything is read-only and looked up by image ID; unknown IDs and
//! bad routes return 404.

use tauri::{AppHandle, Manager};

use crate::state::{lock, AppState};

pub const SCHEME: &str = "wshift";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Thumb(u64),
    Image(u64),
}

/// Parse `/thumb/{id}` and `/image/{id}`. Anything else is `None`.
pub fn parse_route(path: &str) -> Option<Route> {
    let path = path.split('?').next().unwrap_or(path);
    let mut parts = path.trim_start_matches('/').split('/');
    let kind = parts.next()?;
    let id = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    match kind {
        "thumb" => Some(Route::Thumb(id)),
        "image" => Some(Route::Image(id)),
        _ => None,
    }
}

fn mime_for(format: &str) -> &'static str {
    match format.to_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

fn not_found() -> (u16, String, Vec<u8>) {
    (404, "text/plain".to_string(), b"Not found".to_vec())
}

/// Serve one request. Returns `(status, content_type, body)`; never panics.
pub fn handle(app: &AppHandle, path: &str) -> (u16, String, Vec<u8>) {
    let Some(route) = parse_route(path) else {
        return not_found();
    };
    let id = match route {
        Route::Thumb(id) | Route::Image(id) => id,
    };
    let state = app.state::<AppState>();
    let image = lock(&state.library).find(id).cloned();
    let Some(image) = image else {
        return not_found();
    };

    match route {
        // The `image` crate cannot decode SVG, so SVG thumbnails are rendered
        // with resvg at the same 16:10 tile size as the other thumbnails.
        Route::Thumb(_) if image.format.eq_ignore_ascii_case("svg") => {
            match crate::svg::render_to_cached_png(
                &image.path,
                crate::thumbs::THUMB_MAX_EDGE,
                crate::thumbs::THUMB_MAX_EDGE * 10 / 16,
                crate::svg::FitMode::Cover,
            ) {
                Ok(png_path) => match std::fs::read(&png_path) {
                    Ok(bytes) => (200, "image/png".to_string(), bytes),
                    Err(_) => not_found(),
                },
                Err(_) => not_found(),
            }
        }
        Route::Thumb(_) => match crate::thumbs::ensure_thumb(&image) {
            Ok(thumb_path) => match std::fs::read(&thumb_path) {
                Ok(bytes) => (200, "image/jpeg".to_string(), bytes),
                Err(_) => not_found(),
            },
            Err(_) => not_found(),
        },
        Route::Image(_) => match std::fs::read(&image.path) {
            Ok(bytes) => (200, mime_for(&image.format).to_string(), bytes),
            Err(_) => not_found(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_parsing() {
        assert_eq!(parse_route("/thumb/42"), Some(Route::Thumb(42)));
        assert_eq!(parse_route("/image/7"), Some(Route::Image(7)));
        assert_eq!(parse_route("/thumb/42?x=1"), Some(Route::Thumb(42)));
        assert_eq!(parse_route("/thumb/x"), None);
        assert_eq!(parse_route("/other"), None);
        assert_eq!(parse_route("/thumb/1/extra"), None);
        assert_eq!(parse_route("/"), None);
    }
}
