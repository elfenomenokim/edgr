//! Delimit only a uniquely named, visibly marked heading in the cited area.
use super::*;
use html::{Heading, HeadingRank};

type Lookup<T> = std::result::Result<T, &'static str>;

fn label(s: &str) -> String {
    s.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ':'))
        .replace(['’', '‘'], "'")
        .replace(['–', '—'], "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn quoted(s: &str) -> impl Iterator<Item = &str> {
    re!(r#"[“\"]([^”\"\n]{2,220})[”\"]"#)
        .captures_iter(s)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
}
fn note_refs(s: &str) -> impl Iterator<Item = regex::Match<'_>> {
    re!(r"(?i)\bnotes?\s+\d{1,3}\b").find_iter(s)
}
fn note_list(s: &str) -> bool {
    re!(r"(?i)\bnotes\s+\d|\bnote\s+\d+\s*(?:,\s*\d|and\s+\d|through\s+\d)").is_match(s)
}
fn note_number(s: &str) -> Option<u16> {
    re!(r"\d+").find(s)?.as_str().parse().ok()
}
fn note_heading(s: &str) -> Option<u16> {
    let top = re!(r"(?i)^note\s+(\d{1,3})(?:\s*[.:–—-]\s*|\s+)(\p{L}.*)$").captures(s.trim())?;
    if top[2].to_ascii_lowercase().contains("continued") {
        return None;
    }
    top[1].parse().ok()
}
fn heading_text(doc: &Document, h: Heading) -> &str {
    doc.text[h.start..h.end].trim()
}
fn headings_in(doc: &Document, (a, b): (usize, usize)) -> impl Iterator<Item = Heading> {
    doc.headings
        .iter()
        .copied()
        .filter(move |h| h.start >= a && h.end <= b)
}
fn unique(mut it: impl Iterator<Item = Heading>) -> Lookup<Heading> {
    let h = it
        .next()
        .ok_or("cited heading not found in the referenced item")?;
    if it.next().is_some() {
        return Err("cited heading occurs more than once in the referenced item");
    }
    Ok(h)
}

// HTML heading levels are explicit. For styled SEC blocks, only identical
// formatting or larger visible type proves a peer/parent boundary. Inline
// italics alone and smaller text do not supersede the target heading.
fn boundary(start: HeadingRank, next: HeadingRank) -> Option<bool> {
    match (start, next) {
        (HeadingRank::Html(a), HeadingRank::Html(b)) => Some(b <= a),
        (HeadingRank::Style(a), HeadingRank::Style(b)) if a == b => Some(true),
        (HeadingRank::Style(a), HeadingRank::Style(b)) => {
            if let (Some((x, ax)), Some((y, by))) = (a.size, b.size)
                && ax == by
                && x != y
            {
                return Some(y > x);
            }
            if !a.italic && b.italic && !b.bold && !b.underline {
                return Some(false);
            }
            None
        }
        _ => None,
    }
}
#[derive(Debug, PartialEq)]
pub(super) struct Span<'d> {
    pub text: &'d str,
    pub title: &'d str,
    pub next: Option<&'d str>,
    pub outside: Option<&'d str>,
}
fn caption_child(title: &str, parent: &str) -> bool {
    label(title)
        .strip_prefix(parent)
        .is_some_and(|suffix| !suffix.trim().is_empty() && suffix.starts_with([' ', '-', ':', '(']))
}
fn contents_entry(doc: &Document, h: Heading) -> bool {
    // Linked contents labels are already excluded by the HTML heading scan.
    // An unlinked print contents row can have its page number on the next line.
    let numeric = re!(r"^(?:[a-zA-Z]-\s*)?\d{1,3}$");
    doc.text[h.end..]
        .lines()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .is_some_and(|s| numeric.is_match(s))
        && doc.text[..h.start]
            .lines()
            .rev()
            .take(20)
            .filter(|s| numeric.is_match(s.trim()))
            .take(2)
            .count()
            == 2
        && doc.text[h.end..]
            .lines()
            .take(12)
            .filter(|s| numeric.is_match(s.trim()))
            .take(2)
            .count()
            == 2
}
fn outside_market_heading(
    doc: &Document,
    scope: (usize, usize),
    start: usize,
    end: usize,
) -> Option<&str> {
    let term = re!(
        r"(?i)\b(?:market[\s-]+risk|interest[\s-]+rate[\s-]+(?:risk|sensitivit(?:y|ies))|value[\s-]+at[\s-]+risk|var)\b"
    );
    headings_in(doc, scope)
        .filter(|h| h.start < start || h.start >= end)
        .find(|&h| {
            let title = label(heading_text(doc, h));
            term.is_match(&title)
                && !re!(r"(?i)\b(?:20\d\d form 10-[kq]|table of contents)\b|\(continued\)$")
                    .is_match(&title)
                && !contents_entry(doc, h)
        })
        .map(|h| heading_text(doc, h))
}
fn exhibit_financial_start(doc: &Document, after: usize, limit: usize) -> usize {
    headings_in(doc, (after, limit)).find(|&h| re!(r"(?i)^(?:reports? of (?:the )?independent registered|(?:index to (?:the )?)?(?:consolidated )?financial statements\b|consolidated (?:balance sheets|statements of (?:income|operations|cash flows))\b|notes to (?:the )?consolidated financial statements\b)").is_match(heading_text(doc, h))).map_or(limit, |h| h.start)
}

