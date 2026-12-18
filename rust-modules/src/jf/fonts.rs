//! The server's fallback fonts (`/FallbackFont/Fonts`): the files an administrator offers clients
//! for subtitles. Worker-only, like every call here.
use super::Jf;
use crate::catalog::{urlenc_str, ArtFetch};
use serde::Deserialize;

/// A font is tens of kilobytes to a few megabytes; the list is a handful of names.
const LIST_BYTES: usize = 256 * 1024;
const TIMEOUT_S: i32 = 30;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    name: Option<String>,
}

impl Jf<'_> {
    /// The font file names, or `None` when the server did not answer the list.
    pub(crate) fn fallback_fonts(&self) -> Option<Vec<String>> {
        let ArtFetch::Bytes(body) = self.file("/FallbackFont/Fonts", LIST_BYTES, TIMEOUT_S) else { return None };
        let list: Vec<Entry> = serde_json::from_slice(&body).ok()?;
        Some(list.into_iter().filter_map(|e| e.name).filter(|n| !n.is_empty()).collect())
    }

    /// One font file, refused when it is over `max` bytes.
    pub(crate) fn fallback_font(&self, name: &str, max: usize) -> Option<Vec<u8>> {
        match self.file(&format!("/FallbackFont/Fonts/{}", urlenc_str(name)), max, TIMEOUT_S) {
            ArtFetch::Bytes(body) if !body.is_empty() => Some(body),
            _ => None,
        }
    }
}
