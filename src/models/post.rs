//! Normalized posts and subreddit metadata.

use super::media::{MediaAsset, VideoInfo};
use serde::{Deserialize, Serialize};

/// What a gallery item shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GalleryKind {
    Image,
    /// An animated image with an MP4 rendition.
    Animated,
    Video,
}

/// One gallery item, in display order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GalleryItem {
    /// Position in `gallery_data.items`; used for file names.
    pub index: usize,
    pub media_id: String,
    pub kind: GalleryKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<MediaAsset>,
    /// Video rendition of animated items (downloaded with `--videos`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<VideoInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
}

/// The primary media of a post, as presented by the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Gallery,
    Video,
    Image,
    Link,
}

/// One normalized Reddit post.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Post {
    pub id: String,
    /// Full name (`t3_<id>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subreddit: String,
    /// Canonical Reddit URL of the post.
    pub permalink: String,
    /// Link target; equals the permalink for self posts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// Reddit's `post_hint` (`image`, `rich:video`, `link`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_hint: Option<String>,
    /// Unix timestamp (seconds).
    pub created_utc: i64,
    /// RFC 3339 rendering of [`Post::created_utc`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datetime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selftext: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upvote_ratio: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num_comments: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub num_crossposts: Option<i64>,
    #[serde(default)]
    pub over_18: bool,
    #[serde(default)]
    pub spoiler: bool,
    #[serde(default)]
    pub stickied: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub is_self: bool,
    #[serde(default)]
    pub is_video: bool,
    #[serde(default)]
    pub is_gallery: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link_flair_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_flair_text: Option<String>,
    /// Low-resolution listing thumbnail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
    /// Highest-resolution preview image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<MediaAsset>,
    /// Reddit-hosted video.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<VideoInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gallery: Vec<GalleryItem>,
}

impl Post {
    pub fn media_kind(&self) -> MediaKind {
        if !self.gallery.is_empty() {
            MediaKind::Gallery
        } else if self.video.is_some() {
            MediaKind::Video
        } else if self.preview.is_some() {
            MediaKind::Image
        } else {
            MediaKind::Link
        }
    }
}

/// Normalized subreddit metadata (`/about.json`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SubredditInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscribers: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_utc: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datetime: Option<String>,
    #[serde(default)]
    pub over_18: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<String>,
}
