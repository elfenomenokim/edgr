//! Resolve named financial sections only when the target has independent evidence.
use crate::*;
use html::Document;
mod named;

pub(crate) fn statements(t: &str) -> Option<&str> {
    let audit = re!(
        r"(?im)^(?:index (?:to|of) (?:the )?(?:consolidated )?financial statements(?: and .{0,40})?|report of independent registered public accounting firm(?:\s*\(.{1,40}\))?|report of management)[.: \t]*$"
    );
    let balance = re!(
        r"(?im)^(?:condensed )?consolidated (?:balance sheets?|statements? of financial (?:position|condition))(?:[ \t]+as of[ \t]+[^\n]{3,80})?[ \t]*$"
    );
    let cash = re!(
        r"(?im)^(?:condensed )?(?:(?:consolidated statements? of|statements? of consolidated) cash flows?|consolidated cash flows? statements?)[ \t]*$"
    );
    let income = re!(
        r"(?i)^(?:consolidated statements? of|statements? of consolidated) (?:comprehensive )?(?:income|earnings|operations|loss)\s*$"
    );
    let notes = re!(
        r"(?i)^notes to (?:the )?(?:condensed )?(?:consolidated )?financial statements(?:[ \t]+\([^\n]{1,100}\))?[.: \t]*$"
    );
    let stops = re!(
        r"(?im)^(?:item\s+(?:7a|9[a-c]?|10|15|16)\b|part\s+i[ .,]*item\s+1[ .\t]*$|signatures?[ \t]*$|index to exhibits|exhibit index|management.s discussion and analysis\b|glossary\s*$|market information\s*$|exhibits?\s*\(b\)|(?:\([a-z]\)[ \t]*)?(?:\(\d+\)[ \t]*)?exhibits?[. :\t]*$)"
    );
    let mut start = None;
    let mut b = None;
    let mut c = None;
    let mut offset = 0;
    for line in t.split_inclusive('\n') {
        let at = offset;
        offset += line.len();
        // A table title and the company name can share the first row.
        let line = line.split('\t').next().unwrap_or_default().trim();
        if line.is_empty() || line.len() > 180 {
            continue;
        }
        if re!(r"^\s*(?:[A-Z]-)?\d{1,3}[ \t]*\n").is_match(&t[offset..])
            && (income.is_match(line)
                || balance.is_match(line)
                || cash.is_match(line)
                || line.eq_ignore_ascii_case("Market Information"))
        {
            continue;
        }
        if stops.is_match(line) {
            start = None;
            b = None;
            c = None;
            continue;
        }
        if (audit.is_match(line) && !line.to_ascii_lowercase().contains("and schedule"))
            || income.is_match(line)
        {
            if start.is_some_and(|p| at - p > 50000) {
                start = None;
                b = None;
                c = None
            }
            start.get_or_insert(at);
        }
        if balance.is_match(line) {
            b = Some(at)
        }
        if cash.is_match(line) {
            c = Some(at)
        }
        if let (Some(x), Some(y)) = (b, c)
            && notes.is_match(line)
            && at - x.min(y) > 3000
        {
            let a = start
                .filter(|&p| p < x.min(y) && x.min(y) - p < 50000)
                .unwrap_or(x.min(y));
            let mut end = stops.find_at(t, offset).map_or(t.len(), |m| m.start());
            if let Some(m) = re!(
                r"(?im)^management.s report on internal control over financial reporting[ \t]*$"
            )
            .find(&t[offset..end])
                && audit.is_match(&t[offset..offset + m.start()])
            {
                end = offset + m.start()
            }
            if end - at > 3000 {
                let tail = &t[at..end];
                if let Some(intro)=re!(r"(?im)^[^\n]{0,60}(?:following documents|following exhibits)[^\n]{0,130}\b(?:filed herewith|incorporated (?:herein )?by reference)\b").find_iter(tail).find(|m| {
                    let after=&tail[m.end()..tail.floor_char_boundary((m.end()+4500).min(tail.len()))];
                    re!(r"(?im)^\s*\d{1,3}\.\d{1,3}[^\pL\n]{0,5}(?:\n|\t| +)[^\n]{5,410}(?:incorporated(?: herein)? by reference|filed herewith)").find_iter(after).take(3).count()==3
                }) { end=at+intro.start(); }
                return t.get(a..end);
            }
        }
    }
    None
}
fn discussion<'a>(t: &'a str, sentence: &str, exhibit: bool) -> Option<&'a str> {
    let begin = re!(
        r"(?im)^management.s (?:financial )?discussion and analysis(?: of financial condition and[ \t\n]+results of operations)?[. \t]*$"
    );
    let next = re!(
        r"(?im)^(?:reports? of independent registered[^\n]{0,90}$|reports? of management(?: on internal control[^\n]{0,70})?[. \t]*$|management.s (?:annual )?report on[^\n]{0,90}$|consolidated (?:balance sheets|financial statements|income statements)[. \t]*$|statements of consolidated income[. \t]*$|supplemental information$|supplemental consolidating data$|market risk disclosure$|item (?:7a|8|9)\b|directors and officers\b|signatures?$)"
    );
    let requested =
        re!(r#"(?i)[“"](management.s (?:financial )?discussion and analysis[^”"]*)[”"]"#)
            .captures(sentence)
            .and_then(|c| c.get(1));
    for m in begin.find_iter(t) {
        if let Some(caption) = requested
            && !same_caption(caption.as_str(), m.as_str())
        {
            continue;
        }
        let risk = exhibit
            .then(|| {
                re!(r"(?im)^quantitative and qualitative disclosures[^\n]{0,100}$")
                    .find_at(t, m.end())
            })
            .flatten();
        let Some(end) = next
            .find_at(t, m.end())
            .into_iter()
            .chain(risk)
            .min_by_key(|m| m.start())
        else {
            continue;
        };
        if end.start() - m.start() > 5000
            && !re!(r"(?i)^\s*(?:\d{1,3}|[a-z]\s*-\s*\d{1,3})[ \t]*\n").is_match(&t[m.end()..])
        {
            // Repeated copies of the caption at page tops are not new Item 7s.
            return t.get(m.start()..end.start());
        }
    }
    None
}

