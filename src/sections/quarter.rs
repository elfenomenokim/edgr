//! Quarterly statements, joint discussions, and explicit nil disclosures.
use super::*;

pub(super) fn seed(d: &Document, heads: &[(usize, String)], out: &mut Cuts) {
    let t = &d.text;
    if !out.contains_key(Q[1]) {
        let start = re!(
            r"(?im)^management[’']s (?:narrative )?(?:financial )?discussion and analysis(?: of(?: the)?(?: financial(?: condition)?)?(?: and)?(?: results of operations)?)?\.?[ \t]*$"
        );
        let end = re!(
            r"(?im)^(?:quantitative and qualitative disclosures? about market risks?|(?:disclosure )?controls and procedures|part ii\b.{0,30})\s*$"
        );
        for m in start.find_iter(t) {
            if let Some(e) = end.find_at(t, m.end())
                && e.start() - m.start() > 2000
            {
                add(
                    out,
                    Q[1],
                    trim(&t[m.start()..e.start()]),
                    "heading_scan",
                    "discussion printed without item number",
                );
                break;
            }
        }
    }
    if (!out.contains_key(Q[0]) || !out.contains_key(Q[1]))
        && let [Some(x), Some(y)] = linked_pair(d, false)
    {
        for (key, a) in [(Q[0], x), (Q[1], y)] {
            if out.contains_key(key) {
                continue;
            }
            if let Some(end) = heads
                .iter()
                .map(|h| h.0)
                .chain([x, y])
                .filter(|&z| z > a)
                .min()
                && end - a > 2000
                && let Some(text) = t.get(a..end)
            {
                add(
                    out,
                    key,
                    trim(text),
                    "toc",
                    "from the contents link to the next item",
                )
            }
        }
    }
}

