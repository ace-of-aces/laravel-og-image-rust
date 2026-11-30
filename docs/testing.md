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
cargo package --locked
```

Set `RUSTDOCFLAGS` to `-D warnings` when running the documentation commands. In POSIX shells, prefix each command with `RUSTDOCFLAGS='-D warnings'`. In PowerShell, first run `$env:RUSTDOCFLAGS = '-D warnings'`.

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

The integration suite uses the actual framework, a disposable local disk, and local HTTP provider fixtures. It never calls production Cloudflare or any production blog. Queue tests serialize and restore jobs through the framework test runner; they do not run a Redis/database worker daemon.

Real Chrome capture is explicit and runs in Linux CI. Run it locally with:

```sh
OG_IMAGE_CHROME=/usr/bin/google-chrome cargo test --locked --test workflow captures_real_chrome -- --ignored
```

Set `OG_IMAGE_OUTPUT` to a directory to retain the generated PNG, JPEG, and WebP images for inspection. This test uses the real Browsershot backend, validates the decoded dimensions, writes files to a real local framework disk, and requests the framework image route. No external assets are used. The regular suite does not require Chrome; rustdoc capture examples that need an application or credentials compile without running those external operations.
