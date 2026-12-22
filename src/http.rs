//! Shared HTTP client, request execution and retry policy.

use crate::error::{Error, Result};
use log::warn;
use std::time::Duration;
use wreq::header::{HeaderMap, HeaderValue, RETRY_AFTER};
use wreq::{RequestBuilder, StatusCode};
use wreq_util::Profile;

/// Origin of the website and its JSON API.
pub(crate) const REDDIT_ORIGIN: &str = "https://www.reddit.com";
/// Origin of original (unresized) images.
pub(crate) const MEDIA_ORIGIN: &str = "https://i.redd.it";

const REDDIT_DOMAIN: &str = "reddit.com";
const RATE_LIMIT_REMAINING: &str = "x-ratelimit-remaining";
const RATE_LIMIT_RESET: &str = "x-ratelimit-reset";

/// Browser profile for TLS/HTTP2 fingerprints, client hints and the default
/// User-Agent. Reddit rejects clients that do not look like a browser.
const PROFILE: Profile = Profile::Chrome149;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// Attempts per URL before giving up.
const ATTEMPTS: u32 = 4;

/// Longest server-requested wait that is honored.
const MAX_WAIT: Duration = Duration::from_secs(300);

/// Build the client shared by API and media requests. `user_agent` replaces
/// the profile's own (Chrome 149 on macOS); it should match the browser the
/// cookies came from.
pub(crate) fn client(user_agent: Option<&str>) -> Result<wreq::Client> {
    let mut builder = wreq::Client::builder()
        .emulation(PROFILE)
        .connect_timeout(CONNECT_TIMEOUT);
    if let Some(user_agent) = user_agent {
        let value =
            HeaderValue::from_str(user_agent).map_err(|e| Error::InvalidUserAgent(Box::new(e)))?;
        builder = builder.user_agent(value);
    }
    builder.build().map_err(|e| Error::HttpClient(Box::new(e)))
}

