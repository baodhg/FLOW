use std::ops::Range;

use crate::edit_event::Failure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

fn coordinate(text: &str, sign: char) -> Option<(usize, usize)> {
    let value = text.strip_prefix(sign)?;
    let (first, length) = value.split_once(',').unwrap_or((value, "1"));
    let length: usize = length.parse().ok()?;
    let start = first
        .parse::<usize>()
        .ok()?
        .checked_sub(usize::from(length != 0))?;
    Some((start, start.checked_add(length)?))
}

fn header(line: &str) -> Option<Edit> {
    let (ranges, _) = line.strip_prefix("@@ ")?.split_once(" @@")?;
    let (old, new) = ranges.split_once(' ')?;
    let (a, b) = coordinate(old, '-')?;
    let (c, d) = coordinate(new, '+')?;
    Some(Edit {
        old: a..b,
        new: c..d,
    })
}

pub(crate) fn verify(old: &[&str], new: &[&str], patch: &str) -> Result<Vec<Edit>, Failure> {
    let mut edits: Vec<Edit> = Vec::new();
    let mut lines = patch.lines().peekable();
    let (mut a, mut b) = (0, 0);
    while let Some(line) = lines.next() {
        let h = header(line).ok_or(Failure::Patch)?;
        if h.old.end > old.len()
            || h.new.end > new.len()
            || a > h.old.start
            || b > h.new.start
            || old[a..h.old.start] != new[b..h.new.start]
        {
            return Err(Failure::Patch);
        }
        (a, b) = (h.old.start, h.new.start);
        while a < h.old.end || b < h.new.end {
            if let Some(context) = lines.peek().and_then(|l| l.strip_prefix(' ')) {
                if old.get(a) != Some(&context) || new.get(b) != Some(&context) {
                    return Err(Failure::Patch);
                }
                lines.next();
                a += 1;
                b += 1;
                continue;
            }
            let (from, to) = (a, b);
            while let Some(text) = lines.peek().and_then(|l| l.strip_prefix('-')) {
                if old.get(a) != Some(&text) {
                    return Err(Failure::Patch);
                }
                lines.next();
                a += 1;
            }
            while let Some(text) = lines.peek().and_then(|l| l.strip_prefix('+')) {
                if new.get(b) != Some(&text) {
                    return Err(Failure::Patch);
                }
                lines.next();
                b += 1;
            }
            if (from, to) == (a, b) {
                return Err(Failure::Patch);
            }
            if let Some(last) = edits.last_mut()
                && last.old.end == from
                && last.new.end == to
            {
                last.old.end = a;
                last.new.end = b;
                continue;
            }
            edits.push(Edit {
                old: from..a,
                new: to..b,
            });
        }
        if a != h.old.end || b != h.new.end {
            return Err(Failure::Patch);
        }
    }
    if edits.is_empty() || old[a..] != new[b..] {
        return Err(Failure::Patch);
    }
    for edit in &edits {
        let removed: std::collections::BTreeSet<_> =
            old[edit.old.clone()].iter().copied().collect();
        if new[edit.new.clone()]
            .iter()
            .any(|line| removed.contains(line))
        {
            return Err(Failure::Patch);
        }
    }
    Ok(edits)
}

pub(crate) enum Side {
    Before,
    After(String),
}

pub(crate) fn rewind(text: &str, patch: &str) -> Option<Side> {
    let lines: Vec<_> = text.lines().collect();
    let mut earlier = Vec::with_capacity(lines.len());
    let (mut is_before, mut is_after) = (true, true);
    let (mut start, mut before_end) = (0, 0);
    let mut rows = patch.lines();
    while let Some(row) = rows.next() {
        let hunk = header(row)?;
        let (mut old, mut new) = (Vec::new(), Vec::new());
        while old.len() < hunk.old.len() || new.len() < hunk.new.len() {
            let row = rows.next()?;
            match row.split_at_checked(1)? {
                (" ", line) => {
                    old.push(line);
                    new.push(line);
                }
                ("-", line) => old.push(line),
                ("+", line) => new.push(line),
                _ => return None,
            }
        }
        before_end = hunk.old.end;
        is_before &= lines.get(hunk.old.clone()) == Some(&old[..]);
        is_after &= lines.get(hunk.new.clone()) == Some(&new[..]);
        if is_after {
            earlier.extend_from_slice(lines.get(start..hunk.new.start)?);
            is_after = earlier.len() == hunk.old.start;
            earlier.extend_from_slice(&old);
            start = hunk.new.end;
        }
    }
    let reaches_end = patch
        .lines()
        .next_back()
        .is_some_and(|row| !row.starts_with(' '));
    if is_before && is_after && reaches_end && before_end == lines.len() {
        return Some(Side::Before);
    }
    if is_after && !patch.is_empty() {
        earlier.extend_from_slice(&lines[start..]);
        return Some(Side::After(
            earlier.iter().flat_map(|line| [*line, "\n"]).collect(),
        ));
    }
    is_before.then_some(Side::Before)
}

