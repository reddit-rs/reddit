//! The library's error type.

use crate::models::MediaFormat;
use std::io;
use std::path::{Path, PathBuf};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Underlying error of a dependency whose types are not part of this API.
type Source = Box<dyn std::error::Error + Send + Sync>;

/// Why a run or one of its inputs failed. Causes are available through
/// [`std::error::Error::source`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("invalid target '{input}': {reason}")]
    InvalidTarget { input: String, reason: &'static str },

    #[error("invalid cookie '{name}': {reason}")]
    InvalidCookie { name: String, reason: &'static str },

    #[error("cookies file not found: {0}")]
    CookiesNotFound(String),

    #[error("no unexpired reddit.com cookies in {}; export them again from a signed-in browser", .0.display())]
    NoUsableCookies(PathBuf),

    #[error("invalid User-Agent")]
    InvalidUserAgent(#[source] Source),

    #[error("cannot build HTTP client")]
    HttpClient(#[source] Source),

    #[error("request for {url} failed")]
    Request {
        url: String,
        #[source]
        source: Box<Error>,
    },

    #[error("network error")]
    Network(#[source] Source),

    #[error("HTTP status {0}")]
    Status(u16),

    /// Reddit answered 403.
    #[error(
        "access to {target} denied (HTTP 403): the listing may be private, quarantined or NSFW, \
         or Reddit rejected the session"
    )]
    AccessDenied { target: String },

    /// Reddit serves HTML block pages with status 200.
    #[error("response is not JSON (blocked?)")]
    NotJson(#[source] serde_json::Error),

    #[error("unexpected response for {target}: {message}")]
    UnexpectedListing { target: String, message: String },

    #[error("empty response")]
    EmptyResponse,

    #[error("server sent {actual}, expected {expected}")]
    FormatMismatch {
        expected: MediaFormat,
        actual: MediaFormat,
    },

    #[error("downloaded data is not a convertible image")]
    UnsupportedImage,

    #[error("cannot transform image")]
    Image(#[source] Source),

    #[error("cannot {action} {}", .path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },

    #[error("cannot parse {}", .path.display())]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
}

impl Error {
    /// Attach the failed operation and path to an I/O error.
    pub(crate) fn io(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |source| Self::Io {
            action,
            path: path.to_owned(),
            source,
        }
    }

    pub(crate) fn for_url(self, url: impl Into<String>) -> Self {
        Self::Request {
            url: url.into(),
            source: Box::new(self),
        }
    }

    /// The message followed by its causes, for single-line logs.
    pub(crate) fn chain(&self) -> String {
        let causes = std::iter::successors(std::error::Error::source(self), |e| e.source());
        causes.fold(self.to_string(), |text, cause| format!("{text}: {cause}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chains_include_every_cause() {
        let error = Error::Status(500).for_url("https://i.redd.it/a.jpg");
        assert_eq!(
            error.chain(),
            "request for https://i.redd.it/a.jpg failed: HTTP status 500"
        );
    }
}
