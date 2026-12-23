//! Custom `wshift://` protocol that serves thumbnails, previews, and original
//! images to the UI. Everything is read-only and looked up by image ID;
//! unknown IDs and bad routes return 404.

use tauri::{AppHandle, Manager};

use crate::logging;
use crate::state::{lock, AppState};

pub const SCHEME: &str = "wshift";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Thumb(u64),
    Preview(u64),
    Image(u64),
}

/// Parse `/thumb/{id}`, `/preview/{id}` and `/image/{id}`. Anything else is `None`.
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
        "preview" => Some(Route::Preview(id)),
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

fn serve_file(path: &std::path::Path, content_type: &str) -> (u16, String, Vec<u8>) {
    match std::fs::read(path) {
        Ok(bytes) => (200, content_type.to_string(), bytes),
        Err(_) => not_found(),
    }
}

/// Serve one request. Returns `(status, content_type, body)`; never panics.
pub fn handle(app: &AppHandle, path: &str) -> (u16, String, Vec<u8>) {
    let Some(route) = parse_route(path) else {
        return not_found();
    };
    let id = match route {
        Route::Thumb(id) | Route::Preview(id) | Route::Image(id) => id,
    };
    let state = app.state::<AppState>();
    let image = lock(&state.library).find(id).cloned();
    let Some(image) = image else {
        return not_found();
    };

    match route {
        Route::Image(_) => match std::fs::read(&image.path) {
            Ok(bytes) => (200, mime_for(&image.format).to_string(), bytes),
            Err(_) => not_found(),
        },
        // The `image` crate cannot decode SVG, so SVG previews are rendered
        // with resvg at the same size as the other cached JPEG previews.
        Route::Thumb(_) if image.format.eq_ignore_ascii_case("svg") => match crate::svg::render_to_cached_png(
            &image.path,
            crate::thumbs::THUMB_MAX_EDGE,
            crate::thumbs::THUMB_MAX_EDGE * 10 / 16,
            crate::svg::FitMode::Cover,
        ) {
            Ok(png_path) => serve_file(&png_path, "image/png"),
            Err(err) => {
                logging::warn(format!("could not render SVG thumbnail: {err}"));
                not_found()
            }
        },
        Route::Preview(_) if image.format.eq_ignore_ascii_case("svg") => match crate::svg::render_to_cached_png(
            &image.path,
            crate::thumbs::PREVIEW_MAX_EDGE,
            crate::thumbs::PREVIEW_MAX_EDGE * 10 / 16,
            crate::svg::FitMode::Cover,
        ) {
            Ok(png_path) => serve_file(&png_path, "image/png"),
            Err(err) => {
                logging::warn(format!("could not render SVG preview: {err}"));
                not_found()
            }
        },
        Route::Thumb(_) => match crate::thumbs::ensure_thumb(&image) {
            Ok(thumb_path) => serve_file(&thumb_path, "image/jpeg"),
            Err(err) => {
                logging::warn(format!("thumbnail failed for {}: {err}", image.path));
                not_found()
            }
        },
        Route::Preview(_) => match crate::thumbs::ensure_preview(&image) {
            Ok(preview_path) => serve_file(&preview_path, "image/jpeg"),
            Err(err) => {
                logging::warn(format!("preview failed for {}: {err}", image.path));
                not_found()
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_parsing() {
        assert_eq!(parse_route("/thumb/42"), Some(Route::Thumb(42)));
        assert_eq!(parse_route("/preview/42"), Some(Route::Preview(42)));
        assert_eq!(parse_route("/image/7"), Some(Route::Image(7)));
        assert_eq!(parse_route("/thumb/42?x=1"), Some(Route::Thumb(42)));
        assert_eq!(parse_route("/thumb/x"), None);
        assert_eq!(parse_route("/other"), None);
        assert_eq!(parse_route("/thumb/1/extra"), None);
        assert_eq!(parse_route("/"), None);
    }
}