// An exhibit may print an MD&A outline before the body. Three consecutive
// outline entries with ordered, unique body headings of the same rank prove
// peers even when a subsection reuses the parent's visual styling.
fn outline_stop(doc: &Document, scope: (usize, usize), start: Heading) -> Option<Heading> {
    let bound = start.start.min(
        doc.text
            .floor_char_boundary(scope.0.saturating_add(24_000).min(doc.text.len())),
    );
    let wanted = label(heading_text(doc, start));
    let mut at = scope.0;
    let mut outlines = Vec::new();
    let mut entries = Vec::new();
    for line in doc.text[scope.0..bound]
        .split_inclusive('\n')
        .chain(std::iter::once(""))
    {
        if let Some(name) = line.trim().strip_prefix(['•', '▪', '●']).map(str::trim)
            && (3..=145).contains(&name.len())
        {
            entries.push(label(name));
        } else if !entries.is_empty() {
            let mut hits = entries
                .iter()
                .enumerate()
                .filter_map(|(i, n)| (n == &wanted).then_some(i));
            if let Some(i) = hits.next()
                && hits.next().is_none()
                && i > 0
                && i + 1 < entries.len()
            {
                let find = |name: &str| {
                    unique(headings_in(doc, (at, scope.1)).filter(|&h| {
                        label(heading_text(doc, h)) == name && !contents_entry(doc, h)
                    }))
                    .ok()
                };
                if let (Some(before), Some(after)) = (find(&entries[i - 1]), find(&entries[i + 1]))
                    && before.start < start.start
                    && after.start > start.end
                    && before.rank == start.rank
                    && after.rank == start.rank
                {
                    outlines.push(after);
                }
            }
            entries.clear();
        }
        at += line.len();
    }
    if let [heading] = outlines.as_slice() {
        Some(*heading)
    } else {
        None
    }
}

// For a subsection named by a referral, the filing's outline can separate
// its peer headings from identically formatted children in the body.
fn linked_peer(doc: &Document, scope: (usize, usize), start: Heading) -> Option<Heading> {
    let heading = heading_text(doc, start);
    let wanted = label(heading);
    let capitals =
        |s: &str| s.chars().any(char::is_uppercase) && !s.chars().any(char::is_lowercase);
    let named_link = doc.links.iter().find(|&&(a, b, ref id)| {
        a < scope.0
            && label(&doc.text[a..b]) == wanted
            && doc
                .ids
                .get(id)
                .is_some_and(|&target| target <= start.start && start.start - target < 450)
    })?;
    let mut next = None;
    for (a, b, id) in doc
        .links
        .iter()
        .skip_while(|(a, _, _)| *a <= named_link.0)
        .take_while(|(a, _, _)| *a < scope.0 && *a - named_link.0 < 2600)
    {
        let Some(&at) = doc.ids.get(id) else {
            continue;
        };
        if at < start.end || at >= scope.1 || *b - *a > 150 {
            continue;
        }
        let link = &doc.text[*a..*b];
        let target = label(link);
        if target.len() < 5 || capitals(heading) && !capitals(link) {
            continue;
        }
        let ix = doc.headings.partition_point(|h| h.start < at);
        if let Some(h) = doc.headings[ix..]
            .iter()
            .copied()
            .take_while(|h| h.start - at < 450 && h.end <= scope.1)
            .find(|&h| {
                boundary(start.rank, h.rank) == Some(true) && label(heading_text(doc, h)) == target
            })
        {
            next = Some(h);
            break;
        }
    }
    next
}

