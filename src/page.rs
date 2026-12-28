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

    pub(crate) fn ordered_offset(self, cursor: Option<&str>) -> Result<(usize, Option<u64>)> {
        let Some(cursor) = cursor else {
            return Ok((0, None));
        };
        let (order, rest) = cursor
            .split_once(':')
            .and_then(|(order, rest)| {
                u64::from_str_radix(order, 16)
                    .ok()
                    .map(|value| (value, rest))
            })
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::CursorInvalid,
                    "missing or invalid search order; restart from the first page",
                )
            })?;
        Ok((self.offset(Some(rest))?, Some(order)))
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

impl Page {
    pub(crate) fn bind_order(
        mut self,
        expected: Option<u64>,
        entries: impl Iterator<Item = impl Hash>,
    ) -> Result<Self> {
        if expected.is_none() && !self.has_more {
            return Ok(self);
        }
        let mut hasher = DefaultHasher::new();
        for entry in entries {
            entry.hash(&mut hasher);
        }
        let order = hasher.finish();
        require(
            expected.is_none_or(|previous| previous == order),
            ErrorCode::CursorInvalid,
            || "the search order changed; restart from the first page".to_owned(),
        )?;
        self.next_cursor = self
            .next_cursor
            .map(|cursor| format!("{order:016x}:{cursor}"));
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trang_cuối_vẫn_kiểm_thứ_tự_và_khoảng_dòng_của_cả_danh_sách() {
        let listing = Listing::new("loan", &[]);
        let entries = [("a", 0, 12), ("b", 5, 20), ("c", 0, 4)];
        let page = listing
            .page(0, 2, 3)
            .bind_order(None, entries.into_iter())
            .unwrap();
        let (offset, order) = listing.ordered_offset(page.next_cursor.as_deref()).unwrap();
        let last = listing.page(offset, 1, 3);
        assert_eq!(offset, 2);
        assert!(!last.has_more);
        last.clone().bind_order(order, entries.into_iter()).unwrap();
        for changed in [
            [entries[1], entries[0], entries[2]],
            [("a", 1, 12), entries[1], entries[2]],
            [entries[0], entries[1], ("c", 0, 5)],
        ] {
            assert_eq!(
                last.clone()
                    .bind_order(order, changed.into_iter())
                    .unwrap_err()
                    .code,
                ErrorCode::CursorInvalid
            );
        }
    }
}
