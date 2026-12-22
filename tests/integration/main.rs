//! End-to-end runs against a mocked Reddit API and mocked media hosts.

mod support;

use reddit::{
    AssetKind, ConvertFormat, Cookies, Error, MediaFormat, PostsMode, Size, Sort, Target,
};
use serde_json::json;
use std::num::NonZeroU64;
use support::*;
use tempfile::tempdir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn default_run_saves_the_first_page_and_its_images() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let summary = run(&testsub(&server, out.path())).await;
    assert_eq!((summary.posts, summary.posts_new), (3, 3));
    // icon, banner, 3 gallery images, 1 image post, 1 video preview
    assert_eq!(summary.media.total, 7);
    assert_eq!(summary.media.downloaded, 7);
    assert_eq!(summary.media.failed, 0);

    let archive = out.path().join("r_testsub");
    assert_files(
        &archive,
        &[
            "posts.json",
            "about.json",
            "raw.json",
            "manifest.json",
            "media/subreddit_icon.png",
            "media/subreddit_banner.jpg",
            "media/posts/g1_00.jpg",
            "media/posts/g1_01.png",
            "media/posts/g1_02.png",
            "media/posts/i1.jpg",
            "media/posts/v1.jpg",
        ],
        &["index.html", "media/posts/g1_02.mp4", "media/posts/v1.mp4"],
    );

    use AssetKind::*;
    let items = manifest(&archive);
    let kinds: Vec<_> = items.iter().map(|i| i.kind).collect();
    assert_eq!(
        kinds,
        [Icon, Banner, Gallery, Gallery, Gallery, Image, Image]
    );
    assert_eq!(items[2].url, format!("{}/m0.jpg", server.uri()));
    assert_eq!(
        items[2].fallback,
        Some(format!(
            "{}/prev/m0.jpg?width=800&format=pjpg&s=sig",
            server.uri()
        ))
    );

    let posts = read_json(archive.join("posts.json"));
    assert_eq!(posts["target"], "r/testsub");
    assert_eq!(posts["sort"], "hot");
    assert_eq!(posts["posts"].as_array().unwrap().len(), 3);
    assert_eq!(posts["posts"][0]["gallery"][1]["caption"], "two");
    assert_eq!(posts["posts"][0]["gallery"][2]["kind"], "animated");
    assert_eq!(
        read_json(archive.join("about.json"))["about"]["title"],
        "Test Sub"
    );
}

#[tokio::test]
async fn pagination_videos_and_gallery_limit() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.posts = PostsMode::All;
    config.media.videos = true;
    config.media.gallery_limit = Some(2);
    assert_eq!(run(&config).await.posts, 4);
    assert_eq!(
        requests_to(&server, |p| p == "/r/testsub/hot.json")
            .await
            .len(),
        2
    );

    assert_files(
        &out.path().join("r_testsub/media/posts"),
        &["g1_00.jpg", "g1_01.png", "v1.mp4", "i2.jpg"],
        &["g1_02.png", "g1_02.mp4"],
    );
}

#[tokio::test]
async fn post_limits_set_the_page_size_and_continue_short_pages() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.sort = Sort::New;
    config.posts = PostsMode::Limit(NonZeroU64::new(5).unwrap());
    assert_eq!(run(&config).await.posts, 3);

    let requests = server.received_requests().await.unwrap();
    let pages: Vec<_> = requests
        .iter()
        .filter(|r| r.url.path() == "/r/testsub/new.json")
        .collect();
    assert_eq!(pages.len(), 2, "a short first page continues to the cursor");
    let first = pages[0].url.query().unwrap();
    assert!(
        first.contains("limit=5") && !first.contains("after="),
        "{first}"
    );
}

#[tokio::test]
async fn since_drops_older_fetched_posts() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.since = chrono::NaiveDate::from_ymd_opt(2023, 11, 14); // 1699920000
    assert_eq!(run(&config).await.posts, 2);
    let posts = read_json(out.path().join("r_testsub/posts.json"));
    let ids: Vec<_> = posts["posts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].clone())
        .collect();
    assert_eq!(ids, [json!("g1"), json!("i1")]);
}

