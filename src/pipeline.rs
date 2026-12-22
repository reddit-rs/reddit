//! Archive one listing: fetch, merge, save, download, render.

use crate::api::{Api, Listing, PostsMode, normalize};
use crate::archive::{self, AboutFile, Merged, PostsFile};
use crate::cookies::Cookies;
use crate::error::{Error, Result};
use crate::http::{self, MEDIA_ORIGIN, REDDIT_ORIGIN};
use crate::media::{Downloader, Manifest, MediaReport, Selection, TransformOptions, manifest};
use crate::models::{MediaFormat, Sort, SubredditInfo, TimeFilter};
use crate::target::{Target, TargetKind};
use crate::viewer;
use chrono::{NaiveDate, NaiveTime, Utc};
use log::{info, warn};
use serde_json::Value;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

const DEFAULT_CONCURRENCY: NonZeroUsize = NonZeroUsize::new(8).unwrap();
const DEFAULT_PAGE_DELAY: Duration = Duration::from_millis(1200);

/// Everything a run needs. Create with [`Config::new`] and adjust fields.
#[derive(Clone, Debug)]
pub struct Config {
    pub target: Target,
    /// Session cookies; empty for anonymous requests.
    pub cookies: Cookies,
    /// Replaces the emulated browser's User-Agent; should match the browser
    /// the cookies were exported from.
    pub user_agent: Option<String>,
    /// Output root; the archive is `<out_dir>/<r_|u_><name>/`.
    pub out_dir: PathBuf,
    pub posts: PostsMode,
    pub sort: Sort,
    /// Window for `top` and `controversial`.
    pub time: TimeFilter,
    /// Only keep fetched posts created on or after this day (UTC).
    pub since: Option<NaiveDate>,
    pub media: Selection,
    pub transforms: TransformOptions,
    /// Save the raw listing (`raw.json`).
    pub save_raw: bool,
    /// Download media; otherwise only JSON is written.
    pub download: bool,
    /// Write the offline viewer and the archive hub.
    pub offline: bool,
    /// Parallel media downloads.
    pub concurrency: NonZeroUsize,
    /// Pause between listing pages, to stay within Reddit's rate limits.
    pub page_delay: Duration,
    /// API origin (overridable for tests).
    pub api_base: String,
    /// Origin of original gallery images (overridable for tests).
    pub media_base: String,
}

impl Config {
    /// Defaults: first listing page, hot, all images (no videos), subreddit
    /// art, raw JSON, no viewer.
    pub fn new(target: Target) -> Self {
        Self {
            target,
            cookies: Cookies::default(),
            user_agent: None,
            out_dir: PathBuf::from("output"),
            posts: PostsMode::default(),
            sort: Sort::default(),
            time: TimeFilter::default(),
            since: None,
            media: Selection {
                subreddit_art: true,
                ..Selection::default()
            },
            transforms: TransformOptions::default(),
            save_raw: true,
            download: true,
            offline: false,
            concurrency: DEFAULT_CONCURRENCY,
            page_delay: DEFAULT_PAGE_DELAY,
            api_base: REDDIT_ORIGIN.into(),
            media_base: MEDIA_ORIGIN.into(),
        }
    }

    /// The archive directory of this target.
    pub fn archive_dir(&self) -> PathBuf {
        self.out_dir.join(self.target.dir_name())
    }
}

/// Outcome of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Posts in the archive after merging.
    pub posts: usize,
    /// Posts this run added.
    pub posts_new: usize,
    pub media: MediaReport,
}