fn same_caption(a: &str, b: &str) -> bool {
    a.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .eq(b
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase))
}
fn exhibit(sec: &Sec, meta: &V, kind: &str) -> Result<(String, Document)> {
    let url = s(&meta["filing_url"]);
    let acc = s(&meta["accession"]);
    let files = archive::list(sec, acc, url)?;
    let mut it = files.iter().filter(|f| {
        (kind == "EX-13" && matches!(f.kind.as_str(), "EX-13.1" | "EX-13.01"))
            || f.kind.eq_ignore_ascii_case(kind)
    });
    let f = it
        .next()
        .with_context(|| format!("no HTML {kind} in the filing's exhibit list"))?;
    ensure!(
        it.next().is_none(),
        "ambiguous {kind} in the filing's exhibit list"
    );
    let (src, html) = archive::read(sec, acc, url, &f.file)?;
    Ok((src, Document::parse_headed(&html)))
}

fn exhibit_99(sentence: &str) -> Result<Option<String>> {
    let marker = re!(r"(?i)\b(?:exhibits?\s+|ex-)(99\.\d{1,3})\b");
    let mut all = marker.captures_iter(sentence).filter_map(|c| c.get(1));
    let Some(first) = all.next() else {
        return Ok(None);
    };
    ensure!(
        all.all(|m| m.as_str() == first.as_str())
            && !re!(r"(?i)^\s*(?:[,–—-]\s*(?:and\s+)?|and\s+|through\s+)99\.\d+\b")
                .is_match(&sentence[first.end()..]),
        "pointer names multiple Exhibit 99 documents"
    );
    Ok(Some(format!("EX-{}", first.as_str())))
}
fn page_range(sentence: &str) -> Option<(usize, usize)> {
    let m =
        re!(r"(?i)\bpages?\s+(\d{1,3})\s*(?:through|to|[-–—])\s*(\d{1,3})\b").captures(sentence)?;
    let a = m[1].parse().ok()?;
    let b = m[2].parse().ok()?;
    (a > 0 && a < b).then_some((a, b))
}
// Validate the table in Item 15 before treating its page column as a range.
fn statement_list(text: &str) -> Option<(usize, usize)> {
    let mut rows = Vec::new();
    for c in re!(r"(?im)^(?:consolidated (?:income statement|comprehensive income statement|balance sheet|statement of (?:cash flows|changes in equity))|notes to consolidated financial statements|report of independent registered public accounting firm)\s+(\d{1,3})(?:[-–](\d{1,3}))?[ \t]*$").captures_iter(text){
 let start=c[1].parse().ok()?;
 let end=c.get(2).and_then(|n|n.as_str().parse().ok()).unwrap_or(start);
 if rows.last().is_some_and(|&(_,n)|start!=n+1){rows.clear()}
 rows.push((start,end));
 }
    if rows.len() < 6 {
        return None;
    }
    Some((rows.first()?.0, rows.last()?.1))
}
// A physical break separates two pages. Vote on offsets from printed page
// numbers on either side, allowing both top and bottom numbering.
fn printed(d: &Document, (a, b): (usize, usize)) -> Option<&str> {
    let mut votes = std::collections::HashMap::<isize, usize>::new();
    for (i, &pos) in d.breaks.iter().enumerate() {
        let pre = d.text.get(..pos)?;
        let post = d.text.get(pos..)?;
        let tail = &pre[pre.ceil_char_boundary(pre.len().saturating_sub(130))..];
        let front = &post[..post.floor_char_boundary(post.len().min(160))];
        let bottom =
            re!(r"(?i)(?:^|\s)([0-9]{1,3})(?:[ \t\n]+[A-Z][^\n]{1,58})?\s*$").captures(tail);
        let top = re!(r"(?i)^(?:table of contents\n)?(\d{1,3})\n").captures(front);
        for (c, delta) in [(bottom, 1), (top, 0)] {
            if let Some(m) = c
                && let Ok(n) = m[1].parse::<isize>()
            {
                *votes
                    .entry(isize::try_from(i).ok()? - n - delta)
                    .or_default() += 1;
            }
        }
    }
    let (&offset, &count) = votes.iter().max_by_key(|(_, v)| *v)?;
    if count < 4 || count * 2 <= votes.values().sum() {
        return None;
    }
    let at = |p: usize| {
        let index = isize::try_from(p).ok()? + offset;
        if index == -1 {
            Some(0)
        } else if index == isize::try_from(d.breaks.len()).ok()? {
            Some(d.text.len())
        } else {
            d.breaks.get(usize::try_from(index).ok()?).copied()
        }
    };
    let body = d.text.get(at(a)?..at(b + 1)?)?.trim();
    Some(body.strip_prefix("Table of Contents\n").unwrap_or(body))
}
// Financial appendices usually restart the folios at F-1. Resolve only a
// consecutive run on physical pages, not the like-numbered index entries.
pub(crate) fn financial_pages<'a>(d: &'a Document, sentence: &str) -> Option<(&'a str, String)> {
    let named = re!(r"(?i)\bpages?\s+([a-z])\s*[-–]\s*(\d{1,3})(?:\s*(?:through|to|[-–—])\s*([a-z])\s*[-–]\s*(\d{1,3}))?\b").captures(sentence)?;
    let prefix = &named[1];
    let a: usize = named[2].parse().ok()?;
    let requested_end = named
        .get(4)
        .map(|m| m.as_str().parse::<usize>())
        .transpose()
        .ok()?;
    if named
        .get(3)
        .is_some_and(|m| !m.as_str().eq_ignore_ascii_case(prefix))
    {
        return None;
    }
    let mut seqs: Vec<Vec<(usize, usize, usize)>> = Vec::new();
    for c in re!(r"(?im)^[ \t]*([a-z])\s*[-–][ \t]*(\d{1,3})[ \t]*$").captures_iter(&d.text) {
        if !c[1].eq_ignore_ascii_case(prefix) {
            continue;
        }
        let m = c.get(0)?;
        let n: usize = c[2].parse().ok()?;
        let i = d.breaks.partition_point(|&b| b <= m.start());
        if n == a {
            seqs.push(vec![(m.start(), m.end(), i)]);
        } else if let Some(s) = seqs.last_mut()
            && n == a + s.len()
            && s.last().is_some_and(|&(_, _, p)| p + 1 == i)
        {
            s.push((m.start(), m.end(), i));
        }
    }
    seqs.sort_unstable_by_key(|s| std::cmp::Reverse(s.len()));
    let seq = seqs.first()?;
    if seq.len() < 3 || seqs.get(1).is_some_and(|s| s.len() == seq.len()) {
        return None;
    }
    let count = requested_end.map_or(Some(seq.len()), |b| b.checked_sub(a)?.checked_add(1))?;
    let last = seq.get(count.checked_sub(1)?)?;
    let footer = seq
        .iter()
        .filter(|&&(_, end, i)| {
            d.breaks
                .get(i)
                .is_some_and(|&b| b.saturating_sub(end) < 190)
        })
        .count();
    let header = seq
        .iter()
        .filter(|&&(start, _, i)| {
            i.checked_sub(1)
                .and_then(|p| d.breaks.get(p))
                .is_some_and(|&b| start - b < 190)
        })
        .count();
    let (a0, _, first) = seq[0];
    let (mut start, mut end) = if footer > header && footer * 2 >= seq.len() {
        (
            first
                .checked_sub(1)
                .and_then(|p| d.breaks.get(p))
                .copied()
                .unwrap_or(0),
            last.0,
        )
    } else if header > footer && header * 2 >= seq.len() {
        (a0, d.breaks.get(last.2).copied().unwrap_or(d.text.len()))
    } else {
        return None;
    };
    let body = d.text.get(start..end)?;
    // A sufficiently long numbered run alone could still be an exhibit.
    if body.len() < 8000
        || !re!(r"(?i)notes to (?:the )?(?:consolidated )?financial statements").is_match(body)
        || !re!(r"(?i)statements? of (?:consolidated )?cash flows").is_match(body)
    {
        return None;
    }
    let index =
        re!(r"(?im)^index (?:of|to) (?:the )?(?:consolidated )?financial statements[^\n]{0,75}$");
    let page_one = &d.text[start..d.text.floor_char_boundary((start + 5000).min(end))];
    // Trust an index only if it has forward fragment links into this very
    // appendix or a printed list with both statements and notes.
    let index_at=index.find(page_one).filter(|m| {
        let from=start+m.start();
        d.links.iter().filter(|(x,_,id)| *x >= from && *x < start+page_one.len()
            && d.ids.get(id).is_some_and(|&p| p>start+page_one.len() && p<end)).take(3).count()>=3
            || re!(r"(?i)notes to (?:the )?(?:consolidated )?financial statements[^\n]{0,50}\s+[a-z]\s*-\s*\d+\b").is_match(&page_one[m.end()..])
    });
    let item15 = statement_items(&d.text[..start]);
    let statement_index = index_at.map(|m| &page_one[m.start()..]).or(item15);
    let mut schedules = None;
    if let Some(index) = statement_index
        && requested_end.is_none()
        && index.to_ascii_lowercase().contains("schedule")
    {
        let listed = re!(r"(?i)\bS\s*[-–]\s*(\d{1,3})\b")
            .captures_iter(index)
            .filter_map(|c| c[1].parse::<usize>().ok())
            .max();
        if let Some(last) = listed {
            let mut at = end;
            for (expected, c) in (1..)
                .zip(re!(r"(?im)^S[ \t]*[-–][ \t]*(\d{1,3})[ \t]*$").captures_iter(&d.text[end..]))
            {
                let m = c.get(0)?;
                let n = c[1].parse::<usize>().ok()?;
                let page = d.text.get(at..end + m.start())?;
                if n != expected
                    || page.len() > 65_000
                    || !re!(r"(?im)(?:^|\t)schedule\s+[ivx]+\b").is_match(page) && n == 1
                {
                    break;
                }
                at = end + m.end();
                if n >= last {
                    schedules = Some(n);
                }
            }
            schedules?;
            end = at;
        }
    }
    if let Some(idx) = index_at {
        start += idx.start();
    } else if let Some(m) = re!(r"(?i)^\s*table of contents\s*\n").find(&d.text[start..end]) {
        start += m.end();
    }
    let prefix = prefix.to_ascii_uppercase();
    let mut part = format!(
        "printed pages {prefix}-{a} through {prefix}-{}",
        a + count - 1
    );
    if let Some(last) = schedules {
        part.push_str(&format!(" and schedules S-1 through S-{last}"));
    }
    Some((d.text.get(start..end)?, part))
}