fn subsection<'d>(
    doc: &'d Document,
    scope: (usize, usize),
    caption: &str,
    end_is_heading: bool,
    market_risk: bool,
) -> Lookup<Span<'d>> {
    let wanted = label(caption);
    let start = unique(
        headings_in(doc, scope)
            .filter(|&h| label(heading_text(doc, h)) == wanted && !contents_entry(doc, h)),
    )?;
    let outline = if market_risk && end_is_heading {
        linked_peer(doc, scope, start)
    } else if market_risk {
        outline_stop(
            doc,
            (scope.0, exhibit_financial_start(doc, start.end, scope.1)),
            start,
        )
    } else {
        None
    };
    let mut end = outline
        .map(|h| h.start)
        .or_else(|| end_is_heading.then_some(scope.1));
    let mut next = end.and_then(|a| doc.text[a..].lines().next().map(str::trim));
    for h in headings_in(doc, (start.end, scope.1)).take_while(|_| outline.is_none()) {
        let title = heading_text(doc, h);
        if (market_risk && caption_child(title, &wanted)) || contents_entry(doc, h) {
            continue;
        }
        if re!(r"(?i)^(?:table of contents|(?:table|figure)\s+\d[^\n]*|[a-z]?-?\d{1,3}|.{0,100}\(continued\))$").is_match(title) {
            continue;
        }
        if matches!(start.rank, HeadingRank::Style(_))
            && start.rank == h.rank
            && start.in_table != h.in_table
        {
            return Err("layout does not establish whether the next styled heading is a peer");
        }
        match boundary(start.rank, h.rank) {
            Some(true) => {
                // A running label can repeat the next heading just above it.
                let preceding = doc.text[start.end..h.start].trim_end();
                end = Some(
                    preceding
                        .rsplit_once('\n')
                        .filter(|(_, tail)| label(tail) == label(title))
                        .map_or(h.start, |(prefix, _)| start.end + prefix.len()),
                );
                next = Some(title);
                break;
            }
            Some(false) => (),
            None => return Err("heading levels do not establish the end of the cited caption"),
        }
    }
    let end = end.ok_or("no reliable following heading for the cited caption")?;
    // A running page header may look bigger than the actual section title.
    // An explicit continuation after the proposed stop disproves that stop.
    if doc.text[end..scope.1].lines().any(|line| {
        let continued = label(line);
        continued.strip_suffix(" (continued)") == Some(wanted.as_str())
            || continued.strip_suffix(" - continued") == Some(wanted.as_str())
    }) {
        return Err("cited caption continues beyond the proposed ending heading");
    }
    let (text, title) = block(doc, start, end)?;
    // An exhibit may include financial statements with repeated captions.
    // Do not count a note heading as market risk left out of the MD&A.
    let audit_end = if !end_is_heading {
        exhibit_financial_start(doc, end, scope.1)
    } else {
        scope.1
    };
    let outside = market_risk
        .then(|| outside_market_heading(doc, (scope.0, audit_end), start.start, end))
        .flatten();
    Ok(Span {
        text,
        title,
        next,
        outside,
    })
}
fn block(doc: &Document, h: Heading, end: usize) -> Lookup<(&str, &str)> {
    let text = sections::trim(&doc.text[h.start..end]);
    if sections::trim(&doc.text[h.end..end]).is_empty() {
        return Err("no section text between the cited heading and the next boundary");
    }
    Ok((text, heading_text(doc, h)))
}
fn numbered(doc: &Document, scope: (usize, usize), n: u16) -> Lookup<(Heading, usize)> {
    let start =
        unique(headings_in(doc, scope).filter(|&h| note_heading(heading_text(doc, h)) == Some(n)))?;
    let next = headings_in(doc, (start.end, scope.1))
        .find(|&h| note_heading(heading_text(doc, h)).is_some())
        .filter(|&h| note_heading(heading_text(doc, h)) == n.checked_add(1))
        .ok_or("the next numbered note heading does not establish an end")?;
    Ok((start, next.start))
}

