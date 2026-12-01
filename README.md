# Generate Open Graph images from HTML templates

[Tests](https://github.com/spatie/laravel-og-image-rust/actions/workflows/ci.yml) · [MIT license](https://github.com/spatie/laravel-og-image-rust/blob/main/LICENSE.md)

Generate content-hashed Open Graph images from HTML templates using local or remote Chrome through Browsershot, or Cloudflare Browser Run. Images are generated on the queue and streamed through the application, including when stored in object storage.

Install this package from Git. It is not published to crates.io and has `publish = false`.

## Support us

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

- Use Rust 1.99 or newer and `laravel-rust =0.1.0`.
- Install Chrome for local capture, or use remote Chrome or Cloudflare.
- Pin a Git dependency to a reviewed revision, or use a neighboring checkout:

```toml
[dependencies]
spatie-laravel-og-image = { path = "../laravel-og-image-rust" }
```

## Usage

1. Register `service_provider(config, capture)` with `providers.add(...)`. See the [setup example](https://github.com/spatie/laravel-og-image-rust/blob/main/docs/installation-and-setup.md).
2. Render a template and put it in the page body:

```rust
use spatie_og_image::{Template, ImageOptions, Format};

let template = Template::new("<h1>A new article</h1>")
    .options(ImageOptions {
        width: 1200,
        height: 630,
        scale: 2,
        format: Format::Png,
        quality: None,
    });

let html = template.render()?;
# assert!(html.contains("data-og-image"));
# assert!(html.contains("<h1>A new article</h1>"));
# Ok::<(), spatie_og_image::Error>(())
```

3. Add `RenderOgImage` to HTML page routes, or call `OgImage::prepare(page_url, page_html, fallback_template)` explicitly.
4. Run an asynchronous queue worker consuming `og-images`, with a cache shared by web processes and workers.

- Normal page requests get social meta tags pointing to the image route. Add `?ogimage` to preview the styled template.
- `Template::view` renders a native framework view. `Template::url` references an existing image without capture.
- The package-tools provider registers typed configuration, views, commands, the service singleton, and optional image routes. Application config and container bindings take precedence.
- The image route streams an existing file or queues one unique `GenerateOgImageJob`. Pending captures return an uncached redirect to the fallback image, or a 503 if none is configured.
- Use `og-image:generate <urls>...` to generate ahead of time and `og-image:clear` to delete generated files.

See [installation](https://github.com/spatie/laravel-og-image-rust/blob/main/docs/installation-and-setup.md) for application registration and [usage](https://github.com/spatie/laravel-og-image-rust/blob/main/docs/usage.md) for queued generation, capture settings, and safety limits.

## Errors

- Fallible operations return `Result<_, spatie_og_image::Error>`.
- Match `RetryAfter` to reschedule generation, and `NotFound` for invalid image names or missing generation metadata.
- Match `ImageEncoding` or `ImageDimensions` for a provider response that does not match the requested settings. `Image` retains the decoder error for corrupt images.
- URL and numeric attribute errors retain their original causes. Provider errors expose only the HTTP status, not response bodies that could contain credentials or private HTML.

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

See [all quality checks](https://github.com/spatie/laravel-og-image-rust/blob/main/docs/testing.md). The README and Markdown guides are tested by rustdoc, including setup on hidden `# ` lines.

## Changelog

See [CHANGELOG.md](https://github.com/spatie/laravel-og-image-rust/blob/main/CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](https://github.com/spatie/laravel-og-image-rust/blob/main/CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).

Using an AI coding agent? Load Apollo's [rust-best-practices skill](https://github.com/apollographql/skills/tree/main/skills/rust-best-practices) when writing or reviewing code in this package.

## Security Vulnerabilities

Report vulnerabilities privately using the instructions in [SECURITY.md](https://github.com/spatie/laravel-og-image-rust/blob/main/SECURITY.md).

## Credits

- Based on [spatie/laravel-og-image](https://github.com/spatie/laravel-og-image).
- [Freek Van der Herten](https://github.com/freekmurze)
- [All contributors](https://github.com/spatie/laravel-og-image-rust/graphs/contributors)

## License

The MIT License (MIT). See [LICENSE.md](https://github.com/spatie/laravel-og-image-rust/blob/main/LICENSE.md).