fn statement_items(t: &str) -> Option<&str> {
    let item = re!(r"(?im)^(?:part\s+iv[\s.,]*)?item\s+15[.: \t]+exhibits?[^\n]{0,120}$")
        .find_iter(t)
        .last()?;
    let start = item.end();
    let limit = t.floor_char_boundary((start + 9500).min(t.len()));
    let tail = &t[start..limit];
    let end = re!(
        r"(?im)^(?:\(?[a-z1-9]\)[ \t]*)?index (?:to|of) exhibits\b|^item\s+16\b|^signatures?\b"
    )
    .find(tail)
    .map_or(tail.len(), |m| m.start());
    let span = &tail[..end];
    (re!(r"(?i)financial statements").is_match(span)
        && re!(r"(?i)cash flows").is_match(span)
        && re!(r"(?i)balance sheets").is_match(span))
    .then_some(span)
}

fn item15_folio(doc: &Document, sentence: &str, structural: &str) -> Option<String> {
    if !re!(r"(?i)\bitem\s+15\b").is_match(sentence) {
        return None;
    }
    let a = structural.as_ptr().addr() - doc.text.as_ptr().addr();
    let listing = statement_items(&doc.text[..a])?;
    let x = listing.as_ptr() as usize - doc.text.as_ptr() as usize;
    let target = doc
        .links
        .iter()
        .filter(|(from, to, _)| *from >= x && *to <= x + listing.len())
        .filter_map(|(from, to, id)| doc.ids.get(id).copied().map(|at| (*from, *to, at)))
        .find(|(from, to, at)| {
            at.abs_diff(a) < 1800
                && re!(r"(?i)independent registered public accounting firm")
                    .is_match(&doc.text[*from..*to])
        });
    target?;
    let audit =
        re!(r"(?im)^reports? of independent registered public accounting firm[^\n]{0,100}$")
            .find(listing)?;
    let next =
        &listing[audit.end()..listing.floor_char_boundary((audit.end() + 220).min(listing.len()))];
    let folio = re!(r"(?im)\b[a-z][ \t]*[-–][ \t]*\d{1,3}[ \t]*$").find(next)?;
    Some(format!("page {}", folio.as_str().trim()))
}

