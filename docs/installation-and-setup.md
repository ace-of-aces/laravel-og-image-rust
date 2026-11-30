---
title: Installation
weight: 3
---

Requires Rust 1.99+, `laravel-rust =0.1.0`, and a Tokio runtime supplied by the framework. Install Chrome for local capture; remote CDP and Cloudflare capture do not need a local browser.

Use a neighboring checkout, or pin the private Git repository to an immutable revision:

```toml
[dependencies]
spatie-og-image = { path = "../laravel-og-image-rust" }
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false }
```

Register the service and its route once during application setup:

```rust,no_run
use laravel::Application;
use spatie_og_image::{BrowsershotCapture, Config, OgImage};

let mut config = Config::new("https://blog.example.test")?;
config.fallback_url = Some("https://blog.example.test/assets/default-card.jpg".parse()?);

let service = OgImage::new(config, BrowsershotCapture::new())?;
let routes = service.clone();
let application = Application::configure()
    .with_services(move |services| { services.instance(service); })
    .with_routing(move |routing, _| {
        routing.web(move |router: &mut laravel::routing::Router| routes.routes(router));
    })
    .create();
# let _ = application;
# Ok::<(), Box<dyn std::error::Error>>(())
```

The default route is `/og-image/{filename}` and the default disk/path are `public` / `og-images`. Change `route_prefix`, `disk`, and `path` in `Config` before constructing the service. Register these routes outside response-rewriting middleware.

Call `prepare` only for successful HTML page responses. Do not call it on JSON, redirects, binary files, or streams. Use the public page URL from your trusted application configuration rather than constructing it from an unvalidated Host header.

Run a real asynchronous queue connection and a worker consuming `og-images`. The framework's `sync` connection executes capture during dispatch and therefore blocks the image request. Its `discard` connection drops jobs. Neither is suitable for production generation.

Use a persistent cache shared by web processes and workers. It must support atomic locks, `add`, and compare-and-swap. Memory cache is suitable only for single-process tests. Metadata and pending-job uniqueness default to one day; jobs retry for up to one day, with three ordinary errors and backoffs of 60 seconds, 10 minutes, and one hour. A generation lock lasts three minutes, longer than the two-minute job timeout. A crashed worker's pending lock expires with the configured metadata lifetime. Set `metadata_ttl` to at least one day when using the supplied jobs.

To share a Cloudflare quota across applications, use the same cache backend, cache prefix, limiter key, and limit in all of them. Each application must point to the same account for that key.