/// A successful response, fully read.
pub(crate) struct Payload {
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

/// Outcome of a failed attempt.
pub(crate) enum Failure {
    /// Repeating the request cannot help.
    Permanent(Error),
    /// Worth retrying, after `wait` if the server asked for one.
    Transient {
        error: Error,
        wait: Option<Duration>,
    },
}

impl Failure {
    pub fn transient(error: Error) -> Self {
        Self::Transient { error, wait: None }
    }
}

/// Send `request` and parse its payload, retrying transient failures of
/// either step. `url` only labels log messages.
pub(crate) async fn fetch<T>(
    url: &str,
    request: impl Fn() -> RequestBuilder,
    parse: impl Fn(Payload) -> Result<T, Failure>,
) -> Result<T> {
    let mut attempt = 0;
    loop {
        let failure = match send(request(), attempt).await.and_then(&parse) {
            Ok(value) => return Ok(value),
            Err(failure) => failure,
        };
        attempt += 1;
        let wait = match failure {
            Failure::Permanent(error) => return Err(error),
            Failure::Transient { error, .. } if attempt == ATTEMPTS => return Err(error),
            Failure::Transient { error, wait } => {
                let wait = wait.unwrap_or_else(|| backoff(attempt - 1));
                warn!("{url}: {}; retrying in {}s", error.chain(), wait.as_secs());
                wait
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// One attempt: classify the status and read the body.
async fn send(request: RequestBuilder, attempt: u32) -> Result<Payload, Failure> {
    let network = |e| Failure::transient(Error::Network(Box::new(e)));
    let response = request.send().await.map_err(network)?;
    let status = response.status();
    if !status.is_success() {
        let error = Error::Status(status.as_u16());
        return Err(if status == StatusCode::TOO_MANY_REQUESTS {
            Failure::Transient {
                error,
                wait: Some(rate_limit_wait(response.headers(), attempt)),
            }
        } else if status.is_server_error() || status == StatusCode::REQUEST_TIMEOUT {
            Failure::transient(error)
        } else {
            Failure::Permanent(error)
        });
    }
    let headers = response.headers().clone();
    let body = response.bytes().await.map_err(network)?.to_vec();
    Ok(Payload { headers, body })
}

/// Exponential backoff for transient failures: 1s, 2s, 4s, …
fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(1 << attempt.min(6))
}

/// Wait requested by a rate-limited response (`Retry-After` or Reddit's
/// `x-ratelimit-reset`, in seconds), else a growing default.
fn rate_limit_wait(headers: &HeaderMap, attempt: u32) -> Duration {
    seconds_header(headers, RETRY_AFTER.as_str())
        .or_else(|| seconds_header(headers, RATE_LIMIT_RESET))
        .unwrap_or(Duration::from_secs(15 * u64::from(attempt + 1)))
        .min(MAX_WAIT)
}

/// When Reddit reports an exhausted request budget, the time until it resets.
pub(crate) fn budget_exhausted(headers: &HeaderMap) -> Option<Duration> {
    (number_header(headers, RATE_LIMIT_REMAINING)? < 1.0)
        .then(|| seconds_header(headers, RATE_LIMIT_RESET))
        .flatten()
        .map(|wait| wait.min(MAX_WAIT))
}

fn number_header(headers: &HeaderMap, name: &str) -> Option<f64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

/// A non-negative number of seconds, rounded up. Out-of-range values are
/// ignored rather than trusted.
fn seconds_header(headers: &HeaderMap, name: &str) -> Option<Duration> {
    Duration::try_from_secs_f64(number_header(headers, name)?.ceil()).ok()
}

/// `reddit.com` or one of its subdomains.
pub(crate) fn is_reddit_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host.strip_suffix(REDDIT_DOMAIN)
        .is_some_and(|sub| sub.is_empty() || sub.ends_with('.'))
}

/// Session cookies are only sent to Reddit itself over HTTPS, never to
/// external link targets or media CDNs.
pub(crate) fn is_secure_reddit_url(url: &str) -> bool {
    url.parse::<wreq::Uri>().is_ok_and(|uri| {
        uri.scheme_str() == Some("https") && uri.host().is_some_and(is_reddit_host)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_headers_decide_the_wait() {
        let mut headers = HeaderMap::new();
        assert_eq!(rate_limit_wait(&headers, 1), Duration::from_secs(30));
        headers.insert("x-ratelimit-reset", HeaderValue::from_static("42.3"));
        assert_eq!(rate_limit_wait(&headers, 0), Duration::from_secs(43));
        headers.insert(RETRY_AFTER, HeaderValue::from_static("7"));
        assert_eq!(rate_limit_wait(&headers, 0), Duration::from_secs(7));
        headers.insert(RETRY_AFTER, HeaderValue::from_static("99999"));
        assert_eq!(rate_limit_wait(&headers, 0), MAX_WAIT);
    }

    #[test]
    fn exhausted_budgets_wait_for_the_reset() {
        let mut headers = HeaderMap::new();
        assert_eq!(budget_exhausted(&headers), None);
        headers.insert(RATE_LIMIT_RESET, HeaderValue::from_static("12"));
        headers.insert(RATE_LIMIT_REMAINING, HeaderValue::from_static("1.0"));
        assert_eq!(budget_exhausted(&headers), None);
        headers.insert(RATE_LIMIT_REMAINING, HeaderValue::from_static("0.0"));
        assert_eq!(budget_exhausted(&headers), Some(Duration::from_secs(12)));
        for invalid in ["-5", "NaN", "inf", "1e300"] {
            headers.insert(RATE_LIMIT_RESET, HeaderValue::from_static(invalid));
            assert_eq!(budget_exhausted(&headers), None, "{invalid}");
        }
    }

    #[test]
    fn backoff_grows_and_is_bounded() {
        assert_eq!(backoff(0), Duration::from_secs(1));
        assert_eq!(backoff(3), Duration::from_secs(8));
        assert_eq!(backoff(60), Duration::from_secs(64));
    }

    #[test]
    fn cookies_are_scoped_to_secure_reddit_hosts() {
        for url in [
            "https://reddit.com/file",
            "https://www.reddit.com/file",
            "https://OLD.reddit.com/",
        ] {
            assert!(is_secure_reddit_url(url), "{url}");
        }
        for url in [
            "http://www.reddit.com/file",
            "https://i.redd.it/file",
            "https://reddit.com.example.org/file",
            "https://example.org/file",
            "https://reddit.com@example.org/file",
            "invalid",
        ] {
            assert!(!is_secure_reddit_url(url), "{url}");
        }
    }

    #[test]
    fn default_and_custom_user_agents_build() {
        assert!(client(None).is_ok());
        assert!(client(Some("Mozilla/5.0 test")).is_ok());
        assert!(client(Some("bad\nagent")).is_err());
    }
}
