//! Fixtures, mock endpoints and assertions shared by the end-to-end tests.

use reddit::{Config, ManifestItem, Summary, Target};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

pub fn gallery_post(uri: &str) -> Value {
    json!({
        "id": "g1",
        "name": "t3_g1",
        "title": "Jane gallery",
        "author": "poster",
        "subreddit": "testsub",
        "permalink": "/r/testsub/comments/g1/jane_gallery/",
        "url": "https://www.reddit.com/gallery/g1",
        "created_utc": 1700100000.0,
        "score": 100,
        "num_comments": 4,
        "over_18": true,
        "is_gallery": true,
        "gallery_data": {"items": [
            {"media_id": "m0", "id": 1},
            {"media_id": "m1", "caption": "two", "id": 2},
            {"media_id": "m2", "id": 3}
        ]},
        "media_metadata": {
            "m0": {
                "status": "valid", "e": "Image", "m": "image/jpg",
                "s": {"u": format!("{uri}/prev/m0.jpg?width=800&format=pjpg&s=sig"), "x": 800, "y": 1200}
            },
            "m1": {
                "status": "valid", "e": "Image", "m": "image/png",
                "s": {"u": format!("{uri}/prev/m1.png?width=640"), "x": 640, "y": 640}
            },
            "m2": {
                "status": "valid", "e": "AnimatedImage", "m": "image/png",
                "s": {"u": format!("{uri}/prev/m2.png?width=500"), "mp4": format!("{uri}/m2.mp4"), "x": 500, "y": 500}
            }
        }
    })
}

pub fn image_post(uri: &str, id: &str, created: f64) -> Value {
    json!({
        "id": id,
        "name": format!("t3_{id}"),
        "title": format!("Image {id}"),
        "author": "poster",
        "subreddit": "testsub",
        "permalink": format!("/r/testsub/comments/{id}/image/"),
        "url": format!("{uri}/i/{id}.jpeg"),
        "domain": "i.redd.it",
        "post_hint": "image",
        "created_utc": created,
        "thumbnail": format!("{uri}/thumbs/{id}.jpg"),
        "preview": {"images": [{"source": {
            "url": format!("{uri}/prev/{id}.jpeg?s=1"),
            "width": 1080, "height": 1080
        }}]}
    })
}

pub fn video_post(uri: &str) -> Value {
    json!({
        "id": "v1",
        "name": "t3_v1",
        "title": "Clip",
        "author": "poster",
        "subreddit": "testsub",
        "permalink": "/r/testsub/comments/v1/clip/",
        "url": "https://v.redd.it/v1",
        "post_hint": "hosted:video",
        "created_utc": 1699900000.0,
        "is_video": true,
        "preview": {"images": [{"source": {"url": format!("{uri}/prev/v1.jpg"), "width": 720, "height": 1280}}]},
        "media": {"reddit_video": {
            "fallback_url": format!("{uri}/v/v1.mp4?source=fallback"),
            "width": 720, "height": 1280, "duration": 10.0
        }}
    })
}

pub fn listing(after: Option<&str>, posts: Vec<Value>) -> Value {
    let children: Vec<Value> = posts
        .into_iter()
        .map(|data| json!({"kind": "t3", "data": data}))
        .collect();
    json!({"kind": "Listing", "data": {"after": after, "children": children}})
}

pub fn page_one(uri: &str) -> Value {
    listing(
        Some("t3_g1"),
        vec![
            gallery_post(uri),
            image_post(uri, "i1", 1700000000.0),
            video_post(uri),
        ],
    )
}

