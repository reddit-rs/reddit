//! Reddit's JSON API: listings and subreddit metadata.

pub(crate) mod normalize;

use crate::cookies::Cookies;
use crate::error::{Error, Result};
use crate::http::{self, Failure};
use crate::models::{Sort, SubredditInfo, TimeFilter};
use crate::target::{Target, TargetKind};
use log::{info, warn};
use serde_json::Value;
use std::collections::HashSet;
use std::num::NonZeroU64;
use std::time::Duration;
use wreq::StatusCode;
use wreq::header::{ACCEPT, ACCEPT_LANGUAGE, COOKIE, HeaderMap, HeaderValue, REFERER};

/// Safety net for listings that keep returning cursors.
pub const MAX_PAGES: usize = 200;
/// Page size of the website.
const DEFAULT_PAGE_SIZE: u64 = 25;
/// Reddit's maximum page size.
const MAX_PAGE_SIZE: u64 = 100;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

/// How much of a listing to fetch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PostsMode {
    /// The first page, as a browser shows it (25 posts).
    #[default]
    FirstPage,
    /// Paginate until this many posts are collected.
    Limit(NonZeroU64),
    /// Paginate until the listing ends (Reddit caps history at ~1000 posts).
    All,
}

impl PostsMode {
    fn page_size(self) -> u64 {
        match self {
            Self::FirstPage => DEFAULT_PAGE_SIZE,
            Self::Limit(n) => n.get().min(MAX_PAGE_SIZE),
            Self::All => MAX_PAGE_SIZE,
        }
    }

    fn max_pages(self) -> usize {
        match self {
            Self::FirstPage => 1,
            Self::Limit(_) | Self::All => MAX_PAGES,
        }
    }

    fn cap(self) -> Option<usize> {
        match self {
            Self::Limit(n) => Some(usize::try_from(n.get()).unwrap_or(usize::MAX)),
            Self::FirstPage | Self::All => None,
        }
    }
}

/// A listing request.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Listing<'a> {
    pub target: &'a Target,
    pub sort: Sort,
    pub time: TimeFilter,
    pub posts: PostsMode,
}

impl Listing<'_> {
    fn path(&self) -> String {
        let base = self.target.api_path();
        match self.target.kind() {
            TargetKind::Subreddit => format!("{base}/{}.json", self.sort.as_str()),
            TargetKind::User => format!("{base}/submitted.json"),
        }
    }

    /// Query of the page after `cursor`, with `count` posts already seen.
    fn query(&self, count: usize, cursor: Option<String>) -> Vec<(&'static str, String)> {
        let mut query = vec![
            ("limit", self.posts.page_size().to_string()),
            ("raw_json", "1".to_owned()),
            ("count", count.to_string()),
        ];
        query.extend(cursor.map(|cursor| ("after", cursor)));
        if self.target.kind() == TargetKind::User {
            query.push(("sort", self.sort.as_str().to_owned()));
        }
        if self.sort.uses_time() {
            query.push(("t", self.time.as_str().to_owned()));
        }
        query
    }
}

/// One listing page: raw `t3` data objects and the cursor of the next page.
struct Page {
    posts: Vec<Value>,
    after: Option<String>,
}

impl Page {
    fn parse(target: &Target, mut data: Value) -> Result<Self> {
        let unexpected = |message: &str| Error::UnexpectedListing {
            target: target.to_string(),
            message: message.to_owned(),
        };
        if let Some(message) = normalize::non_empty(&data, "message") {
            return Err(unexpected(&message));
        }
        let Some(Value::Array(children)) = data.pointer_mut("/data/children").map(Value::take)
        else {
            return Err(unexpected("no data.children"));
        };
        Ok(Self {
            posts: children
                .into_iter()
                .filter(|child| child["kind"] == "t3")
                .map(|mut child| child["data"].take())
                .collect(),
            after: normalize::non_empty(&data["data"], "after"),
        })
    }
}

