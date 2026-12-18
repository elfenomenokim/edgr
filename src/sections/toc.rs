//! Contents row labels, resolved anchor positions, and physical-order slices.
//! The linked-table strategy and anchor repairs follow EdgarTools 6.6.0's
//! TOCAnalyzer and SECSectionExtractor (MIT; NOTICE). This reader does not
//! consume the separate full-document heading scan or its chosen cuts.
use super::*;

#[derive(Clone, Debug)]
pub(super) struct Anchor {
    pub key: String,
    pub start: usize,
    pub own: bool,
    pub source: usize,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Span {
    pub start: usize,
    pub end: usize,
    pub own: bool,
}

fn canon(t: &str) -> String {
    t.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
fn num(t: &str, bare: bool) -> Option<String> {
    let captures = if bare {
        re!(r"(?i)^\s*(?:item\s*)?([1-9]\d?\.?[a-d]?)\s*\.?\s*$").captures(t)
    } else {
        re!(r"(?i)^\s*(?:part\s+[ivx]+[\s.,:–—-]*)?items?\s*([1-9]\d?\.?[a-d]?)\b").captures(t)
    }?;
    Some(captures[1].replace('.', "").to_ascii_lowercase())
}
fn schema(form: &str) -> &'static [&'static str] {
    if form == "10-Q" {
        &["1", "1a", "2", "3", "4", "5", "6"]
    } else {
        &[
            "1", "1a", "1b", "1c", "2", "3", "4", "5", "6", "7", "7a", "8", "8a", "8b", "9", "9a",
            "9b", "9c", "10", "11", "12", "13", "14", "15", "16",
        ]
    }
}
fn expected(form: &str, label: &str) -> Option<String> {
    let label = label.trim();
    if label.eq_ignore_ascii_case("signatures") {
        return Some("end".into());
    }
    let mut it = schema(form).iter().filter_map(|n| title(form, n, label));
    let one = it.next()?;
    it.next().is_none().then_some(one)
}
fn context<'d>(
    form: &str,
    link: &'d str,
    cells: &[&'d str],
    prev: &'d str,
) -> Option<(String, &'d str)> {
    if re!(r"(?i)^(?:table of contents|back to (?:contents|top))\b").is_match(link) {
        return None;
    }
    if let Some(key) = head(form, link) {
        return Some((key, link));
    }
    // Workiva and DFIN may put numbers and titles on opposite sides of a
    // page-number link. Use only a number/title pairing from the same row.
    for cell in cells {
        if let Some(key) = head(form, cell) {
            return Some((key, cell));
        }
    }
    let explicit = num(link, false)
        .or_else(|| cells.iter().find_map(|c| num(c, false)))
        .or_else(|| num(prev, false));
    let mut pairs = Vec::new();
    for caption in std::iter::once(link).chain(cells.iter().copied()) {
        if caption.len() < 5 || caption.len() > 250 {
            continue;
        }
        if let Some(n) = &explicit {
            if let Some(key) = title(form, n, caption) {
                pairs.push((key, caption));
            }
        } else if let Some(key) = expected(form, caption) {
            // A bare row number is evidence only when its caption validates
            // the identical item. Do not interpret a lone page number as one.
            if cells.is_empty()
                || cells
                    .iter()
                    .filter_map(|c| num(c, true))
                    .any(|n| title(form, &n, caption).as_ref() == Some(&key))
            {
                pairs.push((key, caption));
            }
        }
    }
    let first = pairs.first()?;
    pairs.iter().all(|p| p.0 == first.0).then(|| first.clone())
}

fn matches_caption(
    doc: &Document,
    form: &str,
    key: &str,
    at: usize,
    caption: &str,
) -> Option<bool> {
    let text = &doc.text;
    let sample = &text[at..text.floor_char_boundary((at + 550).min(text.len()))];
    if head(form, sample).as_deref() == Some(key) {
        return Some(true);
    }
    // A contents destination can point exactly to an unnumbered title, or
    // to the same title with a nonstandard printed item number (e.g. Roman).
    let target = canon(caption);
    if target.len() < 6 {
        return None;
    }
    let mut joined = String::new();
    for line in sample.lines().take(3) {
        let part = canon(line);
        if part.is_empty() {
            break;
        }
        joined.push_str(&part);
        if joined == target {
            return Some(false);
        }
        if re!(r"(?i)^item\s+[ivx]+\s*[.:]").is_match(line)
            && joined
                .strip_prefix("item")
                .is_some_and(|s| s.trim_start_matches(['i', 'v', 'x']) == target)
        {
            return Some(true);
        }
        if !target.starts_with(&joined) {
            break;
        }
    }
    None
}

fn landed(doc: &Document, form: &str, key: &str, z: usize, caption: &str) -> Option<(usize, bool)> {
    let text = &doc.text;
    let begin = text[..z].rfind('\n').map_or(0, |i| i + 1);
    let mut at = if text[begin..z].trim().is_empty() {
        begin
    } else {
        z
    };
    // A TOC link may target the end of the real heading's anchor block.
    if begin < z
        && head(
            form,
            &text[begin..text.floor_char_boundary((begin + 500).min(text.len()))],
        )
        .as_deref()
            == Some(key)
    {
        return Some((begin, true));
    }
    let limit = text.floor_char_boundary((at + 3600).min(text.len()));
    for line in text[at..limit].split_inclusive('\n').take(44) {
        // Within the target page, exact captions outrank a same-page anchor
        // shared by several items. Prose elsewhere cannot rescue a link.
        if let Some(own) = matches_caption(doc, form, key, at, caption) {
            return Some((at, own));
        }
        at += line.len();
    }
    None
}

pub(super) fn anchors(doc: &Document, form: &str) -> Vec<Anchor> {
    let t = &doc.text;
    let mut rows: Vec<_> = doc
        .rows
        .iter()
        .filter_map(|r| Some((r.first()?.0, r.last()?.1, r)))
        .collect();
    rows.sort_unstable_by_key(|r| r.0);
    let mut out = Vec::new();
    let max_source = (t.len() / 3).clamp(6000, 130_000);
    let mut first_body = max_source;
    for (a, b, id) in &doc.links {
        if *a > max_source || *a >= first_body {
            break;
        }
        let Some(&z) = doc.ids.get(id) else {
            continue;
        };
        if z <= *b || *b <= *a || *b - *a > 260 {
            continue;
        }
        let label = t[*a..*b].trim();
        let at = rows.partition_point(|r| r.0 <= *a);
        let cells = at
            .checked_sub(1)
            .filter(|&i| *b <= rows[i].1)
            .map_or_else(Vec::new, |i| {
                rows[i]
                    .2
                    .iter()
                    .filter_map(|&(s, e)| t.get(s..e))
                    .map(str::trim)
                    .collect()
            });
        let prev = t[..*a]
            .trim_end()
            .lines()
            .next_back()
            .unwrap_or_default()
            .trim();
        let Some((key, caption)) = context(form, label, &cells, prev) else {
            continue;
        };
        if cells.is_empty()
            && num(prev, false).is_none()
            && head(form, label).is_none()
            && !label.eq_ignore_ascii_case("signatures")
        {
            continue;
        }
        let Some((start, own)) = landed(doc, form, &key, z, caption) else {
            continue;
        };
        if start < *b {
            continue;
        }
        if !out
            .iter()
            .any(|x: &Anchor| x.key == key && x.start == start)
        {
            out.push(Anchor {
                key,
                start,
                own,
                source: *a,
            });
        }
        first_body = first_body.min(start);
    }
    // A single navigation link isn't a contents spine. Retain evidence from
    // all linked pages before the body, not just the first table.
    if out
        .iter()
        .filter(|x| x.key != "end")
        .map(|x| x.key.as_str())
        .collect::<std::collections::HashSet<_>>()
        .len()
        < 3
    {
        return vec![];
    }
    out.sort_unstable_by_key(|x| (x.start, x.source));
    out
}

pub(super) fn spans(doc: &Document, form: &str) -> HashMap<String, Span> {
    let marks = anchors(doc, form);
    let mut out = HashMap::new();
    for (i, a) in marks.iter().enumerate() {
        if a.key == "end"
            || marks
                .iter()
                .any(|b| b.key == a.key && b.start != a.start && b.own == a.own)
            || !a.own
                && marks
                    .iter()
                    .any(|b| b.key == a.key && b.start != a.start && b.own)
        {
            continue;
        }
        let Some(b) = marks[i + 1..]
            .iter()
            .find(|b| b.start > a.start && b.key != a.key)
        else {
            continue;
        };
        let mut end = b.start;
        // A missing contents entry must not make its predecessor swallow
        // another item. Only an independently styled printed heading can
        // tighten the boundary, never a link body or a prose mention.
        let start_head = doc.headings.partition_point(|h| h.start <= a.start);
        for h in doc.headings[start_head..]
            .iter()
            .take_while(|h| h.start < b.start)
        {
            let probe = &doc.text[h.start
                ..doc
                    .text
                    .floor_char_boundary((h.start + 360).min(doc.text.len()))];
            let title = doc.text[h.start..h.end].trim();
            let pre = doc.text[..h.start].trim_end();
            let embedded = (pre.ends_with(['—', '–', '-', '“'])
                && (title.ends_with(['”', '"']) || pre.ends_with("\"—")))
                || unfinished(pre.lines().next_back().unwrap_or_default());
            if !embedded
                && let Some(key) = head(form, probe)
                && key != a.key
            {
                end = h.start;
                break;
            }
        }
        if end - a.start >= 12 {
            out.insert(
                a.key.clone(),
                Span {
                    start: a.start,
                    end,
                    own: a.own,
                },
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_across_contents_tables_follow_physical_order_and_skip_wrong_targets() {
        let fill = "Filed narrative. ".repeat(250);
        let html = format!(
            "<table><tr><td><a href='#mda'>Management’s Discussion and Analysis</a></td><td>Part II, Item 7</td></tr><tr><td>Item 1A.</td><td><a href='#risk'>Risk Factors</a></td></tr></table><table><tr><td>Item 1.</td><td>Business</td><td><a href='#business'>42</a></td></tr><tr><td><a href='#statement'>Financial Statements</a></td><td>Part II, Item 8</td></tr><tr><td>Item 2.</td><td><a href='#mda'>Properties</a></td></tr><tr><td><a href='#controls'>Item 9A. Controls and Procedures</a></td></tr></table><div id='mda'>Table of Contents</div><h2>Management’s Discussion and Analysis</h2><p>{fill}</p><h2 id='risk'>Risk Factors</h2><p>{fill}</p><div id='business'>42</div><h2>Item I. BUSINESS</h2><p>{fill}</p><h2 id='statement'>Financial Statements</h2><p>{fill}</p><h2 id='controls'>Item 9A. Controls and Procedures</h2>"
        );
        let doc = Document::parse_headed(&html);
        let s = spans(&doc, "10-K");
        assert!(!s.contains_key("item_2"));
        assert_eq!(s["item_7"].end, s["item_1a"].start);
        assert_eq!(s["item_1a"].end, s["item_1"].start);
        assert!(doc.text[s["item_1"].start..s["item_1"].end].starts_with("Item I. BUSINESS"));
    }
}
