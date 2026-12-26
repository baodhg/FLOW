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
