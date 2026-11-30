---
title: Usage
weight: 4
---

## Prepare a page

Templates contain trusted HTML. Escape any user-supplied text before inserting it. The default settings are 1200 × 630 CSS pixels, 2× device scale, and JPEG with the provider's default quality.

```rust
use spatie_og_image::Template;

let template = Template::new("<h1>My next article</h1>").render()?;
assert!(template.starts_with("<template data-og-image"));
# Ok::<(), spatie_og_image::Error>(())
```

Call the service inside an application context:

```rust,no_run
# async fn page(service: &spatie_og_image::OgImage) -> Result<String, spatie_og_image::Error> {
use spatie_og_image::Template;

let card = Template::new("<h1>My next article</h1>").render()?;
let html = format!("<html><head><style>h1 {{ color: red }}</style></head><body>{card}</body></html>");
let fallback = Template::new("<h1>My blog</h1>");

let page = service.prepare(
    "https://blog.example.test/posts/next?draft=42",
    &html,
    Some(&fallback),
).await?;

// Return page.html as an HTML response, not a JSON string.
Ok(page.html)
# }
```

The fallback template is inserted before the closing body tag only when the page has no `template[data-og-image]`. A fragment without a body tag is left unchanged. This template is unrelated to `Config::fallback_url`, the image sent while a queued capture is pending. A page with neither a template nor a fallback remains unchanged.

## Views and existing images

Render application views using `Template::view(laravel::view::view("og-image.post", data))?`. The framework escapes data according to the view engine. Output is rendered once, so user text containing `{{ expression }}` or `@each` is not interpreted a second time. Pass `.options(...)` to override capture settings as with inline templates.

Use a direct URL when an image already exists:

```rust
use spatie_og_image::Template;
let template = Template::url("https://cdn.example.test/card.png?a=1&b=2")?.render()?;
# assert!(template.contains("a=1&amp;b=2"));
# Ok::<(), spatie_og_image::Error>(())
```

Preparation writes social tags for that URL without caching generation metadata or creating an `Image`. It also prevents fallback injection. URLs must use HTTP(S) without credentials. Only the first matching OG template is used.

The package screenshot wrapper is a native namespaced view, `og-image::screenshot`. Override it using the framework's view namespace registration, or use the rendering hook below.

Pass the actual request URL to `prepare`. Adding `?ogimage` to that URL selects preview mode; existing query parameters are preserved in metadata. A different preview parameter can be configured. The first matching template wins, regardless of attribute order or quoting. Dimensions, scale, format, and quality can be overridden with `Template::options(ImageOptions { ... })`. PNG does not accept quality. Width and height must be 1–8192, scale 1–3, and the output must not exceed 64 million pixels.

Preparation replaces existing `og:image`, `twitter:image`, and `twitter:card` meta tags. It parses and serializes HTML, so insignificant quoting and attribute formatting can change. It retains an immutable preview snapshot in private cache storage. The snapshot uses the page URL as its base for relative assets. Keep draft pages and their caches private; an image URL is not an authorization mechanism.

## Capture providers

Local and remote Chrome use `spatie-browsershot`, not another screenshot implementation:

```rust
use spatie_og_image::BrowsershotCapture;

let local = BrowsershotCapture::new()
    .configure(|browser| browser.set_chrome_path("/usr/bin/google-chrome"));
let remote = BrowsershotCapture::new()
    .configure(|browser| browser.set_remote_instance("chrome.internal", 9222)
        .throw_on_remote_connection_error(true));
# let _ = (local, remote);
```

Keep Chrome's sandbox enabled. Only explicitly opt out for a trusted disposable environment that cannot support it. Capture dimensions and encoding are applied after your callback. Include a revision in template markup when changing other browser settings that affect rendering.

Cloudflare Browser Run uses its account-scoped HTTP screenshot API:

```rust,no_run
use spatie_og_image::{CloudflareCapture, Config, OgImage};
use laravel::{rate_limit::Limit, time::ToSpan};

let mut config = Config::new("https://blog.example.test")?;
config.rate_limit = Some(("screenshots:shared-account".into(), Limit::per(1, 20.seconds())));
let token = std::env::var("CLOUDFLARE_API_TOKEN")?;
let account = std::env::var("CLOUDFLARE_ACCOUNT_ID")?;
let service = OgImage::new(config, CloudflareCapture::new(&account, token)?)?;
# let _ = service;
# Ok::<(), Box<dyn std::error::Error>>(())
```

The token is redacted in Debug output. The package does not log provider response bodies, which may echo private HTML. HTTP 429, provider error code 2001, rate-limit messages, time-limit messages, and 5xx responses return `Error::RetryAfter`. The jobs release for that delay without counting an ordinary error. Rate limits default to 60 seconds and time limits to one hour; numeric `Retry-After` overrides the delay. Other HTTP failures retain their status but omit the raw provider body. Transport/browser failures use the job's ordinary retry policy.

