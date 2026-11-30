use crate::OgImage;
use laravel::{
    axum::{
        body::{Body, to_bytes},
        http::header,
    },
    http::{Middleware, Next, Request, Response},
};

/// Opt-in page middleware. Buffers only successful, bounded HTML bodies, never streams.
/// Register on HTML page routes, not the image endpoint. Uses the configured origin,
/// not the incoming Host header, to resolve relative assets and preview URLs.
#[derive(Debug, Clone, Copy)]
pub struct RenderOgImage;

impl Middleware for RenderOgImage {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let service = laravel::resolve::<OgImage>().await?;
        let mut url = service.config.base_url.clone();
        url.set_path(request.uri().path());
        url.set_query(request.uri().query());
        url.set_fragment(None);
        let response = next.run(request).await;
        use laravel::axum::body::HttpBody;
        if !response.status().is_success()
            || !response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| {
                    v.split(';')
                        .next()
                        .is_some_and(|v| v.trim().eq_ignore_ascii_case("text/html"))
                })
            || response.headers().contains_key(header::CONTENT_ENCODING)
            || response
                .body()
                .size_hint()
                .exact()
                .is_none_or(|size| size > 8 * 1024 * 1024)
        {
            return Ok(response);
        }
        let (mut parts, body) = response.into_http().into_parts();
        let bytes = to_bytes(body, 8 * 1024 * 1024).await?;
        let html = std::str::from_utf8(&bytes)?;
        let page = service.prepare(url.as_str(), html, None).await?;
        if page.html != html {
            parts.headers.remove(header::CONTENT_LENGTH);
            parts.headers.remove(header::ETAG);
            parts.headers.remove(header::LAST_MODIFIED);
        }
        Ok(Response::from_http(
            laravel::axum::response::Response::from_parts(parts, Body::from(page.html)),
        ))
    }
}
