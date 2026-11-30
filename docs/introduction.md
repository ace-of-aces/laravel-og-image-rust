---
title: Introduction
weight: 1
---

Generate Open Graph images from trusted application HTML. Put an inert `Template` in a page, prepare its HTML, and use the resulting image URL in social metadata. Preview mode renders only the template at its configured size, with styles from the page head.

The package caches a rendering snapshot and its settings. A SHA-256 hash identifies that snapshot, including the page's base URL, head, dimensions, format, scale, and quality. A queued job cannot capture newer HTML under an older URL. External assets are not downloaded into the snapshot: fingerprint your stylesheet, font, and image URLs when their contents change.

The image route never redirects to a storage backend. It streams a stored file, or schedules generation and returns an uncached fallback. Both generation job types use the same optional shared screenshot limiter.

This package is private and cannot be published with Cargo. Continue with [installation](installation-and-setup.md) and [usage](usage.md).