Both providers capture the cached snapshot, not the current contents of the page URL. Successful generation validates image encoding and dimensions before writing to the framework disk. Cloudflare has a 90-second request timeout; Browsershot capture has a 90-second timeout. A provider that returns HTML or an image at the wrong size does not populate storage.

## Generate ahead of time

For an already prepared image, call `service.enqueue(&image.filename).await?` or `service.generate(&image.filename).await?`. The latter captures synchronously within the async operation and returns capture errors to the caller.

To discover a template from a trusted page URL:

```rust,no_run
# async fn generate() -> laravel::Result<()> {
use spatie_og_image::GenerateOgImageForUrlJob;

GenerateOgImageForUrlJob {
    url: "https://blog.example.test/posts/next".into(),
}.dispatch().await?;
# Ok(()) }
```

`generate_for_url` fetches the page, requires a successful HTTP status, discovers its first template, and generates it. The URL job and cached-image job share the service's capture limiter and distributed generation locks. The URL job itself is not unique because the URL's contents can change. Its image capture is idempotent once the content-hashed file exists. Metadata can be inspected with `service.metadata(&filename).await?`.

Do not accept arbitrary visitor URLs or HTML. Page fetches, redirects, stylesheets, images, scripts, and browser navigation can reach private networks or run scripts. Restrict generation to trusted application content and enforce network egress policy outside this package. Fingerprint assets and include rendered template revisions when making changes that should invalidate an image.

## Responses and storage

Successful image responses stream from any configured framework disk with the correct MIME type, `Content-Length`, `X-Content-Type-Options: nosniff`, and `Cache-Control: public, max-age=86400, immutable`. Setting `max_age` to zero sends `no-store`.

Missing stored files with cached metadata enqueue one job per filename. The fallback is a 302 redirect with `Cache-Control: no-store` and `Retry-After: 60`; without a configured fallback URL it is an empty 503 with the same headers. Malformed names and missing/expired metadata return 404. Storage or dispatch failures propagate rather than masquerading as a missing image. Stored images remain available after metadata expires.

No storage backend URL is exposed. Set a lifecycle policy on your image directory or bucket when old content-hashed files should be removed; cache expiration does not delete images.

## Commands

- `og-image:generate https://blog.example.test/one https://blog.example.test/two` fetches and generates each URL. It continues after an individual error, prints the summary, and exits unsuccessfully if any URL failed.
- `og-image:clear` deletes files directly in the configured disk/path. It leaves other directories and nested directories alone. Metadata is retained so the next request can regenerate an image.

## Customize actions and jobs

Bind a configured `OgImage` in the application's `.with_services(...)` callback to override the provider default. Use a lazy singleton when it needs the final typed config:

```rust
use laravel::{Application, config::Env};
use spatie_og_image::{service_provider, BrowsershotCapture, Config, OgImage, Template};

let application = Application::configure()
    .replace_env(Env::default())
    .with_providers(|providers| {
        providers.add(service_provider(
            Config::new("https://blog.example.test").unwrap(),
            BrowsershotCapture::new(),
        ));
    })
    .with_services(|services| {
        services.singleton(|app| async move {
            Ok(OgImage::new(app.config().section::<Config>().clone(), BrowsershotCapture::new())?
                .fallback_using(|url| Ok((url.path() != "/private")
                    .then(|| Template::new("<h1>My blog</h1>")))))
        });
    })
    .create();
# let _ = application;
```

- `fallback_using` receives the normalized page URL and returns a template or `None`. Explicit page templates always win. The callback can render a native view with `Template::view`.
- `resolve_url_using` selects the page URL used for preview metadata and resolving relative assets. The result must be HTTP(S) without credentials. Explicit `prepare` callers can also supply that URL directly.
- `render_using` receives the URL, head, content and resolved image options. Its HTML is the captured snapshot and participates in hashing.
- `response_using` replaces image serving. Call `service.default_response(...)` from the hook to decorate default behavior without recursion.
- `dispatch_using` replaces the dispatch operation. Dispatch your own native `#[job]` type, or set native `on_queue` / `on_connection` options on the supplied job. Await the dispatch and propagate its errors so uniqueness is released if dispatch fails.

For queue or connection changes alone, set `Config::queue` and `Config::queue_connection`; no custom type is needed. Directly dispatched `GenerateOgImageForUrlJob` values accept the framework's dispatch options themselves.

A custom generation job can store the supplied `filename` and `owner` fields in its payload, then delegate to `GenerateOgImageJob { filename, owner }.run(&service, attempt).await` in its handler. Call `release_pending().await` from its native `failed` hook. This preserves the standard rate-limit release policy and uniqueness across retries. The custom type owns its native job attributes, timeout, retry policy and middleware. The package has no database models to replace.