fn leaf(s: &str) -> Option<&str> {
    let s = s.trim().trim_end_matches(['.', ',']);
    let wrapper = re!(
        r"(?i)^(?:part\s+[iv]+\s*[-—–,:.]\s*)?item\s*7\b[\s.—–:-]*|^(?:management.s (?:financial )?discussion and analysis|md&a|financial review)\b"
    );
    let Some(m) = wrapper.find(s) else {
        return Some(s);
    };
    let after = s[m.end()..].trim_start();
    if after.is_empty() {
        return None;
    }
    if let Some(d) = re!(r"\s[-–—]\s*|[–—]").find_iter(after).last() {
        return Some(after[d.end()..].trim());
    }
    if m.as_str().to_ascii_lowercase().contains("item") && !wrapper.is_match(after) {
        return Some(after);
    }
    None
}
fn annual_caption(s: &str) -> Lookup<&str> {
    let mut quotes = quoted(s).filter_map(leaf);
    if let Some(first) = quotes.next() {
        return if quotes.next().is_none() {
            Ok(first)
        } else {
            Err("multiple named captions in the pointer")
        };
    }
    let captured = re!(r"(?i)\b(?:refer to|see|set forth in|entitled)\s+(?:the\s+)?([^\n,.;]{3,100}?)(?:\s+section)?\s+(?:on page\s+\d+\s+)?(?:of|in|under)\s+(?:part\s+ii\s*[-–—,:]?\s*)?(?:(?:the\s+)?md&a|item\s*7\b)")
        .captures(s)
        .or_else(|| re!(r"(?i)\bincluded in item\s*7\s*[,–—]\s*([^\n.;]{3,120})").captures(s))
        .and_then(|c| c.get(1)).map(|m| m.as_str());
    captured.ok_or("pointer does not identify one exact caption")
}

pub(super) fn annual<'d>(
    doc: &'d Document,
    sentence: &str,
    exhibit: bool,
    selected: Option<(usize, usize)>,
) -> Lookup<Span<'d>> {
    let scope = if exhibit {
        (0, doc.text.len())
    } else {
        selected
            .or_else(|| sections::reference_scope(doc, "10-K", "item_7"))
            .ok_or("no unique Item 7 boundary")?
    };
    let mut refs = note_refs(sentence);
    if let Some(reference) = refs.next() {
        if refs.next().is_some() || note_list(sentence) || annual_caption(sentence).is_ok() {
            return Err("pointer names more than one target");
        }
        let n = note_number(reference.as_str()).ok_or("invalid note number")?;
        let (start, end) = numbered(doc, scope, n)?;
        let (text, title) = block(doc, start, end)?;
        let outside = outside_market_heading(doc, scope, start.start, end);
        return Ok(Span {
            text,
            title,
            next: doc.text[end..].lines().next(),
            outside,
        });
    }
    subsection(doc, scope, annual_caption(sentence)?, !exhibit, true)
}

fn quarter_notes(doc: &Document) -> Option<(usize, usize)> {
    let intro = re!(
        r"(?i)^notes to (?:the )?(?:condensed )?consolidated financial statements(?:\s*\(unaudited\))?[.:]?$"
    );
    let h = unique(
        doc.headings
            .iter()
            .copied()
            .filter(|&h| intro.is_match(heading_text(doc, h))),
    )
    .ok()?;
    let end =
        re!(r"(?im)^part\s+ii\s*[-–—.:]?\s+other information\s*$").find_at(&doc.text, h.end)?;
    Some((h.end, end.start()))
}

