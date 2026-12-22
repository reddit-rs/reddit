//! Self-contained offline viewer pages.
//!
//! Each archive gets an `index.html` (inline CSS/JS, no external resources)
//! with a post grid and a lightbox. Media loads from `media/` when
//! downloaded, then falls back to the remote URLs. The output root gets a hub
//! page linking every archive.

use crate::archive::{ArchiveEntry, PostsFile};
use crate::media::{AssetKind, ManifestItem};
use crate::models::{MediaKind, Post, SubredditInfo};
use crate::target::Target;
use serde::Serialize;
use std::collections::HashMap;

const ARCHIVE_TEMPLATE: &str = include_str!("archive.html");
const HUB_TEMPLATE: &str = include_str!("hub.html");
const DATA_PLACEHOLDER: &str = "__DATA__";

/// Data of `archive.html`.
#[derive(Serialize)]
struct ArchivePage<'a> {
    target: TargetView<'a>,
    about: Option<AboutView<'a>>,
    posts: Vec<PostView<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TargetView<'a> {
    name: &'a str,
    display: String,
    sort: String,
    fetched_at: &'a str,
}

#[derive(Serialize)]
struct AboutView<'a> {
    title: Option<&'a str>,
    description: Option<&'a str>,
    subscribers: Option<i64>,
    over18: bool,
    icon: Option<MediaView<'a>>,
    banner: Option<MediaView<'a>>,
}

#[derive(Serialize)]
struct PostView<'a> {
    title: &'a str,
    author: &'a str,
    permalink: &'a str,
    /// Link target, unless it is the post itself.
    link: Option<&'a str>,
    domain: Option<&'a str>,
    date: Option<&'a str>,
    score: Option<i64>,
    ratio: Option<f64>,
    comments: Option<i64>,
    flair: Option<&'a str>,
    nsfw: bool,
    spoiler: bool,
    stickied: bool,
    selftext: Option<&'a str>,
    #[serde(rename = "type")]
    kind: MediaKind,
    media: Vec<Slide<'a>>,
    thumb: Option<MediaView<'a>>,
}

/// One lightbox slide; at least one side is present.
#[derive(Serialize)]
struct Slide<'a> {
    img: Option<MediaView<'a>>,
    video: Option<MediaView<'a>>,
}

/// Sources of a file, in the order the viewer tries them.
#[derive(Clone, Serialize)]
struct MediaView<'a> {
    local: String,
    remote: &'a str,
    fallback: Option<&'a str>,
    w: Option<u32>,
    h: Option<u32>,
}

impl<'a> From<&'a ManifestItem> for MediaView<'a> {
    fn from(item: &'a ManifestItem) -> Self {
        Self {
            local: item.web_path(),
            remote: &item.url,
            fallback: item.fallback.as_deref(),
            w: item.width,
            h: item.height,
        }
    }
}

/// Data of `hub.html`.
#[derive(Serialize)]
struct HubPage<'a> {
    archives: Vec<&'a ArchiveEntry>,
}

/// Manifest items by post id, kind and gallery index.
struct MediaIndex<'a>(HashMap<(&'a str, AssetKind, Option<usize>), &'a ManifestItem>);

impl<'a> MediaIndex<'a> {
    fn new(manifest: &'a [ManifestItem]) -> Self {
        let key = |item: &'a ManifestItem| (item.post_id.as_str(), item.kind, item.index);
        Self(manifest.iter().map(|item| (key(item), item)).collect())
    }

    fn get(&self, post_id: &str, kind: AssetKind, index: Option<usize>) -> Option<MediaView<'a>> {
        self.0
            .get(&(post_id, kind, index))
            .map(|&item| MediaView::from(item))
    }

    /// `None` when neither the still nor the video was selected.
    fn slide(&self, post: &Post, still: AssetKind, index: Option<usize>) -> Option<Slide<'a>> {
        let img = self.get(&post.id, still, index);
        let video = self.get(&post.id, AssetKind::Video, index);
        (img.is_some() || video.is_some()).then_some(Slide { img, video })
    }

    fn slides(&self, post: &Post) -> Vec<Slide<'a>> {
        if post.gallery.is_empty() {
            return self
                .slide(post, AssetKind::Image, None)
                .into_iter()
                .collect();
        }
        post.gallery
            .iter()
            .filter_map(|item| self.slide(post, AssetKind::Gallery, Some(item.index)))
            .collect()
    }
}

fn post_view<'a>(post: &'a Post, index: &MediaIndex<'a>) -> PostView<'a> {
    let media = index.slides(post);
    let first_video = media.first().and_then(|slide| slide.video.as_ref());
    let thumb = media
        .iter()
        .find_map(|slide| slide.img.as_ref())
        .or(first_video)
        .cloned();
    PostView {
        title: &post.title,
        author: &post.author,
        permalink: &post.permalink,
        link: post
            .url
            .as_deref()
            .filter(|url| !url.is_empty() && *url != post.permalink),
        domain: post.domain.as_deref(),
        date: post.datetime.as_deref(),
        score: post.score,
        ratio: post.upvote_ratio,
        comments: post.num_comments,
        flair: post.link_flair_text.as_deref(),
        nsfw: post.over_18,
        spoiler: post.spoiler,
        stickied: post.stickied,
        selftext: post.selftext.as_deref(),
        kind: post.media_kind(),
        media,
        thumb,
    }
}

