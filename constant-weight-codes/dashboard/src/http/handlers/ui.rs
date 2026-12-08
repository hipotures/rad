//! Single-page UI entry point. Static assets are embedded in the binary and served
//! by Laravel Rust under `./vendor/cwc-dash/...` (see `app.rs`).

use laravel::prelude::*;

const INDEX_HTML: &str = include_str!("../../../assets/index.html");

pub async fn index() -> Response {
    Response::new(INDEX_HTML)
        .with_header("content-type", "text/html; charset=utf-8")
        .with_header("cache-control", "no-cache")
}
