//! Media formats, dimensions and downloadable assets.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

/// A media container the archive can store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum MediaFormat {
    /// JPEG (`jpeg` is accepted too)
    #[cfg_attr(feature = "cli", value(alias = "jpeg"))]
    Jpg,
    Png,
    Gif,
    Webp,
    Bmp,
    /// MP4 video (implies --videos)
    Mp4,
    /// WebM video (implies --videos)
    Webm,
}

impl MediaFormat {
    /// Canonical file extension.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Mp4 => "mp4",
            Self::Webm => "webm",
        }
    }

    /// Parse a file extension or Reddit resizer `format=` value
    /// (case-insensitive; `jpeg` and `pjpg` are JPEG).
    pub fn from_extension(ext: &str) -> Option<Self> {
        Some(match ext.trim().to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "pjpg" => Self::Jpg,
            "png" => Self::Png,
            "gif" => Self::Gif,
            "webp" => Self::Webp,
            "bmp" => Self::Bmp,
            "mp4" => Self::Mp4,
            "webm" => Self::Webm,
            _ => return None,
        })
    }

    /// Parse a MIME type; parameters such as `; charset=…` are ignored.
    pub fn from_mime(mime: &str) -> Option<Self> {
        let essence = mime.split(';').next().unwrap_or(mime).trim();
        let (top, sub) = essence.split_once('/')?;
        match top.to_ascii_lowercase().as_str() {
            "image" | "video" => Self::from_extension(sub),
            _ => None,
        }
    }

    /// Format of a URL's path extension (`?query` and `#fragment` ignored).
    pub fn from_url_path(url: &str) -> Option<Self> {
        let path = url.split(['?', '#']).next().unwrap_or(url);
        let file = path.rsplit('/').next().unwrap_or_default();
        Self::from_extension(file.rsplit_once('.')?.1)
    }

    /// Format requested through Reddit's image resizer (`format=pjpg`). This is
    /// what the server sends and may differ from the path extension.
    pub fn from_url_query(url: &str) -> Option<Self> {
        let query = url.split_once('?')?.1.split('#').next()?;
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| key.eq_ignore_ascii_case("format"))
            .and_then(|(_, value)| Self::from_extension(value))
    }

    /// Video containers are downloaded only with `--videos` or an explicit
    /// video format selection.
    pub fn is_video(self) -> bool {
        matches!(self, Self::Mp4 | Self::Webm)
    }

    /// Formats that are always still images. GIF and WebP may be animated, so
    /// they are never decoded, converted or resized.
    pub fn is_static_image(self) -> bool {
        matches!(self, Self::Jpg | Self::Png | Self::Bmp)
    }
}

impl fmt::Display for MediaFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.extension())
    }
}

/// Target format for `--convert`. GIF/WebP are excluded because they may be
/// animated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
pub enum ConvertFormat {
    /// JPEG (`jpeg` is accepted too; transparency is flattened onto white)
    #[cfg_attr(feature = "cli", value(alias = "jpeg"))]
    Jpg,
    Png,
}

impl From<ConvertFormat> for MediaFormat {
    fn from(format: ConvertFormat) -> Self {
        match format {
            ConvertFormat::Jpg => Self::Jpg,
            ConvertFormat::Png => Self::Png,
        }
    }
}

/// JPEG encoder quality, 1-100.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JpegQuality(u8);

impl JpegQuality {
    /// `None` outside 1-100.
    pub fn new(quality: u8) -> Option<Self> {
        (1..=100).contains(&quality).then_some(Self(quality))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for JpegQuality {
    fn default() -> Self {
        Self(85)
    }
}

impl FromStr for JpegQuality {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim()
            .parse()
            .ok()
            .and_then(Self::new)
            .ok_or_else(|| format!("invalid quality '{s}': expected 1-100"))
    }
}

impl fmt::Display for JpegQuality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A `width x height` box with both sides greater than zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: NonZeroU32,
    pub height: NonZeroU32,
}

impl Size {
    /// `None` when either side is zero.
    pub fn new(width: u32, height: u32) -> Option<Self> {
        Some(Self {
            width: NonZeroU32::new(width)?,
            height: NonZeroU32::new(height)?,
        })
    }
}

impl FromStr for Size {
    type Err = String;

    /// Parse `WxH` (`768x1024`, case-insensitive separator).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let invalid = || format!("invalid size '{s}': expected WxH with sides > 0, e.g. 768x1024");
        let (width, height) = s.trim().split_once(['x', 'X']).ok_or_else(invalid)?;
        let width = width.trim().parse().map_err(|_| invalid())?;
        let height = height.trim().parse().map_err(|_| invalid())?;
        Self::new(width, height).ok_or_else(invalid)
    }
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

/// A downloadable still image.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct MediaAsset {
    /// Preferred URL (the original `i.redd.it` file when derivable).
    pub url: String,
    /// Signed preview URL tried when [`MediaAsset::url`] fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Format reported by Reddit's media metadata, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<MediaFormat>,
}

impl MediaAsset {
    /// An asset of which only the URL is known.
    pub fn from_url(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            fallback: None,
            width: None,
            height: None,
            format: None,
        }
    }
}

/// A video file (`v.redd.it` or a gallery animation).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct VideoInfo {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Duration in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_formats_from_extensions_mimes_and_urls() {
        assert_eq!(MediaFormat::from_extension("JPEG"), Some(MediaFormat::Jpg));
        assert_eq!(MediaFormat::from_extension("pjpg"), Some(MediaFormat::Jpg));
        assert_eq!(MediaFormat::from_extension("gifv"), None);
        assert_eq!(
            MediaFormat::from_mime("image/jpeg; charset=utf-8"),
            Some(MediaFormat::Jpg)
        );
        assert_eq!(MediaFormat::from_mime("video/mp4"), Some(MediaFormat::Mp4));
        assert_eq!(MediaFormat::from_mime("application/octet-stream"), None);
        assert_eq!(MediaFormat::from_mime("text/png"), None);
        assert_eq!(
            MediaFormat::from_url_path("https://i.redd.it/a.GIF?s=1&format=pjpg"),
            Some(MediaFormat::Gif)
        );
        assert_eq!(
            MediaFormat::from_url_path("https://example.com/noext"),
            None
        );
        assert_eq!(
            MediaFormat::from_url_query("https://x.redd.it/a.png?width=1&format=pjpg&s=1"),
            Some(MediaFormat::Jpg)
        );
        assert_eq!(MediaFormat::from_url_query("https://i.redd.it/a.png"), None);
        assert_eq!(
            MediaFormat::from_url_query("https://i.redd.it/a.png?width=100"),
            None
        );
    }

    #[test]
    fn sizes_require_two_positive_dimensions() {
        assert_eq!("768x1024".parse(), Ok(Size::new(768, 1024).unwrap()));
        assert_eq!(" 768X1024 ".parse(), Ok(Size::new(768, 1024).unwrap()));
        for value in [
            "",
            "768",
            "0x1024",
            "768x0",
            "1x2x3",
            "-1x2",
            "4294967296x1",
        ] {
            assert!(value.parse::<Size>().is_err(), "{value}");
        }
        assert_eq!(Size::new(3, 4).unwrap().to_string(), "3x4");
    }

    #[test]
    fn jpeg_quality_is_limited_to_1_through_100() {
        assert_eq!("100".parse(), Ok(JpegQuality::new(100).unwrap()));
        assert_eq!(JpegQuality::default().to_string(), "85");
        for value in ["", "0", "101", "256", "high"] {
            assert!(value.parse::<JpegQuality>().is_err(), "{value}");
        }
    }
}
