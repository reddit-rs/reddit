<h1 align="center">reddit</h1>

<p align="center">
  <b>Archive Reddit listings as JSON and media, with an offline HTML viewer.</b><br>
  Subreddits · users · galleries · videos · incremental updates
</p>

<p align="center">
  <a href="https://github.com/reddit-rs/reddit/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/reddit-rs/reddit/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://crates.io/crates/reddit"><img alt="crates.io version" src="https://img.shields.io/crates/v/reddit"></a>
  <a href="https://www.npmjs.com/package/@rddt/cli"><img alt="npm version" src="https://img.shields.io/npm/v/%40rddt%2Fcli"></a>
  <a href="https://docs.rs/reddit"><img alt="API documentation" src="https://img.shields.io/docsrs/reddit"></a>
  <a href="#license"><img alt="License: MIT or Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue"></a>
</p>

<p align="center">
  <img width="760" alt="Terminal session: the first run saves 25 posts and 28 media files; a later run downloads only 7 new files" src="https://raw.githubusercontent.com/reddit-rs/reddit/main/docs/assets/terminal.svg">
</p>

[Quick start](#quick-start) · [Installation](#installation) · [How it works](#how-it-works) · [Recipes](#recipes) · [Limits](#good-to-know) · [Documentation](#documentation)

## Quick start

1. **Export cookies.** Save a Netscape-format `cookies.txt` from a browser signed in to Reddit.
2. **Run** the archiver:

   ```sh
   npx @rddt/cli pics --cookies cookies.txt --offline
   # Or use an installed native binary:
   reddit pics --cookies cookies.txt --offline
   ```

3. **Open** `output/index.html` to browse your archives.

> **Treat `cookies.txt` like a password:** never share or commit it. Anonymous
> requests may return HTTP 403; cookies only grant access to content your
> account can already view.

![An archived r/pics post open in the offline viewer's image lightbox](https://raw.githubusercontent.com/reddit-rs/reddit/main/screenshot.png)

## Installation

| Method       | Command                                                               | Platforms                          |
| ------------ | --------------------------------------------------------------------- | ---------------------------------- |
| **Homebrew** | `brew install reddit-rs/tap/reddit`                                   | macOS, Linux                       |
| **npm**      | `npm install -g @rddt/cli`                                            | macOS, Linux, Windows; Node.js 22+ |
| **Docker**   | [`ghcr.io/reddit-rs/reddit`](docs/docker.md)                          | linux/amd64, linux/arm64           |
| **Binary**   | [Latest release](https://github.com/reddit-rs/reddit/releases/latest) | macOS, Linux, Windows              |
| **Source**   | `cargo install reddit --locked`                                       | Rust 1.99+ and a C/C++ toolchain   |

Native builds cover x64 and arm64. The npm package only launches the matching
native binary, so Rust is not required. See
[distribution details](docs/install.md) for requirements and checksums.

## How it works

<p align="center">
  <img width="900" alt="Pipeline: fetch, merge, select, download, transform, view, with the file written by each step" src="https://raw.githubusercontent.com/reddit-rs/reddit/main/docs/assets/pipeline.svg">
</p>

By default, a run fetches the first listing page (about 25 posts), downloads
images, and skips videos. Repeating it merges posts and reuses the media already
on disk:

<p align="center">
  <img width="760" alt="Merging: fetched posts come first with fresh data, older archived posts are kept after them" src="https://raw.githubusercontent.com/reddit-rs/reddit/main/docs/assets/merge.svg">
</p>

Every target gets a self-contained directory:

```text
output/
├── index.html           ← hub linking every archive
├── r_pics/
│   ├── index.html       ← offline viewer
│   ├── posts.json       ← posts merged across runs
│   ├── about.json       ← subreddit metadata
│   ├── raw.json         ← latest raw listing
│   ├── manifest.json    ← selected media
│   └── media/           ← images, galleries, videos
└── u_spez/
    └── …
```

## Recipes

| Goal                                | Command                                                              |
| ----------------------------------- | -------------------------------------------------------------------- |
| Several listings, as far as they go | `reddit pics rust --posts 0 --offline`                               |
| A user's submissions                | `reddit u/spez --offline`                                            |
| Top of the week, from a URL         | `reddit 'https://www.reddit.com/r/rust/top/?t=week'`                 |
| Only GIFs                           | `reddit gifs --formats gif`                                          |
| Include videos                      | `reddit pics --videos`                                               |
| Large stills, downscaled, as JPEG   | `reddit pics --min-size 768x1024 --max-size 1344x1792 --convert jpg` |
| JSON only                           | `reddit pics --no-downloads`                                         |

Add `--cookies cookies.txt` to each command. All options are described in the
[usage guide](docs/usage.md) and `reddit --help`.

## Good to know

| Topic       | Behavior                                                                                 |
| ----------- | ---------------------------------------------------------------------------------------- |
| **History** | Reddit limits listings to about 1000 posts; `--posts 0` is not a complete history.       |
| **Videos**  | Reddit-hosted videos are saved without their separate audio track.                       |
| **Offline** | Downloaded media works offline; missing media may fall back to remote URLs.              |
| **Cookies** | Session cookies are only sent to Reddit over HTTPS, never to media CDNs or linked sites. |

## Documentation

| Guide                                 | Contents                                              |
| ------------------------------------- | ----------------------------------------------------- |
| [Usage](docs/usage.md)                | Options, authentication, output, and caching          |
| [Installation](docs/install.md)       | Binaries, Homebrew, and npm                           |
| [Docker](docs/docker.md)              | Published images and local builds                     |
| [Development](docs/development.md)    | Architecture, source layout, checks, and releases     |
| [Library API](https://docs.rs/reddit) | Rust API; see also the [example](examples/archive.rs) |
| [Changelog](CHANGELOG.md)             | User-visible changes                                  |

## License

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE), at your option.
Contributions are dual-licensed under the same terms unless explicitly stated otherwise.

This project is not affiliated with Reddit, Inc. Content belongs to its respective
owners. Archive only content you are allowed to access and respect Reddit's
[User Agreement](https://www.redditinc.com/policies/user-agreement) and rate limits.