pub(super) fn repair(d: &Document, heads: &[(usize, String)], out: &mut Cuts) {
    let t = &d.text;
    let discussion = re!(
        r"(?im)^(?:item\s*2\s*[.:–—-]?\s+)?management[’']s (?:narrative )?(?:financial )?discussion and analysis[^\n]{0,85}$"
    );
    let statement = re!(
        r"(?im)^(?:(?:unaudited|condensed|consolidated)\s+)*(?:balance sheets?|(?:income|cash flows?) statements?|statements? of (?:comprehensive |consolidated )?(?:income|operations|cash flows))\b[^\n]{0,110}$"
    );
    let stop = re!(
        r"(?im)^(?:part\s+i\s*[.,:–—-]+\s*)?item\s*(?:3\s*[.:–—-]?\s+quantitative|4\s*[.:–—-]?\s+controls)\b|^part\s+ii\s*[.:–—-]+\s*other information\b"
    );
    let repair = out.get(Q[1]).is_none_or(|c| {
        contents_list(&c.body)
            || c.check.is_some()
                && !c
                    .body
                    .lines()
                    .next()
                    .is_some_and(|l| l.to_ascii_lowercase().starts_with("item"))
                && c.body.len() > 2000
    });
    if repair {
        let linked = d.links.iter().filter_map(|&(a, b, ref id)| {
            if a > 20_000 || !discussion.is_match(t[a..b].trim()) {
                return None;
            }
            let &pos = d.ids.get(id)?;
            if pos <= b {
                return None;
            }
            let m = discussion.find_at(t, pos)?;
            (m.start() - pos < 2200).then_some(m.start())
        });
        let mut linked: Vec<_> = linked.collect();
        linked.sort_unstable();
        linked.dedup();
        let cut = |a: usize| {
            let limit = t.floor_char_boundary((a + 3600).min(t.len()));
            let first = &t[a..limit];
            if contents_list(first) || first.lines().filter(|l| l.len() > 160).take(2).count() < 2 {
                return None;
            }
            let end = statement
                .find_at(t, a + 1)
                .into_iter()
                .chain(stop.find_at(t, a + 1))
                .map(|m| m.start())
                .chain(
                    heads
                        .iter()
                        .filter(|(pos, key)| {
                            *pos > a
                                && matches!(
                                    key.as_str(),
                                    "part1_item3" | "part1_item4" | "part2_item1"
                                )
                        })
                        .map(|h| h.0),
                )
                .min()?;
            (end - a > 2000 && !contents_list(&t[a..end])).then_some((a, end))
        };
        let mut spans: Vec<_> = linked.iter().filter_map(|&a| cut(a)).collect();
        spans.dedup();
        let has_links = !spans.is_empty();
        if !has_links && let Some(span) = discussion.find_iter(t).find_map(|m| cut(m.start())) {
            spans.push(span);
        }
        if let Some(&(a, b)) = spans.first() {
            let mut body = String::new();
            let mut end = 0;
            for &(x, y) in &spans {
                if x < end {
                    continue;
                }
                if !body.is_empty() {
                    body.push_str("\n\n");
                }
                body.push_str(trim(&t[x..y]));
                end = y;
            }
            if let Some(old) = out.get(Q[1])
                && old.body.len() > body.len()
                && !contents_list(&old.body)
                && old.check.is_none()
            { /* a bounded substantive scan stays */
            } else {
                add(
                    out,
                    Q[1],
                    &body,
                    if has_links { "toc" } else { "heading_scan" },
                    "from filed discussion captions to the next statements or item",
                );
                if spans.len() == 1 {
                    out.get_mut(Q[1]).unwrap().span = Some((a, b));
                }
            }
        }
    }
    if out.get(Q[0]).is_none_or(|c| contents_list(&c.body)) {
        let start_link = re!(
            r"(?i)^(?:item\s*1\s*[.:–—-]?\s*)?(?:(?:unaudited|condensed|consolidated)\s+)*(?:financial statements|balance sheets?)\b[^\n]{0,90}$"
        );
        let end = out.get(Q[1]).and_then(|c| {
            c.span
                .map(|s| s.0)
                .or_else(|| t.find(c.body.lines().next()?))
        });
        if let Some(end) = end {
            let targets = d.links.iter().filter_map(|&(a, b, ref id)| {
                let &p = d.ids.get(id)?;
                let label = t[a..b].trim();
                let company_anchor = label.len() < 110
                    && re!(r"(?i)\b(?:corporation|incorporated|company|inc\.?|l\.?l\.?c\.?)$")
                        .is_match(label)
                    && t[p..]
                        .trim_start()
                        .lines()
                        .next()
                        .is_some_and(|line| line.trim().eq_ignore_ascii_case(label));
                (a < 20_000 && p > b && p < end && (start_link.is_match(label) || company_anchor))
                    .then_some((p, "toc"))
            });
            // A real heading can be immediately followed by its own folio;
            // recover it only if the ensuing statements prove this is not a TOC row.
            let mut at = 0;
            let starts = t[..end].split_inclusive('\n').filter_map(|line| {
                let start = at;
                at += line.len();
                (start < 24_000
                    && re!(r"(?i)^\s*item\s*1\b").is_match(line)
                    && head(
                        "10-Q",
                        &t[start..t.floor_char_boundary((start + 220).min(end))],
                    )
                    .as_deref()
                        == Some(Q[0]))
                .then_some((start, "heading_scan"))
            });
            let notes =
                re!(r"(?im)^(?:combined )?notes to [^\n]{0,70}financial statements[^\n]{0,35}$");
            for (p, method) in targets.chain(starts) {
                let Some(m) = statement.find_at(t, p) else {
                    continue;
                };
                if m.start() - p > 1000 || m.start() >= end {
                    continue;
                }
                let this = statement
                    .find_at(t, m.end())
                    .map_or(end, |n| n.start().min(end));
                if this - m.end() < 350
                    || !re!(r"\d[,\.]\d|\$|\t[ \t(\d]+\t").is_match(&t[m.end()..this])
                {
                    continue;
                }
                if !notes.find_iter(&t[m.end()..end]).any(|n| {
                    let z=m.end()+n.start();let a=m.start();
                    z-a>1700 && end-z>2500 && re!(r"(?i)\b(?:total assets|total current assets)\b").is_match(&t[a..z])
                    && re!(r"(?i)\b(?:statements? (?:of|for) (?:consolidated )?cash flows|cash flow statements?)\b").is_match(&t[a..z])
                }) {continue;}
                let line = t[..p].rfind('\n').map_or(0, |pos| pos + 1);
                let start = if p - line < 100 { line } else { p };
                add(
                    out,
                    Q[0],
                    trim(&t[start..end]),
                    method,
                    if method == "toc" {
                        "linked first statement through the notes to the next item"
                    } else {
                        "from the first verified statement through the notes to the next item"
                    },
                );
                out.get_mut(Q[0]).unwrap().span = Some((start, end));
                break;
            }
        }
    }
    for row in &d.rows {
        if row.first().is_none_or(|&(a, _)| a > 16_000) {
            continue;
        }
        let cells: Vec<_> = row
            .iter()
            .map(|&(a, b)| t[a..b].trim())
            .filter(|s| !s.is_empty())
            .collect();
        let Some(answer) = cells
            .last()
            .filter(|s| re!(r"(?i)^(?:inapplicable|not applicable|none)\.?$").is_match(s))
        else {
            continue;
        };
        let heading = cells[..cells.len() - 1].join(" ");
        if let Some(key) = head("10-Q", &heading)
            && key.starts_with("part2_")
            && !out.contains_key(&key)
        {
            add(
                out,
                &key,
                &format!("{heading}\n{answer}"),
                "toc",
                "filed contents row explicitly says the item is inapplicable",
            );
        }
    }
    // Some quarterly forms explicitly mark an omitted item in the contents
    // alone. The marker and its exact explanation must both be filed.
    let lead = &t[..t.floor_char_boundary(t.len().min(16_000))];
    if re!(r"(?im)^\*[ \t]*not applicable\.[ \t]*$").is_match(lead) {
        for c in re!(r"(?im)^(item\s*\d{1,2}[a-d]?[^\n]*(?:\n[^\n]{5,95})?)\n[ \t]*\*[ \t]*$")
            .captures_iter(lead)
        {
            if let Some(key) = head("10-Q", &c[1])
                && key.starts_with("part2_")
                && !out.contains_key(&key)
            {
                add(
                    out,
                    &key,
                    &format!("{}\nNot applicable.", c[1].trim()),
                    "toc",
                    "filed contents marker explicitly means not applicable",
                );
            }
        }
    }
}

pub(super) fn unique_linked_pair(d: &Document) -> [Option<usize>; 2] {
    linked_pair(d, true)
}

fn linked_pair(d: &Document, require_unique: bool) -> [Option<usize>; 2] {
    let t = &d.text;
    let mut pair = [None, None];
    for &(a, b, ref id) in &d.links {
        if a > t.len() / 8 {
            break;
        }
        let Some(label) = t.get(a..b) else { continue };
        let Some(&target) = d.ids.get(id) else {
            continue;
        };
        if target <= b {
            continue;
        }
        let k = if label.trim().eq_ignore_ascii_case("Financial Statements") {
            0
        } else if re!(r"(?i)^management.s discussion and analysis").is_match(label.trim()) {
            1
        } else {
            continue;
        };
        if require_unique && pair[k].is_some_and(|old| old != target) {
            return [None, None];
        }
        pair[k].get_or_insert(target);
    }
    pair
}
