---
title: Installation
weight: 3
---

Requires Rust 1.99+, `laravel-rust =0.1.0`, and a Tokio runtime supplied by the framework. Install Chrome for local capture; remote CDP and Cloudflare capture do not need a local browser.

Use a neighboring checkout, or pin the Git repository to an immutable revision:

```toml
[dependencies]
spatie-laravel-og-image = { path = "../laravel-og-image-rust" }
laravel = { package = "laravel-rust", version = "=0.1.0", default-features = false }
```

Install the native provider once during application setup:

```rust
use laravel::{Application, config::Env};
use spatie_og_image::{service_provider, BrowsershotCapture, Config};

let mut config = Config::new("https://blog.example.test")?;
config.fallback_url = Some("https://blog.example.test/assets/default-card.jpg".parse()?);

let application = Application::configure()
    .replace_env(Env::default())
    .with_providers(move |providers| {
        providers.add(service_provider(config, BrowsershotCapture::new()));
    })
    .create();
# let _ = application;
# Ok::<(), Box<dyn std::error::Error>>(())
```

The provider registers namespaced `og-image` views, `og-image:clear`, `og-image:generate`, a lazy `OgImage` singleton validated at boot, and `/og-image/{filename}`. The default disk/path are `public` / `og-images`. Configure disks using the application's native filesystem configuration.

Provider defaults run before the application's `.with_config(...)` callback. Change the package section there with `config.section_mut::<spatie_og_image::Config>()`. Application service bindings also override the provider's singleton. Set `register_routes = false` when the application must own route grouping or authentication, then call `service.routes(router)` explicitly. Keep image routes outside response-rewriting middleware.

Add `RenderOgImage` to HTML page routes with `.middleware(RenderOgImage)`. It rewrites only successful UTF-8 HTML responses with a known body size up to 8 MiB. It skips JSON, redirects, streams and encoded responses, and drops stale length and validator headers after rewriting. It uses `Config::base_url` as the origin, never the incoming Host header. Alternatively call `prepare` explicitly only for successful HTML page responses.

## Environment

The provider reads these optional environment variables through the framework's `Env`. Invalid typed values stop application startup rather than silently selecting defaults:

- `OG_IMAGE_DISK`, `OG_IMAGE_PATH`, `OG_IMAGE_ROUTE_PREFIX`, `OG_IMAGE_ROUTES`.
- `OG_IMAGE_PREVIEW_PARAMETER`.
- `OG_IMAGE_WIDTH`, `OG_IMAGE_HEIGHT`, `OG_IMAGE_SCALE`, `OG_IMAGE_FORMAT`, `OG_IMAGE_QUALITY`.
- `OG_IMAGE_MAX_AGE`, `OG_IMAGE_METADATA_TTL`, `OG_IMAGE_LOCK_TIMEOUT`, all in seconds.
- `OG_IMAGE_QUEUE_CONNECTION`, `OG_IMAGE_QUEUE`.

Set the public origin, fallback URL and optional shared limiter in the typed `Config` passed to the provider. Capture backends and their credentials are application-owned. Read credentials through the application's `Env` or secret store, then pass the configured backend to the provider. Do not commit tokens.

Run a real asynchronous queue connection and a worker consuming `og-images`. The framework's `sync` connection executes capture during dispatch and therefore blocks the image request. Its `discard` connection drops jobs. Neither is suitable for production generation.

Use a persistent cache shared by web processes and workers. It must support atomic locks, `add`, and compare-and-swap. Memory cache is suitable only for single-process tests. Metadata and pending-job uniqueness default to one day; jobs retry for up to one day, with three ordinary errors and backoffs of 60 seconds, 10 minutes, and one hour. `lock_timeout` defaults to three minutes, longer than the two-minute job timeout. A lock collision releases the queued job for five seconds rather than blocking a worker. Keep the lock lifetime longer than your job/capture timeout. A crashed worker's pending lock expires with the configured metadata lifetime. Set `metadata_ttl` to at least one day when using the supplied jobs.

To share a Cloudflare quota across applications, use the same cache backend, cache prefix, limiter key, and limit in all of them. Each application must point to the same account for that key.
