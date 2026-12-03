---
title: Rendering with Takumi
weight: 5
---

[Takumi](https://takumi.kane.tw) renders HTML and CSS to images inside your application, without Chrome or Cloudflare. It is much faster than a browser screenshot, but supports only a subset of CSS and runs no JavaScript.

## Installation

Enable the package's `takumi` feature:

```toml
[dependencies]
spatie-laravel-og-image = { version = "0.2.0", features = ["takumi"] }
```

Building Takumi needs a C compiler. Debug builds render slowly, so optimize Takumi in your application's `Cargo.toml`:

```toml
[profile.dev.package.takumi-core]
opt-level = 3

[profile.dev.package.takumi-raster]
opt-level = 3

[profile.dev.package.tiny-skia]
opt-level = 3
```

## Usage

Pass a `TakumiCapture` to the service provider instead of a browser capture:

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

Everything else works as with the browser backends. Run `og-image:clear` after switching to render cached images again.

## Fonts

Takumi uses no system fonts. Register TTF, OTF, WOFF, or WOFF2 fonts with `font(...)`, or load them with `@font-face`. Registered fonts draw text whose font family is not available, such as `sans-serif`. Characters no font covers, like emoji without an emoji font, are missing from the image.

## Stylesheets and images

Linked stylesheets, fonts and images load from your application's origin. Allow others, such as a CDN or font service, with `allow_origin(...)`. Google Fonts needs `https://fonts.googleapis.com` and `https://fonts.gstatic.com`.

Link your built CSS: `@import` rules are not loaded, and Vite's development server is another origin.

## Limitations

- Takumi supports a subset of CSS. See its [styling reference](https://takumi.kane.tw/docs/styles) for supported properties, selectors and at-rules. Unsupported declarations are ignored.
- JavaScript never runs. Render everything the image shows on the server.
- The `?ogimage` preview renders in your browser, which supports more CSS than Takumi. Check the generated image when you change a template.
