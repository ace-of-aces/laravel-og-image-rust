---
title: Testing
weight: 5
---

Run these checks from the package directory:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
cargo doc --locked --no-deps --all-features
cargo package --list --locked --allow-dirty
```

Set `RUSTDOCFLAGS` to `-D warnings` when running the documentation commands. In POSIX shells, prefix each command with `RUSTDOCFLAGS='-D warnings'`. In PowerShell, first run `$env:RUSTDOCFLAGS = '-D warnings'`.

The package is Git-only and depends on package tools that are not published to crates.io. `cargo package --list` verifies the source inventory, including embedded views. Creating a crates.io archive is unsupported because Cargo removes Git dependency sources from that archive. Do not publish this crate to crates.io.

README.md and all Markdown pages in docs/ participate in rustdoc tests. Setup lines prefixed with `# ` compile and execute but are hidden in rendered rustdoc. Assertions check the examples' results.

Check the minimum supported Rust version:

```sh
rustup toolchain install 1.99.0 --profile minimal
cargo +1.99.0 test --locked --all-targets --all-features
cargo +1.99.0 test --locked --doc --all-features
```

Check security advisories:

```sh
cargo install cargo-audit --locked
cargo audit
```

CI runs stable checks on Linux, macOS and Windows, and the MSRV and audit checks on Linux. An audit requires access to the RustSec advisory database.

The integration suite uses the actual framework. `#[laravel::test]` cases replace a configured S3 disk with `storage::fake`, intercept Cloudflare and page requests with `http::client::fake().prevent_stray_requests()`, and inspect dispatch with `queue::fake`. They execute both supplied jobs and an application-defined job with custom queue/connection options through `app.job(...)`. These tests never contact Cloudflare or object storage. Additional local transport fixtures cover HTTP encoding; the optional Chrome test uses a real local disk.

The suite covers native provider defaults and application overrides, view escaping, direct URLs, previews, fallback precedence, response filtering, command outcomes, shared throttling, pending-lock release, invalid provider output, cache expiry and image streaming. Job tests serialize and restore payloads through the framework runner; they do not run a Redis/database worker daemon or a real S3 service. CI fetches public Git dependencies anonymously, or uses `SPATIE_GITHUB_TOKEN` if configured.

Real Chrome capture is explicit and runs in Linux CI. Run it locally with:

```sh
OG_IMAGE_CHROME=/usr/bin/google-chrome cargo test --locked --test workflow captures_real_chrome -- --ignored
```

Set `OG_IMAGE_OUTPUT` to a directory to retain the generated PNG, JPEG, and WebP images for inspection. This test uses the real Browsershot backend, validates the decoded dimensions, writes files to a real local framework disk, and requests the framework image route. No external assets are used. The regular suite does not require Chrome; rustdoc capture examples that need an application or credentials compile without running those external operations.