pub(crate) struct Api {
    http: wreq::Client,
    base: String,
    headers: HeaderMap,
    page_delay: Duration,
}

impl Api {
    /// `over18=1` is added unless supplied: NSFW listings answer 403 without
    /// the opt-in, and it is harmless elsewhere.
    pub fn new(http: wreq::Client, base: &str, cookies: &Cookies, page_delay: Duration) -> Self {
        let mut cookies = cookies.clone();
        cookies.insert_default("over18", "1");

        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.9"));
        if let Some(cookie) = cookies.header_value() {
            headers.insert(COOKIE, cookie);
        }
        Self {
            http,
            base: base.trim_end_matches('/').to_owned(),
            headers,
            page_delay,
        }
    }

    async fn get_json(
        &self,
        target: &Target,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Value> {
        let url = format!("{}{path}", self.base);
        let referer = format!("{}{}/", self.base, target.api_path());
        let request = || {
            self.http
                .get(&url)
                .headers(self.headers.clone())
                .header(REFERER, &referer)
                .query(query)
                .timeout(REQUEST_TIMEOUT)
        };
        let (value, budget_wait) = http::fetch(&url, request, |payload| {
            let value = serde_json::from_slice(&payload.body)
                .map_err(|e| Failure::transient(Error::NotJson(e)))?;
            Ok((value, http::budget_exhausted(&payload.headers)))
        })
        .await
        .map_err(|error| match error {
            Error::Status(status) if status == StatusCode::FORBIDDEN => Error::AccessDenied {
                target: target.to_string(),
            },
            error => error.for_url(&url),
        })?;
        if let Some(wait) = budget_wait {
            info!("rate limit budget used up, waiting {}s", wait.as_secs());
            tokio::time::sleep(wait).await;
        }
        Ok(value)
    }

    /// Subreddit metadata (`/r/<name>/about.json`).
    pub async fn about(&self, target: &Target) -> Result<SubredditInfo> {
        let path = format!("{}/about.json", target.api_path());
        let value = self
            .get_json(target, &path, &[("raw_json", "1".into())])
            .await?;
        Ok(normalize::subreddit(&value))
    }

    /// Fetch a listing; returns the raw `t3` data objects, deduplicated, in
    /// listing order.
    pub async fn listing(&self, request: Listing<'_>) -> Result<Vec<Value>> {
        let target = request.target;
        let path = request.path();
        let cap = request.posts.cap().unwrap_or(usize::MAX);
        let mut posts: Vec<Value> = Vec::new();
        let mut seen = HashSet::new();
        let mut cursor = None;

        for number in 1..=request.posts.max_pages() {
            if number > 1 {
                tokio::time::sleep(self.page_delay).await;
            }
            let query = request.query(posts.len(), cursor);
            let page = Page::parse(target, self.get_json(target, &path, &query).await?)?;

            let before = posts.len();
            posts.extend(
                page.posts.into_iter().filter(|post| {
                    normalize::non_empty(post, "id").is_some_and(|id| seen.insert(id))
                }),
            );
            let added = posts.len() - before;
            info!("page {number}: +{added} posts ({} total)", posts.len());

            if posts.len() >= cap || page.after.is_none() || added == 0 {
                break;
            }
            cursor = page.after;
            if number == MAX_PAGES {
                warn!("stopped after {MAX_PAGES} pages");
            }
        }
        posts.truncate(cap);
        Ok(posts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posts_modes_map_to_pages() {
        let five = PostsMode::Limit(NonZeroU64::new(5).unwrap());
        let many = PostsMode::Limit(NonZeroU64::new(500).unwrap());
        assert_eq!(
            [PostsMode::FirstPage, five, many, PostsMode::All].map(PostsMode::page_size),
            [25, 5, 100, 100]
        );
        assert_eq!(PostsMode::FirstPage.max_pages(), 1);
        assert_eq!(PostsMode::All.max_pages(), MAX_PAGES);
        assert_eq!(many.cap(), Some(500));
        assert_eq!(PostsMode::All.cap(), None);
    }
}