pub async fn mount_json(server: &MockServer, at: &str, body: Value) {
    Mock::given(method("GET"))
        .and(path(at))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

pub async fn mount_file(server: &MockServer, at: &str, content_type: Option<&str>, body: Vec<u8>) {
    let mut response = ResponseTemplate::new(200).set_body_bytes(body);
    if let Some(content_type) = content_type {
        response = response.insert_header("content-type", content_type);
    }
    Mock::given(method("GET"))
        .and(path(at))
        .respond_with(response)
        .mount(server)
        .await;
}

/// `r/testsub` (two pages), `r/second`, `u/testuser`, `r/forbidden` and media.
pub async fn mount_api(server: &MockServer) {
    let uri = server.uri();
    mount_json(
        server,
        "/r/testsub/about.json",
        json!({"kind": "t5", "data": {
            "display_name": "testsub",
            "title": "Test Sub",
            "public_description": "a test subreddit",
            "subscribers": 1234,
            "over18": true,
            "icon_img": format!("{uri}/art/icon.png?width=256"),
            "banner_background_image": format!("{uri}/art/banner.jpg")
        }}),
    )
    .await;
    for sort in ["hot", "new"] {
        Mock::given(method("GET"))
            .and(path(format!("/r/testsub/{sort}.json")))
            .and(query_param_is_missing("after"))
            .respond_with(ResponseTemplate::new(200).set_body_json(page_one(&uri)))
            .mount(server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/r/testsub/hot.json"))
        .and(query_param("after", "t3_g1"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(listing(None, vec![image_post(&uri, "i2", 1699800000.0)])),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/r/testsub/new.json"))
        .and(query_param("after", "t3_g1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(listing(None, vec![])))
        .mount(server)
        .await;

    let mut user_page = page_one(&uri);
    user_page["data"]["after"] = Value::Null;
    mount_json(server, "/user/testuser/submitted.json", user_page).await;

    mount_json(
        server,
        "/r/second/about.json",
        json!({"kind": "t5", "data": {"display_name": "second", "title": "Second Sub", "icon_img": format!("{uri}/art/icon.png")}}),
    )
    .await;
    mount_json(
        server,
        "/r/second/hot.json",
        listing(None, vec![image_post(&uri, "s1", 1700000000.0)]),
    )
    .await;

    Mock::given(method("GET"))
        .and(path("/r/forbidden/hot.json"))
        .respond_with(ResponseTemplate::new(403).set_body_string("blocked"))
        .mount(server)
        .await;

    for at in [
        "/art/icon.png",
        "/art/banner.jpg",
        "/m0.jpg",
        "/m1.png",
        "/m2.png",
        "/m2.mp4",
        "/prev/v1.jpg",
        "/i/i1.jpeg",
        "/i/i2.jpeg",
        "/i/s1.jpeg",
        "/v/v1.mp4",
    ] {
        mount_file(server, at, None, format!("FAKE-{at}").into_bytes()).await;
    }
}

/// `r/gifs`: a GIF, a JPEG and a resizer URL served as JPEG. With
/// `broken_gif`, a GIF that 404s and whose fallback is a JPEG preview.
pub async fn mount_gifs(server: &MockServer, broken_gif: bool) {
    let uri = server.uri();
    let post = |id: &str, original: &str, preview: Option<&str>| {
        let mut post = json!({
            "id": id,
            "title": format!("Post {id}"),
            "permalink": format!("/r/gifs/comments/{id}/post/"),
            "url": format!("{uri}{original}"),
            "created_utc": 1700200000.0,
        });
        if let Some(preview) = preview {
            post["preview"] = json!({"images": [{"source": {"url": format!("{uri}{preview}"), "width": 200, "height": 200}}]});
        }
        post
    };
    let mut posts = vec![post("a1", "/i/animated.gif", Some("/prev/animated.jpg"))];
    if broken_gif {
        posts.push(post("b1", "/i/broken.gif", Some("/prev/broken.jpg")));
    }
    posts.push(post("j1", "/i/still.jpg", Some("/prev/still.jpg")));
    // Reddit's resizer serves JPEG for `….png?format=pjpg`.
    posts.push(post("p1", "/x/thumb.png?format=pjpg&auto=webp&s=1", None));
    mount_json(
        server,
        "/r/gifs/about.json",
        json!({"data": {"display_name": "gifs"}}),
    )
    .await;
    mount_json(server, "/r/gifs/hot.json", listing(None, posts)).await;

    for (at, mime) in [
        ("/i/animated.gif", "image/gif"),
        ("/prev/animated.jpg", "image/jpeg"),
        ("/i/still.jpg", "image/jpeg"),
        ("/prev/still.jpg", "image/jpeg"),
        ("/x/thumb.png", "image/jpeg"),
        ("/prev/broken.jpg", "image/jpeg"),
    ] {
        mount_file(server, at, Some(mime), format!("FAKE-{at}").into_bytes()).await;
    }
    Mock::given(method("GET"))
        .and(path("/i/broken.gif"))
        .respond_with(ResponseTemplate::new(404))
        .mount(server)
        .await;
}

pub fn png(w: u32, h: u32) -> Vec<u8> {
    let image =
        image::RgbaImage::from_fn(w, h, |x, _| image::Rgba([(x % 255) as u8, 40, 200, 255]));
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

pub fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::new_rgb8(w, h)
        .write_to(
            &mut std::io::Cursor::new(&mut out),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    out
}

/// `r/imaging`: an oversized PNG and a small JPEG (real image data).
pub async fn mount_imaging(server: &MockServer) {
    let uri = server.uri();
    let post = |id: &str, file: &str, w: u32, h: u32| {
        json!({
            "id": id,
            "title": id,
            "permalink": format!("/r/imaging/comments/{id}/"),
            "url": format!("{uri}{file}"),
            "created_utc": 1700300000.0,
            "preview": {"images": [{"source": {"url": format!("{uri}/prev/{id}.jpg"), "width": w, "height": h}}]}
        })
    };
    mount_json(
        server,
        "/r/imaging/about.json",
        json!({"data": {"display_name": "imaging"}}),
    )
    .await;
    mount_json(
        server,
        "/r/imaging/hot.json",
        listing(
            None,
            vec![
                post("big1", "/i/big.png", 2000, 1000),
                post("small1", "/i/small.jpg", 300, 200),
            ],
        ),
    )
    .await;
    mount_file(server, "/i/big.png", Some("image/png"), png(2000, 1000)).await;
    mount_file(server, "/i/small.jpg", Some("image/jpeg"), jpeg(300, 200)).await;
}

/// A config for `name` against the mock server, without pacing delays.
pub fn config(server: &MockServer, out: &Path, target: Target) -> Config {
    let mut config = Config::new(target);
    config.out_dir = out.to_path_buf();
    config.api_base = server.uri();
    config.media_base = server.uri();
    config.page_delay = Duration::ZERO;
    config
}

pub fn testsub(server: &MockServer, out: &Path) -> Config {
    config(server, out, Target::subreddit("testsub").unwrap())
}

pub async fn run(config: &Config) -> Summary {
    reddit::run(config).await.unwrap()
}

pub fn read_json(path: PathBuf) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

pub fn manifest(archive: &Path) -> Vec<ManifestItem> {
    serde_json::from_slice(&std::fs::read(archive.join("manifest.json")).unwrap()).unwrap()
}

pub async fn requests_to(server: &MockServer, filter: impl Fn(&str) -> bool) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_owned())
        .filter(|p| filter(p))
        .collect()
}

pub async fn media_requests(server: &MockServer) -> usize {
    requests_to(server, |p| !p.ends_with(".json")).await.len()
}

pub fn assert_files(dir: &Path, present: &[&str], absent: &[&str]) {
    for file in present {
        assert!(dir.join(file).is_file(), "missing {file}");
    }
    for file in absent {
        assert!(!dir.join(file).exists(), "unexpected {file}");
    }
}