const MAX_CELLS: usize = 4_000_000;

pub(crate) fn between(old: &[&str], new: &[&str]) -> Vec<Edit> {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
    if a.is_empty() && b.is_empty() {
        return Vec::new();
    }
    let width = b.len() + 1;
    if (a.len() + 1).saturating_mul(width) > MAX_CELLS {
        return vec![Edit {
            old: head..head + a.len(),
            new: head..head + b.len(),
        }];
    }
    let mut common = vec![0u16; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i * width + j] = if a[i] == b[j] {
                common[(i + 1) * width + j + 1] + 1
            } else {
                common[(i + 1) * width + j].max(common[i * width + j + 1])
            };
        }
    }
    let mut edits = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let (from, to) = (i, j);
        while i < a.len() || j < b.len() {
            if i < a.len() && j < b.len() && a[i] == b[j] {
                break;
            }
            if j == b.len()
                || (i < a.len() && common[(i + 1) * width + j] >= common[i * width + j + 1])
            {
                i += 1;
            } else {
                j += 1;
            }
        }
        if (from, to) != (i, j) {
            edits.push(Edit {
                old: head + from..head + i,
                new: head + to..head + j,
            });
        }
        while i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
        }
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nhận_ra_tệp_đang_ở_bản_trước_hay_bản_sau_của_bản_vá() {
        for (before, after, patch) in [
            (
                "a\nb\nc\n",
                "a\nB\nc\n",
                "@@ -1,3 +1,3 @@\n a\n-b\n+B\n c\n",
            ),
            ("a\nb\n", "a\n", "@@ -1,2 +1 @@\n a\n-b\n"),
            ("a\n", "a\nb\n", "@@ -1 +1,2 @@\n a\n+b\n"),
            ("a\nb\n", "b\n", "@@ -1,2 +1 @@\n-a\n b\n"),
            ("a\n", "", "@@ -1 +0,0 @@\n-a\n"),
            ("", "a\n", "@@ -0,0 +1 @@\n+a\n"),
            (
                "a\nb\nc\nd\ne\nf\n",
                "A\nb\nc\nd\ne\nf\ng\n",
                "@@ -1,2 +1,2 @@\n-a\n+A\n b\n@@ -6 +6,2 @@\n f\n+g\n",
            ),
        ] {
            assert!(
                matches!(rewind(before, patch), Some(Side::Before)),
                "{patch}"
            );
            assert!(
                matches!(rewind(after, patch), Some(Side::After(text)) if text == before),
                "{patch}"
            );
        }
        assert!(rewind("x\n", "@@ -1 +1 @@\n-a\n+b\n").is_none());
        assert!(rewind("b\n", "@@ -1 +1 @@\n-a\n+b\n\\ No newline at end of file\n").is_none());
    }

    #[test]
    fn so_hai_bản_giữ_nguyên_các_dòng_chung_và_dựng_lại_đúng_bản_mới() {
        let texts = [
            "",
            "a",
            "a b c d",
            "b c",
            "a x c y d",
            "d c b a",
            "a a b a",
            "x a b c d y",
        ];
        for old in texts {
            for new in texts {
                let old: Vec<_> = old.split_whitespace().collect();
                let new: Vec<_> = new.split_whitespace().collect();
                let mut built = Vec::new();
                let mut start = 0;
                for edit in between(&old, &new) {
                    built.extend_from_slice(&old[start..edit.old.start]);
                    assert_eq!(built.len(), edit.new.start);
                    built.extend_from_slice(&new[edit.new.clone()]);
                    start = edit.old.end;
                }
                built.extend_from_slice(&old[start..]);
                assert_eq!(built, new);
            }
        }
        let kept = between(&["a", "b", "c", "d"], &["a", "x", "c", "y", "d"]);
        assert_eq!(kept.len(), 2);
        assert_eq!((kept[0].old.clone(), kept[1].old.clone()), (1..2, 3..3));
    }
}