pub(super) type QuarterRef<'d> = (&'d str, &'d str, Option<&'static str>);
pub(super) fn quarter<'d>(
    doc: &'d Document,
    sentence: &str,
    selected: Option<(usize, usize)>,
) -> Lookup<QuarterRef<'d>> {
    let mut refs = note_refs(sentence);
    let reference = refs.next().ok_or("pointer does not name a numbered note")?;
    if refs.next().is_some() || note_list(sentence) {
        return Err("pointer names more than one note");
    }
    let after = &sentence[reference.end()..];
    if re!(r"(?i)\b(?:annual report|form\s+10-k|prior quarter)\b").is_match(sentence)
        && !re!(r"(?i)^\s+of this\s+(?:form 10-q|quarterly report|report)\b").is_match(after)
    {
        return Err("pointer does not uniquely identify a note in this quarterly filing");
    }
    let scope = selected
        .or_else(|| sections::reference_scope(doc, "10-Q", "part1_item1"))
        .or_else(|| quarter_notes(doc))
        .ok_or("no unique financial statements or notes boundary")?;
    let n = note_number(reference.as_str()).ok_or("invalid note number")?;
    let (start, end) = numbered(doc, scope, n)?;
    let before = &sentence[..reference.start()];
    let named = re!(r"(?i)\b(?:see|refer to)\s+(?:the information (?:set forth )?in\s+|(?:the )?discussion of\s+)?((?-i:\p{Lu})[^\n.;]{1,120}?)\s+in\s*$")
        .captures(before).and_then(|c| c.get(1)).map(|m| m.as_str());
    let in_note = re!(r"(?i)\bunder (?:the )?(?:caption|heading)\s+(.*)$")
        .captures(after)
        .and_then(|c| c.get(1))
        .and_then(|m| quoted(m.as_str()).next());
    let caption = quoted(before).last().or(named).or(in_note);
    if let Some(caption) = caption {
        if let Ok(span) = subsection(doc, (start.end, end), caption, true, false) {
            return Ok((span.text, span.title, None));
        }
        let (text, title) = block(doc, start, end)?;
        return Ok((
            text,
            title,
            Some(
                "cited subsection absent or not reliably bounded; returned the full numbered note",
            ),
        ));
    }
    let (text, title) = block(doc, start, end)?;
    Ok((text, title, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annual<'d>(doc: &'d Document, sentence: &str, exhibit: bool) -> Lookup<Span<'d>> {
        super::annual(doc, sentence, exhibit, None)
    }
    fn quarter<'d>(doc: &'d Document, sentence: &str) -> Lookup<QuarterRef<'d>> {
        super::quarter(doc, sentence, None)
    }

    #[test]
    fn caption_preserves_children_and_refuses_duplicate_or_unbounded_targets() {
        let html = "<h2>Market Risk</h2><p>Exposure.</p><h3>Rates</h3><p>Interest rates.</p><h2>Controls</h2><p>Control text.</p>";
        let d = Document::parse_headed(html);
        assert_eq!(
            annual(&d, "See “Market Risk” in the Annual Report.", true),
            Ok(Span {
                text: "Market Risk\nExposure.\nRates\nInterest rates.",
                title: "Market Risk",
                next: Some("Controls"),
                outside: None
            })
        );
        let d = Document::parse_headed(&format!("{html}<h2>Market Risk</h2>"));
        assert!(
            annual(&d, "See “Market Risk” in the Annual Report.", true)
                .unwrap_err()
                .contains("more than once")
        );
        let d = Document::parse_headed("<h2>Market Risk</h2><p>Exposure.</p>");
        assert!(
            annual(&d, "See “Market Risk” in the Annual Report.", true)
                .unwrap_err()
                .contains("following heading")
        );
    }

    #[test]
    fn audit_uses_prefixed_headings_and_ignores_linked_contents() {
        let html = "<h2><a href='#rates'>Interest Rate Risk</a></h2><h2>Market Risk</h2><p>Exposure.</p><h2>Market Risk - Interest Rate</h2><p>Rate risk text.</p><h2>Controls</h2><p>Internal controls.</p>";
        let doc = Document::parse_headed(html);
        let span = annual(&doc, "See “Market Risk” in the Annual Report.", true).unwrap();
        assert!(span.text.ends_with("Rate risk text."));
        assert_eq!(span.next, Some("Controls"));
        assert_eq!(span.outside, None);
        let doc = Document::parse_headed(&format!(
            "{html}<h2>Value-at-Risk</h2><p>Other risk text.</p>"
        ));
        let span = annual(&doc, "See “Market Risk” in the Annual Report.", true).unwrap();
        assert_eq!(span.outside, Some("Value-at-Risk"));
    }

    #[test]
    fn page_heading_does_not_end_a_continued_caption() {
        let d = Document::parse_headed(
            "<h2>Market Risk</h2><p>Page one.</p><h1>Registrant</h1><h2>Market Risk (continued)</h2><p>Page two.</p><h1>Controls</h1>",
        );
        assert_eq!(
            annual(&d, "See “Market Risk” in the Annual Report.", true),
            Err("cited caption continues beyond the proposed ending heading")
        );
    }

    #[test]
    fn both_quarter_sections_use_the_same_filed_note_boundary() {
        let d = Document::parse_headed(&format!(
            "<h1>Item 1. Financial Statements</h1><p>{}</p><h2>Note 7. Disclosures</h2><p>Filed text.</p><p>NOTES TO CONDENSED CONSOLIDATED FINANCIAL STATEMENTS —— (Continued)</p><p>(Unaudited)</p><p>The Allstate Corporation 67</p><h2>Note 8. Income</h2><p>Income text.</p><h1>Item 2. Management's Discussion</h1>",
            "Financial report text. ".repeat(58)
        ));
        let mut result = json!({"section_pointers":{"part1_item3":"See Note 7 of this Form 10-Q.","part2_item1":"See Note 7 of this Form 10-Q."},"section_unavailable":{"part1_item3":"pointer_to_other_text","part2_item1":"pointer_to_other_text"}});
        follow_quarter(
            &d,
            &json!({"filing_url":"https://example.test/form.htm"}),
            None,
            &mut result,
        );
        for item in ["part1_item3", "part2_item1"] {
            assert_eq!(result["sections"][item], "Note 7. Disclosures\nFiled text.");
            assert_eq!(
                result["section_status"][item]["source"],
                json!({"document":"10-Q","url":"https://example.test/form.htm","part":"Note 7. Disclosures"})
            );
            assert!(result["section_pointers"][item].is_string());
            assert!(result["section_unavailable"].get(item).is_none());
        }
    }

    #[test]
    fn quarter_selects_a_proven_subheading_or_explains_the_full_note() {
        let d = Document::parse_headed(&format!(
            "<h1>Item 1. Financial Statements</h1><p>{}</p><h2>Note 7. Claims</h2><p>Other claims.</p><h3>Legal Proceedings</h3><p>Legal proceedings text.</p><h3>Insurance</h3><p>Insurance text.</p><h2>Note 8. Income</h2><p>Income text.</p><h1>Item 2. Management's Discussion</h1>",
            "Financial report text. ".repeat(58)
        ));
        assert_eq!(
            quarter(&d, "See “Legal Proceedings” in Note 7 of this Form 10-Q."),
            Ok((
                "Legal Proceedings\nLegal proceedings text.",
                "Legal Proceedings",
                None
            ))
        );
        let (full, title, fallback) =
            quarter(&d, "See “Other Proceedings” in Note 7 of this Form 10-Q.").unwrap();
        assert_eq!(title, "Note 7. Claims");
        assert!(full.ends_with("Insurance text."));
        assert!(fallback.unwrap().contains("full numbered note"));
        assert!(quarter(&d, "See Note 7 of our Annual Report on Form 10-K.").is_err());
    }
}
