use std::hash::{DefaultHasher, Hash, Hasher};

use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result, require};
use crate::workspace::SourceFile;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Page {
    pub limit: usize,
    pub returned: usize,
    pub total: usize,
    pub total_exact: bool,
    pub has_more: bool,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listing {
    query: u64,
    files: u64,
}

impl Listing {
    pub fn new(query: &(impl Hash + ?Sized), files: &[SourceFile]) -> Self {
        Self {
            query: fingerprint(query),
            files: fingerprint(files),
        }
    }

    pub fn offset(self, cursor: Option<&str>) -> Result<usize> {
        let Some(cursor) = cursor else {
            return Ok(0);
        };
        let (offset, listing) = parse(cursor)
            .ok_or_else(|| Error::new(ErrorCode::CursorInvalid, "the cursor is malformed"))?;
        require(
            listing.query == self.query,
            ErrorCode::CursorInvalid,
            || "the cursor belongs to a different query".to_owned(),
        )?;
        require(listing.files == self.files, ErrorCode::CursorStale, || {
            "the repository changed since the previous page".to_owned()
        })?;
        Ok(offset)
    }

    pub fn page(self, offset: usize, limit: usize, total: usize) -> Page {
        let returned = total.saturating_sub(offset).min(limit);
        let next = offset + returned;
        let has_more = next < total;
        Page {
            limit,
            returned,
            total,
            total_exact: true,
            has_more,
            next_cursor: has_more
                .then(|| format!("{next:x}-{:016x}-{:016x}", self.query, self.files)),
        }
    }
}

fn parse(cursor: &str) -> Option<(usize, Listing)> {
    let mut parts = cursor.split('-');
    let offset = usize::from_str_radix(parts.next()?, 16).ok()?;
    let query = u64::from_str_radix(parts.next()?, 16).ok()?;
    let files = u64::from_str_radix(parts.next()?, 16).ok()?;
    parts
        .next()
        .is_none()
        .then_some((offset, Listing { query, files }))
}

fn fingerprint(value: &(impl Hash + ?Sized)) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
