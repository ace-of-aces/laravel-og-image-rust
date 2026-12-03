---
title: Rendering with Takumi
weight: 5
---

[Takumi](https://takumi.kane.tw) lays out HTML and CSS and draws the image inside your application process. It needs no Chrome, remote browser, or Cloudflare account, and renders much faster than a browser screenshot. In exchange, it supports a subset of browser CSS and runs no JavaScript.

## Installation

Takumi is an optional backend. Enable the package's `takumi` feature:

```toml
[dependencies]
spatie-laravel-og-image = { version = "0.2.0", features = ["takumi"] }
```

- Applications without the feature do not compile or link Takumi. The browser backends stay available either way.
- Takumi encodes WebP with libwebp, which is built from source. Build machines need a C compiler: `cc` or `clang` on Linux and macOS, MSVC on Windows.
- Unoptimized rasterizing takes seconds. To render quickly in debug builds, optimize Takumi in your application's `Cargo.toml`:

```toml
[profile.dev.package.takumi-core]
opt-level = 3

[profile.dev.package.takumi-raster]
opt-level = 3

[profile.dev.package.tiny-skia]
opt-level = 3
```

Pass a `TakumiCapture` wherever the other backends take a capture:

```rust,no_run
use laravel::Application;
use spatie_og_image::{service_provider, Config, TakumiCapture};

let capture = TakumiCapture::new()
    .font(std::fs::read("resources/fonts/inter-latin-400.woff2")?)?
    .allow_origin("https://fonts.bunny.net")?;
let config = Config::new("https://blog.example.test")?;

let application = Application::configure()
    .with_providers(move |providers| {
        providers.add(service_provider(config, capture));
    })
    .create();
# let _ = application;
# Ok::<(), Box<dyn std::error::Error>>(())
```

- Templates, previews, hashing, queues, storage and responses work as with the browser backends. Takumi renders the same cached snapshot, so the preview parameter still shows the template's HTML.
- Transparent areas are painted white, as a browser paints the page behind the document, in every format.
- Image URLs hash the snapshot and image settings, not the backend. Images generated before you switch backends stay in use. Run `og-image:clear` to render them again.
- Parsing, decoding and rendering are CPU-bound and run on Tokio's blocking thread pool. Assets download on the async runtime. The optional shared rate limit and the job retry policy apply as usual.

## Fonts

Takumi reads no system fonts and bundles none. Text draws only with fonts you register or that the page loads.

- Register fonts with `font(...)`, from TTF, OTF, WOFF, or WOFF2 bytes. Embed them with `include_bytes!` so the deployed binary carries them, or read them at startup.
- Registered families are the fallback for all text. A generic family like `sans-serif` resolves to them, as does a family no loaded face provides.
- `@font-face` rules in the page's stylesheets load like a browser's. Only faces the text uses are downloaded, including `unicode-range` subsets. When a source fails to download or decode, the rule falls back to its next source.
- Register or load a font for every script your text uses, and an emoji font if titles can contain emoji. Characters no font draws are logged as a `tracing` warning and are missing from the image.

## Stylesheets, images and other assets

Takumi does not fetch anything itself. The capture loads what the snapshot references, before rendering:

- `<link rel="stylesheet">` elements, together with the head's `<style>` elements, in document order. `media` attributes apply.
- `@font-face` sources, `<img>` sources, and CSS images such as `background-image`.
- Relative URLs resolve against the page URL, or against the stylesheet for URLs inside a linked stylesheet. `data:` URLs load without a request.

To load assets safely:

- Assets load only from the page URL's origin and from origins added with `allow_origin(...)`.
- A stylesheet from another origin is skipped with a `tracing` warning, since the snapshot includes the page's whole head. A font or image from another origin fails the capture, and is never requested.
- Redirects are not followed. Each download is limited to 16 MiB and fails when the server sends nothing for 30 seconds.
- Downloading and rendering together are limited to 90 seconds, as for the browser backends. A capture that takes longer fails with `Error::Timeout`.
- A missing, rejected, or unreadable asset fails the capture with `Error::Invalid`, `Error::Asset { url, status }` or `Error::Render`. A download that cannot connect or stalls fails with `Error::Framework`. Nothing is stored, and the job retries under its usual policy. An image is never stored without its images, or with text whose `@font-face` sources all failed.
- Allow a font service's file origin as well as its stylesheet origin. Google Fonts needs `https://fonts.googleapis.com` and `https://fonts.gstatic.com`. Bunny Fonts serves both from `https://fonts.bunny.net`.
- `@import` rules are not loaded. Link each stylesheet from the head instead.

Generate images from built assets. Takumi sees only stylesheets linked in the HTML, not styles injected by JavaScript. While Vite's development server runs, pages link their CSS from the server's own origin, which is not allowed unless you add it.

## CSS and JavaScript limitations

- Scripts never run. `<script>` elements are dropped, so content created or styled by JavaScript is not drawn. Render everything the image shows on the server.
- Takumi implements a subset of browser CSS. Declarations it cannot use are dropped and the rest of the rule still applies. The capture logs dropped declarations as a `tracing` debug event.
- Interactive pseudo-classes such as `:hover` and `:focus` never match. Media queries support width, height, aspect ratio, orientation, resolution, media type and `prefers-color-scheme`, and match nothing else.
- Takumi reads Tailwind utility classes from a `tw` attribute, without a stylesheet. Classes in `class` attributes apply only through linked or inline CSS, such as your built Tailwind stylesheet.
- See Takumi's [styling reference](https://takumi.kane.tw/docs/styles) for supported properties, selectors and at-rules.

The `?ogimage` preview renders in your browser, which supports more CSS than Takumi. Compare it with the generated image when you change a template.