/// Archive one listing.
pub async fn run(cfg: &Config) -> Result<Summary> {
    let http = http::client(cfg.user_agent.as_deref())?;
    let api = Api::new(http.clone(), &cfg.api_base, &cfg.cookies, cfg.page_delay);
    let dir = cfg.archive_dir();
    info!(
        "fetching {} (sort: {}, auth: {})",
        cfg.target,
        cfg.sort.as_str(),
        if cfg.cookies.is_empty() {
            "anonymous"
        } else {
            "cookies"
        }
    );

    // Read the existing archive first: a corrupt file must stop the run
    // before anything is overwritten.
    let previous = archive::load_posts(&dir).await?;
    let about = fetch_about(&api, &cfg.target).await;
    let raw = fetch_listing(&api, cfg).await?;
    let fetched = raw
        .iter()
        .map(|post| normalize::post(post, &cfg.media_base))
        .collect();
    let Merged { posts, added } = archive::merge_posts(fetched, previous);
    info!("posts: {} in archive ({added} new)", posts.len());

    let file = PostsFile {
        target: cfg.target.to_string(),
        sort: cfg.sort,
        time: cfg.time,
        fetched_at: Utc::now().to_rfc3339(),
        posts,
    };
    let raw = cfg.save_raw.then_some(raw.as_slice());
    save_documents(&dir, &file, about.as_ref(), raw).await?;

    let manifest = manifest::build(
        about.as_ref(),
        &file.posts,
        &cfg.media,
        cfg.transforms.convert,
    );
    log_media_options(cfg, &manifest);
    let mut media = MediaReport {
        skipped: manifest.skipped_small,
        ..MediaReport::default()
    };
    if cfg.download {
        archive::write_json(&dir.join(archive::MANIFEST_FILE), &manifest.items).await?;
        let cookie = cfg.cookies.header_value();
        let downloader = Downloader::new(http, cookie, cfg.transforms, cfg.concurrency);
        media += downloader.run(&manifest.items, &dir).await;
    } else {
        info!("media downloads skipped");
    }
    if cfg.offline {
        write_viewers(cfg, &dir, about.as_ref(), &file, &manifest).await?;
    }

    Ok(Summary {
        posts: file.posts.len(),
        posts_new: added,
        media,
    })
}

/// Subreddit metadata is optional: users and multis have none, and a
/// failure only costs the header and icon.
async fn fetch_about(api: &Api, target: &Target) -> Option<SubredditInfo> {
    if target.kind() != TargetKind::Subreddit || target.is_multi() {
        return None;
    }
    api.about(target)
        .await
        .inspect_err(|e| warn!("subreddit info unavailable: {}", e.chain()))
        .ok()
}

/// Raw posts of the configured listing that satisfy `since`.
async fn fetch_listing(api: &Api, cfg: &Config) -> Result<Vec<Value>> {
    let mut posts = api
        .listing(Listing {
            target: &cfg.target,
            sort: cfg.sort,
            time: cfg.time,
            posts: cfg.posts,
        })
        .await?;
    if let Some(day) = cfg.since {
        let earliest = day.and_time(NaiveTime::MIN).and_utc().timestamp();
        posts.retain(|post| normalize::created_utc(post) >= earliest);
    }
    Ok(posts)
}

async fn save_documents(
    dir: &Path,
    posts: &PostsFile,
    about: Option<&SubredditInfo>,
    raw: Option<&[Value]>,
) -> Result<()> {
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(Error::io("create", dir))?;
    if let Some(about) = about {
        let file = AboutFile {
            target: posts.target.clone(),
            fetched_at: posts.fetched_at.clone(),
            about: about.clone(),
        };
        archive::write_json(&dir.join(archive::ABOUT_FILE), &file).await?;
    }
    if let Some(raw) = raw {
        archive::write_json(&dir.join(archive::RAW_FILE), raw).await?;
    }
    archive::write_json(&dir.join(archive::POSTS_FILE), posts).await
}

/// Write this archive's viewer, then the hub listing every archive.
async fn write_viewers(
    cfg: &Config,
    dir: &Path,
    about: Option<&SubredditInfo>,
    file: &PostsFile,
    manifest: &Manifest,
) -> Result<()> {
    let page = viewer::render_archive(&cfg.target, about, file, &manifest.items);
    let path = dir.join(archive::INDEX_FILE);
    archive::write_atomic(&path, page.as_bytes()).await?;
    info!("viewer: {}", path.display());

    let archives = archive::scan(&cfg.out_dir).await?;
    let hub = cfg.out_dir.join(archive::INDEX_FILE);
    archive::write_atomic(&hub, viewer::render_hub(&archives).as_bytes()).await?;
    info!("hub: {} ({} archives)", hub.display(), archives.len());
    Ok(())
}

fn log_media_options(cfg: &Config, manifest: &Manifest) {
    let selection = &cfg.media;
    if !selection.formats.is_empty() {
        let formats: Vec<String> = selection.formats.iter().map(ToString::to_string).collect();
        info!("formats: {}", formats.join(", "));
    }
    if let Some(min) = selection.min_size {
        info!("min-size {min}: {} stills skipped", manifest.skipped_small);
    }
    let transforms = &cfg.transforms;
    if !transforms.is_noop() {
        let convert = transforms
            .convert
            .map(|format| format!("convert to {}", MediaFormat::from(format)));
        let resize = transforms.max_size.map(|max| format!("max size {max}"));
        let steps: Vec<String> = convert.into_iter().chain(resize).collect();
        info!(
            "transforms: {} (JPEG/PNG/BMP stills, quality {})",
            steps.join(", "),
            transforms.quality
        );
    }
    if cfg.download {
        info!("manifest: {} media files", manifest.items.len());
    }
}