#[tokio::test]
async fn cookies_and_user_agents_are_sent_to_reddit_only() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.cookies = Cookies::from_header("reddit_session=secret; csrf_token=tok").unwrap();
    config.user_agent = Some("Mozilla/5.0 (test)".into());
    run(&config).await;

    let requests = server.received_requests().await.unwrap();
    let listing = requests
        .iter()
        .find(|r| r.url.path() == "/r/testsub/hot.json")
        .unwrap();
    let cookie = listing.headers.get("cookie").unwrap().to_str().unwrap();
    assert!(cookie.contains("reddit_session=secret") && cookie.contains("csrf_token=tok"));
    assert!(cookie.contains("over18=1"), "NSFW opt-in is added");
    assert_eq!(
        listing.headers.get("user-agent").unwrap(),
        "Mozilla/5.0 (test)"
    );

    let media = requests.iter().find(|r| r.url.path() == "/m0.jpg").unwrap();
    assert_eq!(
        media.headers.get("referer").unwrap(),
        "https://www.reddit.com/"
    );
    assert!(
        media.headers.get("cookie").is_none(),
        "no session for non-Reddit hosts"
    );
}

#[tokio::test]
async fn default_user_agent_matches_the_emulated_browser() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();
    run(&testsub(&server, out.path())).await;

    let requests = server.received_requests().await.unwrap();
    let ua = requests[0]
        .headers
        .get("user-agent")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(ua.contains("Chrome/149"), "{ua}");
}

#[tokio::test]
async fn json_only_runs_skip_raw_dumps_and_media() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.download = false;
    config.save_raw = false;
    assert_eq!(run(&config).await.media.total, 0);
    assert_files(
        &out.path().join("r_testsub"),
        &["posts.json", "about.json"],
        &["raw.json", "manifest.json", "media"],
    );
}

#[tokio::test]
async fn subreddit_art_can_be_skipped() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.media.subreddit_art = false;
    assert_eq!(run(&config).await.media.total, 5);
    let items = manifest(&out.path().join("r_testsub"));
    assert!(items.iter().all(|i| i.kind.is_post_still()));
}

#[tokio::test]
async fn forbidden_listings_explain_and_leave_no_archive() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let config = config(&server, out.path(), Target::subreddit("forbidden").unwrap());
    let error = reddit::run(&config).await.unwrap_err();
    assert!(matches!(error, Error::AccessDenied { .. }), "{error}");
    assert!(error.to_string().contains("403"), "{error}");
    assert!(!out.path().join("r_forbidden").exists());
}

#[tokio::test]
async fn rate_limited_listings_wait_and_retry() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/r/busy/hot.json"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    mount_json(
        &server,
        "/r/busy/hot.json",
        listing(None, vec![json!({"id": "x1", "title": "ok"})]),
    )
    .await;
    let out = tempdir().unwrap();

    let mut config = config(&server, out.path(), Target::subreddit("busy").unwrap());
    config.download = false;
    assert_eq!(run(&config).await.posts, 1);
    assert_eq!(
        requests_to(&server, |p| p == "/r/busy/hot.json")
            .await
            .len(),
        2
    );
}