fn caption<'a>(t: &'a str, begin: &regex::Regex, end: &regex::Regex) -> Option<&'a str> {
    for m in begin.find_iter(t) {
        if let Some(stop) = end.find_at(t, m.end())
            && stop.start() - m.start() > 5000
            && !re!(r"^\s*\d{1,3}\s*\n").is_match(&t[m.end()..])
        {
            return t.get(m.start()..stop.start());
        }
    }
    None
}
fn appendix(name: &str, sentence: &str, t: &str) -> Option<String> {
    let controls = re!(
        r"(?im)^(?:controls and procedures|recent accounting developments|report of management on internal control.*)$"
    );
    if name == "item_1a" {
        return caption(t, re!(r"(?im)^risk factors$"), controls).map(String::from);
    }
    if name == "item_8" && sentence.contains("Quarterly Financial Data") {
        return caption(
            t,
            re!(r"(?im)^financial statements$"),
            re!(r"(?im)^glossary of .*$"),
        )
        .map(String::from);
    }
    if name != "item_7" {
        return None;
    }
    if sentence.contains("Financial Review") {
        return caption(t, re!(r"(?im)^financial review$"), controls).map(String::from);
    }
    let notes = re!(r"(?i)\bNotes (\d+(?:,\s*\d+)*(?:,? and \d+)?)\b").captures(sentence)?;
    let mut body=caption(t,re!(r"(?im)^management.s discussion and analysis of financial condition and results of operations$"),re!(r"(?im)^report of management on internal control.*$"))?.to_owned();
    let headings: Vec<_> = re!(r"(?im)^note\s+(\d+)\s*[.:–—-]\s*\w.{0,110}$")
        .captures_iter(t)
        .filter(|m| {
            m.get(0).is_some_and(|v| v.start() > body.len())
                && !m[0].to_ascii_lowercase().contains("continued")
        })
        .filter_map(|m| Some((m[1].parse::<usize>().ok()?, m.get(0)?.start())))
        .collect();
    for n in re!(r"\d+").find_iter(&notes[1]) {
        let num = n.as_str().parse::<usize>().ok()?;
        let pair = headings
            .windows(2)
            .find(|p| p[0].0 == num && p[1].0 == num + 1)?;
        body.push_str("\n\n");
        body.push_str(t.get(pair[0].1..pair[1].1)?)
    }
    Some(body)
}
fn located_part(name: &str, sentence: &str) -> String {
    if name == "item_8" {
        if sentence.contains("Quarterly Financial Data") {
            return "“Financial Statements” to “Quarterly Financial Data”".into();
        }
        return "the financial statements, audit report and notes".into();
    }
    let caption = if name == "item_1a" {
        "Risk Factors"
    } else if sentence.contains("Financial Review") {
        "Financial Review"
    } else {
        re!(r#"(?i)[“"](Management.s (?:Financial )?Discussion and Analysis[^”"]*)[”"]"#)
            .captures(sentence)
            .and_then(|c| c.get(1))
            .map_or("Management’s Discussion and Analysis", |m| {
                m.as_str().trim_end_matches(['.', ','])
            })
    };
    let mut part = format!("“{caption}” to the next main heading");
    if let Some(notes) = re!(r"(?i)\bNotes (\d+(?:,\s*\d+)*(?:,? and \d+)?)\b").captures(sentence) {
        let numbers = re!(r"\d+")
            .find_iter(&notes[1])
            .map(|v| v.as_str())
            .collect::<Vec<_>>();
        part.push_str(" and Notes ");
        part.push_str(&numbers.join(", "));
    }
    part
}
pub fn follow(
    sec: &Sec,
    doc: &Document,
    meta: &V,
    scopes: &sections::ReferenceScopes,
    result: &mut V,
) {
    let mut external = std::collections::HashMap::new();
    for name in ["item_1a", "item_7", "item_7a", "item_8"] {
        let sentence = s(&result["section_pointers"][name]);
        if sentence.is_empty() {
            continue;
        }
        let list =
            if name == "item_8" && re!(r"(?i)reference is made to item 15\b").is_match(sentence) {
                statement_list(&doc.text)
            } else {
                None
            };
        let exact = if name == "item_1a" {
            None
        } else {
            match exhibit_99(sentence) {
                Ok(kind) => kind,
                Err(e) => {
                    note(result, name, format!("not followed: {e}"));
                    continue;
                }
            }
        };
        let ex=exact.is_some()||list.is_some()||(!re!(r"(?i)\bthis annual report\b").is_match(sentence)&&re!(r"(?i)\bexhibit\s+13\b|\bannual report(?:\s+to\s+(?:shareholders|stockholders)|\s+under\b|\s+on pages?\s+\d+|[.,;]|\s*$)").is_match(sentence));
        let range = page_range(sentence).or(list);
        let (source, document, kind) = if ex {
            if meta["filing_url"].is_null() {
                continue;
            }
            let kind = exact.as_deref().unwrap_or("EX-13");
            match external
                .entry(kind.to_owned())
                .or_insert_with(|| exhibit(sec, meta, kind))
            {
                Ok((url, document)) => (url.as_str(), &*document, kind),
                Err(e) => {
                    let reason = format!("{e:#}");
                    result["meta"]["exhibit_error"] = json!(reason);
                    result["section_status"][name]["notes"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!(format!("not followed: {reason}")));
                    continue;
                }
            }
        } else {
            (s(&meta["filing_url"]), doc, "10-K")
        };
        // Explicit filed page ranges already supply independent boundaries.
        // Infer caption boundaries only when the pointer omits them.
        if name == "item_7a" && range.is_none() {
            let scope = if ex {
                None
            } else {
                scopes.annual.or_else(|| {
                    let span = discussion(&doc.text, scopes.annual_referral.as_deref()?, false)?;
                    let offset = span.as_ptr() as usize - doc.text.as_ptr() as usize;
                    Some((offset, offset + span.len()))
                })
            };
            match named::annual(document, sentence, ex, scope) {
                Ok(span) => {
                    let next = span.next.unwrap_or("not established");
                    if let Some(outside) = span.outside {
                        note(
                            result,
                            name,
                            format!(
                                "not followed: market-risk heading outside the candidate: {outside}"
                            ),
                        );
                    } else {
                        resolved(
                            result,
                            name,
                            document,
                            span.text,
                            json!({"document":kind,"url":source,"part":span.title}),
                            None,
                        );
                    }
                    note(result, name, format!("candidate next heading: {next}"));
                }
                Err(reason) => note(result, name, format!("not followed: {reason}")),
            }
            continue;
        }
        let custom = if ex {
            appendix(name, sentence, &document.text)
        } else {
            None
        };
        let pages = range.map(|(a, b)| format!("pages {a}-{b}"));
        let part = located_part(name, sentence);
        let structural = (name == "item_8" && range.is_none())
            .then(|| statements(&document.text))
            .flatten();
        let appendix_pages = (name == "item_8" && range.is_none())
            .then(|| {
                financial_pages(document, sentence).or_else(|| {
                    let folio = item15_folio(document, sentence, structural?)?;
                    financial_pages(document, &folio)
                })
            })
            .flatten();
        let (body, part) = if let Some((body, where_)) = &appendix_pages {
            // Keep the conventional audit/index source label when both local
            // readings identify the same text, including end-page furniture.
            if let Some(s) = structural
                && !where_.contains(" and schedules ")
                && s.as_ptr().addr().abs_diff(body.as_ptr().addr()) < 650
                && (s.as_ptr().addr() + s.len()).abs_diff(body.as_ptr().addr() + body.len()) < 120
            {
                (Some(s), part.as_str())
            } else {
                (Some(*body), where_.as_str())
            }
        } else if let Some(span) = range {
            (
                printed(document, span),
                pages.as_deref().unwrap_or_default(),
            )
        } else if let Some(body) = custom.as_deref() {
            (Some(body), part.as_str())
        } else if name == "item_8" {
            (structural, part.as_str())
        } else if name == "item_7" {
            (discussion(&document.text, sentence, ex), part.as_str())
        } else {
            continue;
        };
        let Some(body) = body else { continue };
        let body = if name == "item_1a" && range.is_some() {
            re!(r"(?im)^risk factors[ \t]*$")
                .find(body)
                .filter(|m| m.start() < 8000)
                .map_or(body, |m| &body[m.start()..])
        } else {
            body
        };
        resolved(
            result,
            name,
            document,
            body,
            json!({"document":kind,"url":source,"part":part}),
            None,
        );
    }
}

pub fn follow_quarter(doc: &Document, meta: &V, scope: Option<(usize, usize)>, result: &mut V) {
    for name in ["part2_item1", "part1_item3"] {
        let sentence = s(&result["section_pointers"][name]);
        if sentence.is_empty() {
            continue;
        }
        match named::quarter(doc, sentence, scope) {
            Ok((body, part, fallback)) => resolved(
                result,
                name,
                doc,
                body,
                json!({"document":"10-Q","url":meta["filing_url"],"part":part}),
                fallback,
            ),
            Err(reason) => note(result, name, format!("not followed: {reason}")),
        }
    }
}
fn note(result: &mut V, name: &str, text: impl Into<V>) {
    if let Some(notes) = result["section_status"][name]["notes"].as_array_mut() {
        notes.push(text.into());
    }
}
fn resolved(
    result: &mut V,
    name: &str,
    doc: &Document,
    body: &str,
    source: V,
    fallback: Option<&str>,
) {
    let mut body = pages::Furniture::new(doc).clean(body);
    if matches!(name, "part1_item3" | "part2_item1")
        || name == "item_7a" && !s(&source["part"]).starts_with("pages ")
    {
        body.truncate(pages::trim_reference_tail(&body).len());
    }
    if sections::short_annual_item(name, &body) {
        return;
    }
    result["section_status"][name] = json!({"state":"ok","method":"reference","confidence":0.85,"chars":body.chars().count(),"notes":["original cross-reference retained in section_pointers"],"source":source});
    if let Some(reason) = fallback {
        note(result, name, reason);
    }
    result["sections"][name] = body.into();
    if let Some(unavailable) = result["section_unavailable"].as_object_mut() {
        unavailable.remove(name);
    }
    result["meta"]["section_methods"][name] = "reference".into();
    result["meta"]["section_count"] =
        (result["meta"]["section_count"].as_u64().unwrap_or_default() + 1).into();
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn printed_pages_have_a_leading_offset() {
        let mut d = Document::default();
        for i in 21..30 {
            d.text.push_str(&format!("Page body {i}\n{i}\n"));
            d.breaks.push(d.text.len());
        }
        assert_eq!(
            printed(&d, (23, 24)),
            Some("Page body 23\n23\nPage body 24\n24")
        );
        assert_eq!(
            page_range("Included on pages 23 through 24."),
            Some((23, 24))
        );
        assert!(printed(&d, (1, 8)).is_none());
    }
    #[test]
    fn numbered_exhibit_list_is_not_part_of_the_statements_reference() {
        let s = format!(
            "Report of Independent Registered Public Accounting Firm\nConsolidated Balance Sheets as of December 31, 2025 and 2024\n{}\nConsolidated Cash Flows Statements\n{}\nNotes to Consolidated Financial Statements\n{}\n(a)(3) EXHIBITS\nExhibit Number\nAnnual report",
            "Statement disclosure. ".repeat(170),
            "Cash flow disclosure. ".repeat(170),
            "Note disclosure. ".repeat(210)
        );
        let body = statements(&s).unwrap();
        assert!(body.trim_end().ends_with("Note disclosure."));
        assert!(!body.contains("Exhibit Number"));
        let without_caption=s.replace("(a)(3) EXHIBITS\nExhibit Number\nAnnual report", "Certain of the following documents are filed herewith.\n2.1\nAgreement incorporated by reference\n3.1\nArticles incorporated by reference\n3.2\nBy-laws incorporated by reference");
        assert!(
            statements(&without_caption)
                .unwrap()
                .trim_end()
                .ends_with("Note disclosure.")
        );
    }
    #[test]
    fn printed_financial_folios_include_the_indexed_schedule() {
        let mut d = Document::default();
        for (page, tag) in [
            (
                "Index to consolidated financial statements and schedules\nConsolidated balance sheets\nF-2\nNotes to consolidated financial statements\nF-3\nSchedule I\nS-1",
                "F-1",
            ),
            ("Consolidated statements of cash flows", "F-2"),
            ("Notes to consolidated financial statements", "F-3"),
            ("Schedule I — First page", "S-1"),
            ("Schedule I — Last page", "S-2"),
        ] {
            d.text.push_str(&format!(
                "{page}\n{}\n{tag}\n",
                "Filed narrative. ".repeat(270)
            ));
            d.breaks.push(d.text.len());
        }
        d.text.push_str("Signatures\n");
        let (text, part) =
            financial_pages(&d, "Set forth beginning on page F-1 of this report.").unwrap();
        assert!(text.contains("Schedule I — Last page"));
        assert!(!text.contains("Signatures"));
        assert_eq!(
            part,
            "printed pages F-1 through F-3 and schedules S-1 through S-2"
        );
        let (limited, _) = financial_pages(&d, "Set forth on pages F-1 through F-3.").unwrap();
        assert!(!limited.contains("Schedule I — First page"));
    }
    #[test]
    fn reject_index_alone() {
        assert!(statements("Consolidated Balance Sheets\nConsolidated Statements of Cash Flows\nNotes to Consolidated Financial Statements\n").is_none())
    }
}
