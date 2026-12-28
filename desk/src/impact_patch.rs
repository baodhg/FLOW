use std::ops::Range;

use crate::impact::Failure;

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
