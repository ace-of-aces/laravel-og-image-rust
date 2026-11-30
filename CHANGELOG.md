# Changelog

All notable changes to `spatie-laravel-og-image` will be documented in this file.

## Unreleased

- Rename the Cargo package to `spatie-laravel-og-image`, retaining `spatie_og_image` imports.
- Add a package-tools native provider with typed environment defaults, views, optional routes, and clear/generate commands.
- Add native view templates, direct image URLs, opt-in HTML middleware, and replaceable fallback, rendering, serving and job-dispatch actions.
- Add configurable generation locks and queue/connection selection, with custom native jobs supported through the standard retry/uniqueness policy.
- Use the framework HTTP client and fakes for Cloudflare, object storage and worker integration coverage.
- OG-image service with template previews, content-hashed rendering snapshots, cached metadata, unique queued generation, and streamed framework storage responses.
- Browsershot capture for local/remote Chrome and built-in Cloudflare Browser Run capture with shared throttling and retryable provider errors.
- Configurable dimensions, formats, fallback redirects, and cache headers.
