# Changelog

## 0.7.1 - 2026-12-23

### Changed

- npm packages are published with trusted publishing (GitHub OIDC) instead of a
  long-lived `NPM_TOKEN`, and the install check waits longer for new versions.

## 0.7.0 - 2026-12-22

This release restructures the library. The archive format is unchanged.

### Breaking

- Library functions return the typed `reddit::Error` instead of `anyhow::Error`.
- The library no longer prints. Progress and warnings go through the `log`
  facade; the CLI writes them to stderr and only the final summary to stdout.
- `TransformOptions::quality` is a `JpegQuality` and `Config::concurrency` a
  `NonZeroUsize`, so invalid values cannot be constructed.

### Fixed

- API and media requests share one retry policy; the last failed attempt no
  longer waits before reporting its error.
- Out-of-range rate-limit headers are ignored instead of causing a panic.
- The hub no longer uses a leftover `.part` file as a subreddit icon.
- Embedded viewer data escapes every `<`, so post text cannot open a comment
  inside the script element.

### Changed

- Sources are grouped into `api`, `media`, `models` and `viewer` modules, with
  the command-line program in `src/bin/reddit`.
- The documentation has animated illustrations, diagrams and reference tables.
- `anyhow` and Tokio's multi-threaded runtime are only required by the `cli`
  feature.

## 0.6.0 - 2026-10-16

This release restructures the crate. Archives and the library API are not
compatible with 0.5; re-run existing archives into a fresh output directory.

### Breaking

- Archive files are named `posts.json`, `about.json`, `raw.json` and
  `manifest.json` (previously `<name>_posts.json`, `<name>_about.json`,
  `<name>_posts_raw.json` and `media_manifest.json`).
- Media extensions are canonical: `.jpeg` sources are stored as `.jpg`.
- Manifest entries use `post_id`, a typed `kind` and `format` instead of
  `id`, `folder` and `ext`. Gallery items report `animated` instead of `gif`.
- Library: `Config::new(target)` replaces `Config::default()`; options are
  grouped into `Selection` and `TransformOptions`; `run` takes `&Config`;
  `Target` is validated on construction; `Cookies` replaces raw cookie
  strings; `PostsMode` is `FirstPage`, `Limit(n)` or `All`; `Summary.media`
  replaces the flat `media_*` counters. Internal modules are private.
- `--user-agent` defaults to the emulated browser's own User-Agent.
- Rust 1.99 or newer is required.

### Fixed

- The TLS fingerprint (Chrome 131) did not match the default User-Agent
  (Chrome 151); requests now consistently emulate Chrome 149.
- Gallery items with a video MIME type were saved as `.mp4` "stills"; they now
  use their preview frame.
- A nonexistent `--cookies` path was silently treated as an inline cookie;
  unreadable files are errors and expired cookies are ignored. One invalid
  cookie no longer drops the whole `Cookie` header.
- A corrupt `posts.json` was replaced by a new archive; the run now stops.
- Image conversion no longer blocks the async runtime.
- Permanent media errors (4xx) are no longer retried; `Retry-After` and
  Reddit's rate-limit headers are honored.
- Downloads are checked by content sniffing, so a converted file can no longer
  contain GIF data under a `.jpg` name.
- The viewer only links to `http(s)` URLs and sets the banner through the CSSOM.

### Changed

- The `clap` dependency is behind the default `cli` feature.
- Unused `regex` dependency and dead helpers were removed.
- Dependencies, Rust (1.99.1), Node.js (24.22.0) and GitHub Actions were updated.
