//! Archive Reddit listings as JSON and media, with an offline HTML viewer.
//!
//! Build a [`Config`] for a [`Target`] (see [`parse_target`] for names, paths
//! and URLs) and call [`run`]. Each run fetches the listing, merges it into
//! the archive saved by earlier runs, downloads missing media and optionally
//! renders the viewer.
//!
//! ```no_run
//! # async fn example() -> reddit::Result<()> {
//! let parsed = reddit::parse_target("https://www.reddit.com/r/rust/top/?t=week")?;
//! let mut config = reddit::Config::new(parsed.target);
//! config.sort = parsed.sort.unwrap_or_default();
//! config.time = parsed.time.unwrap_or_default();
//! config.cookies = reddit::Cookies::from_arg("cookies.txt")?;
//! config.offline = true;
//! let summary = reddit::run(&config).await?;
//! println!("{} posts", summary.posts);
//! # Ok(())
//! # }
//! ```
//!
//! The library never prints: progress and warnings go through the [`log`]
//! facade, so install any logger to see them.

mod api;
mod archive;
mod cookies;
mod error;
mod http;
mod media;
mod models;
mod pipeline;
mod target;
mod viewer;

pub use api::{MAX_PAGES, PostsMode};
pub use archive::{AboutFile, PostsFile};
pub use cookies::Cookies;
pub use error::{Error, Result};
pub use media::{AssetKind, ManifestItem, MediaReport, Selection, TransformOptions};
pub use models::{
    ConvertFormat, GalleryItem, GalleryKind, JpegQuality, MediaAsset, MediaFormat, MediaKind, Post,
    Size, Sort, SubredditInfo, TimeFilter, VideoInfo,
};
pub use pipeline::{Config, Summary, run};
pub use target::{ParsedTarget, Target, TargetKind, parse_target};
