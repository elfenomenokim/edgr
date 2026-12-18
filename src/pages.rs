//! Page-offset voting follows EdgarTools 6.6.0, cross_reference_index.py (NOTICE).
use crate::*;
use html::Document;
use std::collections::HashMap;

// Only learn short, recurring lines adjacent to physical page breaks. Never
// remove an arbitrary balance just because it is a small integer on its own.
pub struct Furniture<'a> {
    lines: std::collections::HashSet<&'a str>,
    edge: std::collections::HashSet<&'a str>,
}
fn page_number(line: &str) -> bool {
    re!(r"(?i)^(?:(?:(?:app\.-)?(?:[a-z]|i{2,3})\s*[-–]\s*)?\d{1,3}\.?|-\s*\d{1,3}\s*-)$")
        .is_match(line)
}
fn furniture(line: &str) -> bool {
    if line.len() > 110 {
        return false;
    }
    if re!(r"(?i)^(?:\d{1,3}\s*\|\s*.{1,70}\b(?:inc\.?|corp\.?|corporation|company)|(?:[a-z]+ )?20\d\d form 10-[kq]|\d{1,3}\s+.{1,55}(?:inc\.|corporation|company))$").is_match(line){return true}
    re!(r"(?i)^(?:\d{1,3}\s+.{1,65}\s+20\d\d\s+(?:annual report|10-[kq])|.{1,65}\s+20\d\d\s+(?:annual report|10-[kq])\s+\d{1,3})$").is_match(line)||re!(r"(?i)^(?:table of contents|(?:\d{1,3}\s*\|\s*)?(?:20\d\d\s+)?form 10-[kq](?:\s*\|?\s*(?:part [iv]+|\d{1,3}))?|.{1,75}\s+[|•]\s+(?:20\d\d )?form 10-[kq](?:\s*\|\s*\d+)?)$").is_match(line)
}
// At a reference boundary a new page may contribute its running label before
// the next real heading. Remove only recognizable footer/header forms here.
pub fn trim_reference_tail(mut text: &str) -> &str {
    let notes = re!(
        r"(?i)^notes to (?:the )?(?:condensed )?consolidated financial statements[\s–—-]*\(continued\)$"
    );
    let folio = re!(
        r"(?i)^(?:the )?[\w&.'’-]+(?:\s+[\w&.'’-]+){0,6}\s+(?:corporation|company|inc\.?)\s+\d{1,3}$"
    );
    while let Some((before, line)) = text.trim_end().rsplit_once('\n') {
        let line = line.trim();
        if furniture(line)
            || notes.is_match(line)
            || folio.is_match(line)
            || line.eq_ignore_ascii_case("glossary")
        {
            text = before;
        } else if line.eq_ignore_ascii_case("(unaudited)")
            && let Some((body, above)) = before.trim_end().rsplit_once('\n')
            && notes.is_match(above.trim())
        {
            text = body;
        } else {
            break;
        }
    }
    text.trim_end()
}