#[tokio::test]
async fn user_targets_use_the_submitted_listing() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let config = config(&server, out.path(), Target::user("testuser").unwrap());
    assert_eq!(run(&config).await.posts, 3);
    assert!(out.path().join("u_testuser/posts.json").is_file());
    assert!(
        requests_to(&server, |p| p.contains("about"))
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn offline_viewers_and_hub_link_every_archive() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    for target in ["testsub", "second"] {
        let mut config = config(&server, out.path(), Target::subreddit(target).unwrap());
        config.offline = true;
        run(&config).await;
    }

    let viewer = std::fs::read_to_string(out.path().join("r_testsub/index.html")).unwrap();
    for expected in [
        "Test Sub",
        "a test subreddit",
        "Jane gallery",
        "media/posts/g1_00.jpg",
        "media/posts/i1.jpg",
        "media/subreddit_icon.png",
        "href=\"../index.html\"",
    ] {
        assert!(viewer.contains(expected), "viewer is missing {expected}");
    }
    let hub = std::fs::read_to_string(out.path().join("index.html")).unwrap();
    assert!(hub.contains("\"dir\":\"r_testsub\"") && hub.contains("\"dir\":\"r_second\""));
    assert!(!hub.contains("\"viewer\":false"));
}

#[tokio::test]
async fn reruns_use_cached_media_and_refetch_empty_files() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();
    let config = testsub(&server, out.path());

    let first = run(&config).await;
    assert_eq!((first.media.downloaded, first.media.cached), (7, 0));
    let fetched = media_requests(&server).await;
    assert_eq!(fetched, 7);

    let second = run(&config).await;
    assert_eq!(second.posts_new, 0);
    assert_eq!((second.media.downloaded, second.media.cached), (0, 7));
    assert_eq!(
        media_requests(&server).await,
        fetched,
        "cached media is not requested"
    );

    // an interrupted earlier run may leave an empty file behind
    let image = out.path().join("r_testsub/media/posts/i1.jpg");
    std::fs::write(&image, b"").unwrap();
    let third = run(&config).await;
    assert_eq!((third.media.downloaded, third.media.cached), (1, 6));
    assert!(std::fs::metadata(&image).unwrap().len() > 0);
    assert!(
        !out.path()
            .join("r_testsub/media/posts/i1.jpg.part")
            .exists()
    );
}

#[tokio::test]
async fn reruns_merge_posts_instead_of_replacing_them() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.posts = PostsMode::Limit(NonZeroU64::new(1).unwrap());
    assert_eq!(run(&config).await.posts, 1);

    config.posts = PostsMode::FirstPage;
    let second = run(&config).await;
    assert_eq!((second.posts, second.posts_new), (3, 2));
    let posts = read_json(out.path().join("r_testsub/posts.json"));
    let ids: Vec<_> = posts["posts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].clone())
        .collect();
    assert_eq!(ids, [json!("g1"), json!("i1"), json!("v1")]);
}

#[tokio::test]
async fn corrupt_archives_are_never_overwritten() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();
    let archive = out.path().join("r_testsub");
    std::fs::create_dir_all(&archive).unwrap();
    std::fs::write(archive.join("posts.json"), b"{truncated").unwrap();

    let error = reddit::run(&testsub(&server, out.path()))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("posts.json"), "{error}");
    assert_eq!(
        std::fs::read(archive.join("posts.json")).unwrap(),
        b"{truncated"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn format_selection_downloads_only_matching_media() {
    let server = MockServer::start().await;
    mount_gifs(&server, false).await;
    let out = tempdir().unwrap();

    let mut config = config(&server, out.path(), Target::subreddit("gifs").unwrap());
    config.media.formats = vec![MediaFormat::Gif];
    let summary = run(&config).await;
    assert_eq!(summary.posts, 3, "JSON keeps every post");
    assert_eq!((summary.media.total, summary.media.downloaded), (1, 1));
    assert_eq!(
        requests_to(&server, |p| !p.ends_with(".json")).await,
        ["/i/animated.gif"]
    );
}

#[tokio::test]
async fn mismatched_fallback_content_is_rejected() {
    let server = MockServer::start().await;
    mount_gifs(&server, true).await;
    let out = tempdir().unwrap();

    let mut config = config(&server, out.path(), Target::subreddit("gifs").unwrap());
    config.media.formats = vec![MediaFormat::Gif];
    let summary = run(&config).await;
    assert_eq!(summary.media.total, 2);
    assert_eq!((summary.media.downloaded, summary.media.failed), (1, 1));
    assert_files(
        &out.path().join("r_gifs/media/posts"),
        &["a1.gif"],
        &["b1.gif"],
    );
    // 404 is permanent: one request, then the fallback
    assert_eq!(
        requests_to(&server, |p| p == "/i/broken.gif").await.len(),
        1
    );
    assert_eq!(
        requests_to(&server, |p| p == "/prev/broken.jpg")
            .await
            .len(),
        1
    );
}

#[tokio::test]
async fn resizer_format_decides_the_stored_extension() {
    let server = MockServer::start().await;
    mount_gifs(&server, false).await;
    let out = tempdir().unwrap();

    let mut config = config(&server, out.path(), Target::subreddit("gifs").unwrap());
    config.media.formats = vec![MediaFormat::Jpg];
    let summary = run(&config).await;
    assert_eq!((summary.media.total, summary.media.downloaded), (2, 2));
    assert_files(
        &out.path().join("r_gifs/media/posts"),
        &["j1.jpg", "p1.jpg"],
        &["p1.png", "a1.gif"],
    );
}

#[tokio::test]
async fn selecting_a_video_format_implies_videos() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.media.formats = vec![MediaFormat::Mp4];
    let summary = run(&config).await;
    assert_eq!((summary.media.total, summary.media.downloaded), (2, 2));
    assert_files(
        &out.path().join("r_testsub/media/posts"),
        &["g1_02.mp4", "v1.mp4"],
        &["i1.jpg"],
    );
}