/// Embed `data` as JSON. `<` is escaped so that post text can neither close
/// the `<script>` element nor open a comment inside it.
fn render<T: Serialize>(template: &str, data: &T) -> String {
    let json = serde_json::to_string(data)
        .expect("viewer data is always serializable")
        .replace('<', "\\u003c");
    template.replacen(DATA_PLACEHOLDER, &json, 1)
}

/// Render an archive's viewer. Items in `manifest` that were not downloaded
/// fall back to their remote URLs.
pub(crate) fn render_archive(
    target: &Target,
    about: Option<&SubredditInfo>,
    file: &PostsFile,
    manifest: &[ManifestItem],
) -> String {
    let index = MediaIndex::new(manifest);
    let sort = if file.sort.uses_time() {
        format!("{} · {}", file.sort.as_str(), file.time.as_str())
    } else {
        file.sort.as_str().to_owned()
    };
    let page = ArchivePage {
        target: TargetView {
            name: target.name(),
            display: target.to_string(),
            sort,
            fetched_at: &file.fetched_at,
        },
        about: about.map(|about| AboutView {
            title: about.title.as_deref(),
            description: about.description.as_deref(),
            subscribers: about.subscribers,
            over18: about.over_18,
            icon: index.get("", AssetKind::Icon, None),
            banner: index.get("", AssetKind::Banner, None),
        }),
        posts: file
            .posts
            .iter()
            .map(|post| post_view(post, &index))
            .collect(),
    };
    render(ARCHIVE_TEMPLATE, &page)
}

/// Render the output-root hub, most recently fetched archives first.
pub(crate) fn render_hub(entries: &[ArchiveEntry]) -> String {
    let mut archives: Vec<&ArchiveEntry> = entries.iter().collect();
    archives.sort_by(|a, b| {
        b.fetched_at
            .cmp(&a.fetched_at)
            .then_with(|| a.dir.cmp(&b.dir))
    });
    render(HUB_TEMPLATE, &HubPage { archives })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::normalize;
    use crate::media::{Selection, manifest};
    use crate::models::{Sort, TimeFilter};
    use serde_json::json;

    fn gallery_post() -> Post {
        normalize::post(
            &json!({
                "id": "g1",
                "title": "gallery </script> post",
                "author": "someone",
                "permalink": "/r/testsub/comments/g1/gallery/",
                "url": "https://www.reddit.com/gallery/g1",
                "created_utc": 1700100000.0,
                "is_gallery": true,
                "gallery_data": {"items": [{"media_id": "a"}, {"media_id": "b"}]},
                "media_metadata": {
                    "a": {"m": "image/jpg", "s": {"u": "https://preview.redd.it/a.jpg", "x": 100, "y": 200}},
                    "b": {"m": "image/png", "s": {"u": "https://preview.redd.it/b.png", "x": 300, "y": 400}}
                }
            }),
            "https://i.redd.it",
        )
    }

    fn image_post() -> Post {
        normalize::post(
            &json!({
                "id": "i1",
                "title": "image post",
                "permalink": "/r/testsub/comments/i1/image/",
                "url": "https://i.redd.it/i1.jpeg",
                "preview": {"images": [{"source": {"url": "https://preview.redd.it/i1.jpeg?s=1", "width": 1080, "height": 1080}}]}
            }),
            "https://i.redd.it",
        )
    }

    #[test]
    fn archive_page_embeds_posts_media_and_metadata() {
        let target = Target::subreddit("testsub").unwrap();
        let file = PostsFile {
            target: target.to_string(),
            sort: Sort::Top,
            time: TimeFilter::Week,
            fetched_at: "2026-09-28T12:00:00+00:00".into(),
            posts: vec![gallery_post(), image_post()],
        };
        let manifest = manifest::build(None, &file.posts, &Selection::default(), None).items;
        let about = normalize::subreddit(&json!({
            "data": {"display_name": "testsub", "title": "Test Sub", "subscribers": 10, "over18": true}
        }));
        let html = render_archive(&target, Some(&about), &file, &manifest);

        for expected in [
            "r/testsub",
            "Test Sub",
            "top · week",
            "media/posts/g1_00.jpg",
            "media/posts/g1_01.png",
            "media/posts/i1.jpg",
            "https://preview.redd.it/a.jpg",
            "https://i.redd.it/i1.jpeg",
            "\"type\":\"gallery\"",
            "\"fetchedAt\":\"2026-09-28",
            "\\u003c/script> post",
        ] {
            assert!(html.contains(expected), "missing {expected}");
        }
        assert!(
            !html.contains("</script> post"),
            "data must not close the script"
        );
        assert!(!html.contains(DATA_PLACEHOLDER));
    }

    #[test]
    fn hub_lists_archives_newest_first() {
        let entry = |dir: &str, fetched: &str, viewer| ArchiveEntry {
            dir: dir.into(),
            display: dir.replace('_', "/"),
            title: None,
            icon: Some(format!("{dir}/media/subreddit_icon.png")),
            icon_remote: None,
            posts: 3,
            fetched_at: Some(fetched.into()),
            over_18: false,
            viewer,
        };
        let html = render_hub(&[
            entry("r_old", "2026-01-01T00:00:00+00:00", false),
            entry("u_new", "2026-09-01T00:00:00+00:00", true),
        ]);
        let (new, old) = (
            html.find("\"dir\":\"u_new\""),
            html.find("\"dir\":\"r_old\""),
        );
        assert!(new.unwrap() < old.unwrap());
        assert!(html.contains("\"viewer\":false"));
        assert!(!html.contains(DATA_PLACEHOLDER));
        assert!(render_hub(&[]).contains("No archives yet"));
    }
}