impl<'a> Furniture<'a> {
    pub fn new(d: &'a Document) -> Self {
        let mut counts = HashMap::new();
        let mut edge = std::collections::HashSet::new();
        for &pos in &d.breaks {
            let Some(pre) = d.text.get(..pos) else {
                continue;
            };
            let Some(post) = d.text.get(pos..) else {
                continue;
            };
            let mut possible = std::collections::HashSet::new();
            for line in pre
                .lines()
                .rev()
                .take(2)
                .chain(post.lines().take(2))
                .map(str::trim)
            {
                if line.is_empty() || line.len() > 100 || line.contains('\t') {
                    continue;
                }
                if page_number(line) {
                    edge.insert(line);
                } else if line.contains(char::is_alphabetic) && !line.ends_with(':') {
                    possible.insert(line);
                }
            }
            for l in possible {
                *counts.entry(l).or_insert(0) += 1;
            }
        }
        let lines=counts.into_iter().filter_map(|(l,n)|(n>=3 && !l.to_ascii_lowercase().starts_with("we have ") && re!(r"(?i)(?:\binc\b\.?|\bcorp(?:oration)?\b|\bltd\b|\bcompany\b|form 10-|table of contents|continued|^items?\s+\d|financial statements$|^part [iv]+$|holdings|20\d\d annual report)").is_match(l)).then_some(l)).collect();
        Self { lines, edge }
    }
    pub fn clean(&self, t: &str) -> String {
        let mut out = String::with_capacity(t.len());
        let mut lines = t.lines().map(str::trim).peekable();
        let mut last = "";
        let mut dropped = false;
        let mut seen_body = false;
        while let Some(line) = lines.next() {
            let next = lines.peek().copied().unwrap_or("");
            let header = |s: &str| furniture(s) || (seen_body && self.lines.contains(s));
            if !out.is_empty()
                && (((seen_body || next.is_empty() || self.edge.contains(last))
                    && header(line)
                    && !line.to_ascii_lowercase().starts_with("item"))
                    || (self.edge.contains(line) && (dropped || next.is_empty() || header(next)))
                    || (page_number(line) && next.is_empty())
                    || (line.eq_ignore_ascii_case(last) && re!(r"(?i)^items?\s*\d").is_match(line)))
            {
                dropped = true;
                continue;
            }
            if !out.is_empty() {
                out.push('\n')
            }
            out.push_str(line);
            last = line;
            dropped = false;
            seen_body |= line.len() > 100 || out.len() > 400;
        }
        let clean = re!(
            r"(?im)(?:\n(?:\d{1,3}\n)?(?:unresolved staff comments|independent accountants|item 8 index|(?:\*\s*){4,}|\d{1,3}\.|-\s*\d{1,3}\s*-))\z"
        );
        out.truncate(clean.find(&out).map_or(out.len(), |m| m.start()));
        out
    }
}
fn offset(d: &Document) -> isize {
    let mut votes = HashMap::<isize, usize>::new();
    for (i, pair) in d.breaks.windows(2).enumerate() {
        let Some(page) = d.text.get(pair[0]..pair[1]) else {
            continue;
        };
        let tail = &page[page.ceil_char_boundary(page.len().saturating_sub(130))..];
        let Some(m)=re!(r"(?i)(?:^|\s)([0-9]{1,3})(?:[ \t]+(?:[A-Z][^0-9\n]{2,58}|20[0-9]{2} form 10-[kq]))?\s*$").captures(tail)else{continue};
        if let (Ok(i), Ok(n)) = (isize::try_from(i + 1), m[1].parse::<isize>()) {
            *votes.entry(i - n).or_default() += 1
        }
    }
    let total: usize = votes.values().sum();
    votes
        .into_iter()
        .max_by_key(|v| v.1)
        .filter(|v| v.1 >= 3 && v.1 * 2 > total)
        .map_or(0, |v| v.0)
}
fn ranges(cell: &str) -> Vec<(usize, usize)> {
    if !re!(r"(?i)^(?:pages?\s*)?\d[\d\s,\-–—]*(?:[\s,]*(?:\([a-z]\)|\*+))*$").is_match(cell) {
        return vec![];
    }
    re!(r"(\d+)(?:\s*[-–—]\s*(\d+))?")
        .captures_iter(cell)
        .filter_map(|cap| {
            let a: usize = cap[1].parse().ok()?;
            let b = cap
                .get(2)
                .and_then(|m| m.as_str().parse().ok())
                .unwrap_or(a);
            (a > 0 && b >= a && b < 10000).then_some((a, b))
        })
        .collect()
}
fn item(cell: &str) -> Option<String> {
    let c = re!(r"(?i)^(?:item\s+(\d{1,2}[a-c]?)\b|(\d{1,2}[a-c]?)\s*\.)").captures(cell)?;
    Some(c.get(1).or_else(|| c.get(2))?.as_str().to_ascii_lowercase())
}
pub fn index(d: &Document, q: bool) -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    let Some(mark) = re!(r"(?i)form\s+10-[kq]\s+cross[- ]?reference\s+index")
        .find_iter(&d.text)
        .last()
    else {
        return out;
    };
    let mut items = HashMap::<String, Vec<(usize, usize)>>::new();
    let mut key = String::new();
    let mut part = 1;
    for row in &d.rows {
        let Some(&(pos, _)) = row.first() else {
            continue;
        };
        if pos < mark.start() || pos > mark.end() + 18000 {
            continue;
        }
        let cells: Vec<_> = row
            .iter()
            .filter_map(|&(a, b)| d.text.get(a..b))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .collect();
        if cells.is_empty() {
            continue;
        }
        let at = usize::from(
            cells.len() > 1 && !ranges(cells[0]).is_empty() && item(cells[1]).is_some(),
        );
        if let Some(n) = item(cells[at]) {
            key = if q {
                format!("part{part}_item{n}")
            } else {
                format!("item_{n}")
            };
        } else if let Some(h) = cells
            .iter()
            .take(2)
            .find(|x| re!(r"(?i)^(part [iv]+\b|signatures?)").is_match(x))
        {
            if h.to_ascii_lowercase().starts_with("signature") {
                break;
            }
            part = if h.to_ascii_lowercase().starts_with("part ii") {
                2
            } else {
                1
            };
            key.clear();
            continue;
        }
        if key.is_empty() {
            continue;
        }
        for c in cells.iter().rev().take(if q { 1 } else { cells.len() }) {
            items.entry(key.clone()).or_default().extend(ranges(c))
        }
    }
    items.retain(|_, v| !v.is_empty());
    if items.len() < 5 {
        return out;
    }
    let firsts = items
        .get(if q { "part1_item1" } else { "item_8" })
        .is_some_and(|v| v.iter().all(|(a, b)| a == b));
    let starts: Vec<_> = items
        .iter()
        .flat_map(|(n, rs)| rs.iter().map(move |&(a, _)| (n == "part1_item3", a)))
        .collect();
    let off = offset(d);
    for (name, mut rs) in items {
        rs.sort_unstable();
        let mut merged: Vec<(usize, usize)> = vec![];
        for (a, mut b) in rs {
            if firsts && a == b {
                b = starts
                    .iter()
                    .filter(|&&(risk, n)| n > a && (!risk || name != "part1_item2"))
                    .map(|v| v.1 - 1)
                    .min()
                    .unwrap_or(a)
            }
            if let Some(last) = merged.last_mut()
                && last.1 + 1 >= a
            {
                last.1 = last.1.max(b)
            } else {
                merged.push((a, b))
            }
        }
        let mut parts = vec![];
        let mut nums = vec![];
        for (a, b) in &merged {
            let Some(start) = d.breaks.get((a - 1).saturating_add_signed(off)) else {
                break;
            };
            let last = b.saturating_add_signed(off);
            if last > d.breaks.len() {
                break;
            }
            let end = d.breaks.get(last).copied().unwrap_or(d.text.len());
            let Some(page) = d.text.get(*start..end) else {
                break;
            };
            parts.push(page.trim());
            nums.push(if a == b {
                a.to_string()
            } else {
                format!("{a}-{b}")
            })
        }
        if parts.len() != merged.len() {
            continue;
        }
        let content = parts.join("\n\n");
        let start = match name.as_str() {
            "item_1a" => re!(r"(?im)^risk factors\b").find(&content),
            "item_8" => {
                re!(r"(?im)^financial statements\s+and supplementary data[ \t]*$").find(&content)
            }
            "item_7" => re!(r"(?im)^management.s discussion and analysis\b").find(&content),
            _ => None,
        }
        .filter(|m| m.start() < 8000)
        .map_or(0, |m| m.start());
        out.insert(name, (content[start..].to_owned(), nums.join(", ")));
    }
    out
}