#[tokio::test]
async fn min_size_skips_small_stills() {
    let server = MockServer::start().await;
    mount_api(&server).await;
    let out = tempdir().unwrap();

    let mut config = testsub(&server, out.path());
    config.media.min_size = Size::new(768, 1024);
    let summary = run(&config).await;
    // art (no dimensions), m0 (800x1200) and i1 (1080x1080) remain
    assert_eq!((summary.media.total, summary.media.skipped), (4, 3));
    assert_eq!(summary.media.downloaded, 4);
    assert_files(
        &out.path().join("r_testsub/media/posts"),
        &["g1_00.jpg", "i1.jpg"],
        &["g1_01.png", "g1_02.png", "v1.jpg"],
    );
}

#[tokio::test]
async fn conversion_and_resizing_rewrite_new_downloads() {
    let server = MockServer::start().await;
    mount_imaging(&server).await;
    let out = tempdir().unwrap();

    let mut config = config(&server, out.path(), Target::subreddit("imaging").unwrap());
    config.transforms.convert = Some(ConvertFormat::Jpg);
    config.transforms.max_size = Size::new(1344, 1792);
    let media = run(&config).await.media;
    assert_eq!(
        (
            media.downloaded,
            media.converted,
            media.resized,
            media.failed
        ),
        (2, 1, 1, 0)
    );

    let posts = out.path().join("r_imaging/media/posts");
    assert!(!posts.join("big1.png").exists());
    let big = image::open(posts.join("big1.jpg")).unwrap();
    assert_eq!((big.width(), big.height()), (1344, 672));
    assert_eq!(
        std::fs::read(posts.join("small1.jpg")).unwrap(),
        jpeg(300, 200),
        "matching images are stored byte-for-byte"
    );
}

#[tokio::test]
async fn conversion_never_touches_gifs() {
    let server = MockServer::start().await;
    mount_gifs(&server, false).await;
    let out = tempdir().unwrap();

    let mut config = config(&server, out.path(), Target::subreddit("gifs").unwrap());
    config.media.formats = vec![MediaFormat::Gif];
    config.transforms.convert = Some(ConvertFormat::Jpg);
    config.transforms.max_size = Size::new(10, 10);
    let media = run(&config).await.media;
    assert_eq!(
        (media.downloaded, media.converted, media.resized),
        (1, 0, 0)
    );
    assert_eq!(
        std::fs::read(out.path().join("r_gifs/media/posts/a1.gif")).unwrap(),
        b"FAKE-/i/animated.gif"
    );
}
