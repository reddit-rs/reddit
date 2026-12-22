//! Media selection, downloading and transformation.

mod download;
pub(crate) mod manifest;
mod transform;

pub(crate) use download::Downloader;
pub use download::MediaReport;
pub(crate) use manifest::Manifest;
pub use manifest::{AssetKind, ManifestItem, Selection};
pub use transform::TransformOptions;
