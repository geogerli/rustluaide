use axum::{
    body::Body,
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use include_dir::{Dir, include_dir};

/// The built React app, embedded by `include_dir!` as `&'static` byte arrays.
static FRONTEND: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/frontend/dist");

/// Serve the compiled React app straight out of the executable. Unknown SPA
/// routes fall back to index.html; missing assets return 404 instead of HTML.
fn is_asset_path(path: &str) -> bool {
    if path.starts_with("assets/") {
        return true;
    }
    match path.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()) {
        Some(ext) => matches!(
            ext.as_str(),
            "js" | "mjs" | "css" | "map" | "json" | "wasm" | "png" | "jpg" | "jpeg"
                | "gif" | "svg" | "ico" | "webp" | "woff" | "woff2" | "ttf" | "txt"
        ),
        None => false,
    }
}

pub async fn serve(uri: Uri) -> Response {
    let raw = uri.path().trim_start_matches('/');
    let candidate = if raw.is_empty() { "index.html" } else { raw };

    let direct = FRONTEND.get_file(candidate);
    let (file, content_name) = if direct.is_some() {
        (direct, candidate)
    } else if is_asset_path(candidate)
        || candidate.starts_with("api/")
        || candidate.starts_with("ws/")
    {
        (None, candidate)
    } else {
        (FRONTEND.get_file("index.html"), "index.html")
    };

    match file {
        Some(file) => {
            let mime = mime_guess::from_path(content_name).first_or_octet_stream();
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime.as_ref())
                .header(header::CACHE_CONTROL, "no-cache")
                .body(Body::from(file.contents().to_vec()))
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}
