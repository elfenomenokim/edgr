//! Match item numbers together with their titles. Repeated page headers are not boundaries.
use crate::*;
use html::Document;
use std::collections::HashMap;
mod quarter;
mod toc;

const K: &[&str] = &["item_1", "item_1a", "item_7", "item_7a", "item_8"];
const Q: &[&str] = &[
    "part1_item1",
    "part1_item2",
    "part1_item3",
    "part1_item4",
    "part2_item1",
    "part2_item1a",
    "part2_item2",
    "part2_item3",
    "part2_item4",
    "part2_item5",
    "part2_item6",
];
const F: &[&str] = &[
    "item_3", "item_4", "item_5", "item_8", "item_11", "item_18", "item_3d",
];
struct Cut {
    body: String,
    method: &'static str,
    pages: Option<String>,
    note: &'static str,
    check: Option<&'static str>,
    span: Option<(usize, usize)>,
    compared: Option<(usize, usize)>,
}
type Cuts = HashMap<String, Cut>;
fn add(out: &mut Cuts, key: &str, body: &str, method: &'static str, note: &'static str) {
    if !body.trim().is_empty() {
        out.insert(
            key.to_owned(),
            Cut {
                body: body.trim().to_owned(),
                method,
                pages: None,
                note,
                check: None,
                span: None,
                compared: None,
            },
        );
    }
}
pub(crate) fn title(form: &str, num: &str, t: &str) -> Option<String> {
    let text = t.to_lowercase();
    let t = text.as_str();
    let mda=re!(r"^(?:[\w'’&.,]+\s+){0,6}management\s*['’´]?\s*s?\s+(?:narrative\s+)?(?:financial\s+)?discussion").is_match(t);
    let risk = t.starts_with("quantitative") || t.starts_with("qualitative");
    if form == "10-Q" {
        let key=match num{
 "1" if t.starts_with("legal")=>4,"1a" if t.starts_with("risk")=>5,
 "1" if re!(r"^(?:[\w’'&.]+\s+){0,6}financial\s+(?:statements|information)").is_match(t)=>0,
 "2" if mda=>1,"3" if risk=>2,"4" if t.starts_with("controls")=>3,
 "2" if re!(r"^(?:.{0,32}unregistered|.{0,35}purchases? of|share repurchase|changes in securities|issuer purchases)").is_match(t)=>6,
 "3" if t.starts_with("default")=>7,"4" if t.starts_with("mine safety")||t.starts_with("submission of matters")=>8,
 "5" if t.starts_with("other information") || t.starts_with("other items")=>9,"6" if t.starts_with("exhibit")=>10,_=>return None};
        return Some(Q[key].into());
    }
    let yes = if form == "20-F" {
        match num {
            "3" => t.starts_with("key information"),
            "4" => t.starts_with("information on") || t.starts_with("information about"),
            "4a" => t.starts_with("unresolved"),
            "5" => t.starts_with("operating"),
            "6" => t.starts_with("directors"),
            "8" => t.starts_with("financial information") || t.starts_with("financial statements"),
            "9" => t.starts_with("the offer"),
            "11" => risk,
            "12" | "12d" => t.starts_with("description"),
            "18" => t.starts_with("financial statements"),
            "19" => t.starts_with("exhibits"),
            _ => false,
        }
    } else {
        match num {
            "1" => re!(r"^(?:description of )?(?:our )?business\b").is_match(t),
            "1a" => t.starts_with("risk factors"),
            "1b" => t.starts_with("unresolved"),
            "1c" => t.starts_with("cyber"),
            "2" => t.starts_with("propert") || t.starts_with("description of propert"),
            "3" => t.starts_with("legal"),
            "4" => t.starts_with("mine safety"),
            "5" => t.starts_with("market for"),
            "6" => t.starts_with("reserved") || t.starts_with("selected"),
            "7" => mda,
            "7a" => risk,
            "8" | "8a" | "8b" => re!(r"^(?:[\w’'&.]+\s+){0,4}financial statements").is_match(t),
            "9" => t.starts_with("changes in"),
            "9a" => t.starts_with("controls"),
            "9b" => t.starts_with("other information"),
            "9c" => t.starts_with("disclosure"),
            "10" => t.starts_with("director"),
            "11" => t.starts_with("executive compensation"),
            "12" => t.starts_with("security ownership"),
            "13" => t.starts_with("certain relationships"),
            "14" => t.starts_with("principal account"),
            "15" => t.starts_with("exhibit"),
            "16" => t.starts_with("form 10-k summary"),
            _ => false,
        }
    };
    yes.then(|| format!("item_{num}"))
}
fn head(form: &str, text: &str) -> Option<String> {
    let first = text.lines().next()?;
    // A cross-part citation can wrap to the start of a block and looks like
    // a caption until its second item. Real combined captions stay in one part.
    if re!(r"(?i)\bitem\s+\d{1,2}[a-d]?\b[^\n]{1,220}\b(?:and|as well as|;|,)[ \t]+part\s+[ivx]+[ \t,.:–—-]+item\s+\d{1,2}[a-d]?\b").is_match(first) {
        return None;
    }
    let c=re!(r"(?i)^(?:part\s+[iv]+[\s.,:—–-]*)?items?\s*(\d{1,2})(?:\s*\(([a-d])\)|\.?([a-d])\b)?(?:\s*\.?\s*(?:,|and|&)\s*(?:items?\s*)?\d{1,2}[a-c]?\b)*[\s.:;|—–\-\[\(]*").captures(text)?;
    let n = format!(
        "{}{}",
        &c[1],
        c.get(2).or_else(|| c.get(3)).map_or("", |m| m.as_str())
    )
    .to_lowercase();
    let rest = &text[c[0].len()..];
    let mut lines = rest.lines();
    let mut t = lines.next()?;
    // Some filings put the registrant banner on the numbered line and the
    // actual MD&A caption on the immediately following line.
    if form == "10-K" && n == "7"
        && re!(r"(?i)^[\w .,&’'-]{3,115}\b(?:corporation|company|inc\.?|group|holdings)\b.*\band subsidiaries\s*$").is_match(t)
    {
        t = lines.next()?;
    }
    if re!(r"(?i)^(?:risk factors|business|financial statements)\s+for (?:a |more |further |additional )").is_match(t){return None}
    let combined = form == "10-K"
        && n == "1"
        && re!(r"(?i)^business and (?:item\s*2[. \t]*)?properties[. \t]*$").is_match(t);
    if !combined && re!(r#"(?i)(?:factors|proceedings|business|risk|operations|supplementary data)(?:["”’)]| (?:of|in|to|and|under) (?:this|our|part|item)\b)"#).is_match(t){return None}
    title(form, &n, t)
}
pub fn trim(mut t: &str) -> &str {
    t = t.trim();
    while let Some((prefix, last)) = t.rsplit_once('\n') {
        if !re!(r"(?i)^(?:(?:financial )?table of contents|part[s]? [ivx]+(?: and [ivx]+)?(?:.{0,4}(?:financial|other) information)?[.\s]*|other information|[a-z]?-?\d{1,3}|(?:.{0,40}\|\s*)?(?:q\d\s+)?20\d\d form 10-[kq]\s*\|?\s*\d+|item \d+[a-c]?|.{1,30}\| 20\d\d form 10-[kq]|[a-z .&]+ \d{1,3})$").is_match(last.trim()){break}
        t = prefix.trim_end()
    }
    t
}
pub fn short_annual_item(name: &str, t: &str) -> bool {
    matches!(name, "item_1" | "item_1a" | "item_7" | "item_8")
        && t.chars().filter(|c| !c.is_whitespace()).take(500).count() < 500
}

fn pointer(t: &str) -> bool {
    if t.len() > 1800 {
        return false;
    }
    let body = if re!(r"(?i)^(?:part [iv]+.{0,4})?item").is_match(t) {
        t.split_once('\n').map_or(t, |(_, r)| r)
    } else {
        t
    };
    if re!(r"(?i)\bno (?:other )?(?:material|significant) (?:change|development)|\bnot (?:changed? |differ(?:ed)? )?material|\bnot (?:been|had) any material|\bhave not (?:materially )?changed|\bnot applicable\b").is_match(body)||!re!(r#"(?i)\bitem\s+\d|\bannual report\b|\bnotes?\b|\bpages?\b|\bsection\b|\bpart\s+[iv]+\b|\bexhibit\b|financial statements|management.s discussion|[“"]"#).is_match(body){return false}
    let len = body.chars().count();
    if len <= 1200
        && re!(r"(?i)\bare presented (?:following item \d+|in this annual report.{0,55}beginning on page)\b|\blisted in the (?:accompanying )?index to (?:consolidated )?financial statements[^.]{0,140}\bare filed as part of (?:this|the) report\b|\b(?:financial statements|supplementary data)[^.]{0,150}\b(?:pages?\s+[a-z]\s*-\s*\d{1,3})\b").is_match(body)
    {
        return true;
    }
    (len<=1200&&re!(r"(?i)incorporated\s+(?:\w+\s+){0,3}by\s+reference|\b(?:filed|included|listed)\b[^.]{0,80}\bItem\s+15\b").is_match(body))||
 (len<=600&&re!(r"(?i)\brefer(?:ence is made)?\s+to\b|\bsee\b|\bset forth (?:in|under|on)\b|\bfollows? the signature page\b|\b(?:appears?|included|contained|presented|found|discussed|described|provided|reported)\s+(?:beginning on|on|in|at|under|elsewhere|herein)\b").is_match(body))
}
// Distinguish an index from numeric financial tables: an index has short
// caption/folio pairs and no sustained prose, decimal amounts or table rows.
pub(crate) fn contents_list(body: &str) -> bool {
    if body.len() > 14_000 {
        return false;
    }
    let folio = re!(r"(?i)^(?:[a-z][-–] *)?\d{1,3}(?:\s*[-–—]\s*\d{1,3})?$|^[ivx]{1,8}$");
    let listed = re!(
        r"(?i)^(?:[^\t]{2,145}(?:\t+|\s{2,}|[.·]{2,})|[^\n]{4,110}\s+)\d{1,3}(?:\s*[-–—]\s*\d{1,3})?$"
    );
    let mut n = 0;
    let mut pages = 0;
    let mut prose = 0;
    for line in body.lines().map(str::trim).filter(|s| !s.is_empty()) {
        n += 1;
        if folio.is_match(line) || listed.is_match(line) {
            pages += 1;
        }
        if line.len() > 165 || re!(r"\d[,\.]\d|\$|\d%|\t[^\t]*\t").is_match(line) {
            prose += 1;
        }
    }
    n >= 6 && pages >= 3 && pages * 3 >= n && prose * 5 < n
}

fn quarterly_nil(body: &str) -> bool {
    let text = body.split_once('\n').map_or(body, |(_, s)| s).trim();
    matches!(text.trim_end_matches('.').to_ascii_lowercase().as_str(), "none"|"not applicable") || re!(r"(?is)^there (?:were|was|are|is) no (?:changes|events|matters|information|disclosures) (?:required to be reported|to report) (?:under|in) item \d[a-c]?\b[^.;]{0,130}\.?$").is_match(text)
}

fn bare_item(s: &str) -> bool {
    re!(r"(?i)^items?\s*\d{1,2}(?:\.?[a-d])?(?:\s+and\s+\d{1,2})?[.:]?\s*$").is_match(s)
}
fn unfinished(s: &str) -> bool {
    re!(r"(?i)\b(?:see|refer to|as (?:described|discussed|set forth) in|incorporated by|pursuant to|as required by)[\s,;]*$").is_match(s.trim_end())
}

fn headings(doc: &Document, form: &str, has_index: bool) -> Vec<(usize, String)> {
    let t = &doc.text;
    let stop = if !has_index {
        t.len()
    } else {
        re!(r"(?i)form\s+10-[kq]\s+cross[- ]?reference\s+index")
            .find_iter(t)
            .last()
            .map_or(t.len(), |m| m.start())
    };
    let mut heads: Vec<(usize, String)> = vec![];
    let targets: std::collections::HashSet<_> = doc
        .links
        .iter()
        .filter_map(|(a, _, id)| doc.ids.get(id).copied().filter(|b| b > a))
        .collect();
    let mut forward_links: Vec<_> = doc
        .links
        .iter()
        .filter_map(|(a, b, id)| doc.ids.get(id).filter(|&&dest| dest > *b).map(|_| (*a, *b)))
        .collect();
    forward_links.sort_unstable();
    let mut pos = 0;
    for line in t[..stop].split_inclusive('\n') {
        let at = pos;
        pos += line.len();
        let line = line.trim();
        if re!(r"(?i)^signatures?[.:]?$").is_match(line) && at > t.len() / 2 {
            heads.push((at, "end".into()));
            continue;
        }
        if !line
            .get(..line.floor_char_boundary(30.min(line.len())))
            .unwrap_or_default()
            .to_ascii_lowercase()
            .contains("item")
        {
            continue;
        }
        let sample = &t[at..t.floor_char_boundary((at + 500).min(t.len()))];
        let Some(name) = head(form, sample) else {
            continue;
        };
        if t[..at].trim_end().ends_with(['—', '–', '-', '“'])
            && (line.ends_with(['”', '"']) || t[..at].trim_end().ends_with("\"—"))
        {
            continue;
        }
        let mut lines = sample.lines();
        let first = lines.next().unwrap_or_default();
        let is_bare = bare_item(first);
        let mut next = lines.next().unwrap_or_default();
        let mut title_end = at + first.len();
        if is_bare {
            title_end += next.len() + 1;
            next = lines.next().unwrap_or_default();
        }
        let linked = targets.contains(&at);
        let marker = doc
            .headings
            .binary_search_by_key(&at, |h| h.start)
            .ok()
            .map(|i| doc.headings[i].rank);
        let marked = marker.is_some();
        let structural = linked && marked || matches!(marker, Some(html::HeadingRank::Html(_)));
        let idx = forward_links.partition_point(|&(a, _)| a < at);
        let forward_link = forward_links.get(idx).is_some_and(|&(a, _)| a < title_end)
            || idx
                .checked_sub(1)
                .is_some_and(|prior| forward_links[prior].1 > at);
        // An internal link used as a sentence continuation or a contents
        // entry is not a heading, even when it is at the start of a line.
        if (forward_link && !(linked && marked))
            || (!structural
                && unfinished(t[..at].trim_end().lines().next_back().unwrap_or_default()))
        {
            continue;
        }
        let listed = re!(r"(?i)^(?:pages?\s*)?(?:[A-Z]-?)?\d{1,3}(?:\s*[-–,]\s*\d{1,3})*$")
            .is_match(next.trim())
            || !is_bare && re!(r"(?i)[A-Za-z\]]\s+\d{1,3}\s*$").is_match(line);
        if listed && !linked && at < 18000.min(t.len() / 3) {
            continue;
        }
        if sample
            .to_ascii_lowercase()
            .starts_with("items 1, 2, 3 and 4")
        {
            continue;
        }
        // A contents list can expand a single item into rows naming all its statements.
        if !linked
            && at < 18000.min(t.len() / 3)
            && re!(r"(?m)^\s*(?:[A-Z]-)?\d{1,3}\s*$")
                .find_iter(sample)
                .take(3)
                .count()
                >= 3
        {
            continue;
        }
        if let Some((a, k)) = heads.last_mut()
            && k == &name
        {
            if linked && !targets.contains(a) && *a < 18000 && at - *a < 16000 {
                *a = at
            }
            continue;
        }
        heads.push((at, name));
    }
    heads
}
// A reference may only search a reliably delimited filed item. The next
// heading (not the end of a guessed excerpt) also bounds the final caption.
pub fn reference_scope(doc: &Document, form: &str, item: &str) -> Option<(usize, usize)> {
    let heads = headings(doc, form, false);
    let mut candidates = heads.windows(2).filter_map(|w| {
        let [(a, first), (b, next)] = w else {
            return None;
        };
        let expected_next = match item {
            "item_7" => matches!(next.as_str(), "item_7a" | "item_8" | "item_8a"),
            "part1_item1" => next.starts_with("part1_item") && next != item,
            _ => false,
        };
        (first == item && expected_next && b - a > 1000).then_some((*a, *b))
    });
    if let Some(one) = candidates.next() {
        return candidates.next().is_none().then_some(one);
    }
    if form == "10-Q" && item == "part1_item1" {
        let [Some(a), Some(b)] = quarter::unique_linked_pair(doc) else {
            return None;
        };
        let end = heads
            .iter()
            .map(|h| h.0)
            .chain([b])
            .filter(|&z| z > a)
            .min()?;
        return (b > a && end - a > 2000).then_some((a, end));
    }
    None
}

// Some banks print unnumbered titles and put the item number in its own
// contents column. Require an ordered run of exact titles in the body.
fn contents_headings(text: &str) -> Vec<(usize, String)> {
    let mut heads = vec![];
    let probe = &text[..text.floor_char_boundary(16000.min(text.len()))];
    if !re!(r"(?i)table of contents\s+part\s+item\s+page").is_match(probe) {
        return heads;
    }
    let row = re!(r"(?im)^([^\n]{3,145})\n(?:[IV]+\t)?(1|1A|1C|7|7A|8|9)\n\d{1,3}\s*$");
    let mut floor = probe.len();
    for c in row.captures_iter(probe) {
        let title = c[1].trim();
        let Some(at) = text[floor..].find(&format!("\n{title}\n")) else {
            continue;
        };
        floor += at + 1;
        heads.push((floor, format!("item_{}", c[2].to_lowercase())));
    }
    if heads.len() < 5 {
        heads.clear()
    }
    heads
}
fn sections(doc: &Document, form: &str) -> Cuts {
    let t = &doc.text;
    let q = form == "10-Q";
    let indexed = pages::index(doc, q);
    let heads = headings(doc, form, !indexed.is_empty());
    let mut out = Cuts::new();
    let mut bounds = HashMap::new();
    for (i, w) in heads.windows(2).enumerate() {
        let (a, key) = &w[0];
        let (b, next) = &w[1];
        if key == "end" || (!q && next == "end") || (*b - *a < 12) {
            continue;
        }
        if q && next == "end" && key != "part2_item6" {
            continue;
        }
        let mut text = trim(&t[*a..*b]);
        if matches!(key.as_str(),"item_7"|"item_7a")
            && let Some(cut)=re!(r"(?im)^(?:management.s (?:annual )?report on internal control|report of independent registered public accounting firm)")
              .find_iter(text).find(|m| m.start()>0 && (key=="item_7a"||m.start()>text.len()/2))
        {
            text=text[..cut.start()].trim_end()
        }
        if out.get(key).is_some_and(|old| old.body.len() >= text.len()) {
            continue;
        }
        if key == "item_1" && !heads.iter().any(|(_, n)| n == "item_1a") && next != "item_1a" {
            continue;
        }
        add(
            &mut out,
            key,
            text,
            "heading_scan",
            "from the item heading to the next heading",
        );
        if let Some(cut) = out.get_mut(key) {
            cut.span = Some((*a, *b));
            cut.check = early_cut(doc, q, &heads[i..]);
        }
        bounds.insert(key.as_str(), (*a, *b));
    }
    if form == "10-K" {
        annual_appendix(doc, &bounds, &mut out);
        combined_market(
            &mut out,
            "item_7",
            "item_7a",
            re!(r"(?i)^items?\s*7[. \t]+and\s+7a\b"),
        );
        if !out.contains_key("item_8") {
            split_statements(t, &heads, &mut out);
        }
        // A combined report may put Item 7A's short cross-reference between
        // the Item 7 introduction and the substantive discussion.
        if let Some(risk) = out.get("item_7a")
            && let Some(at) =
                re!(r"(?im)^combined management.s discussion and analysis[ \t]*$").find(&risk.body)
            && at.start() < 1200
            && pointer(&risk.body[..at.start()])
            && let Some(intro) = out.get("item_7").filter(|c| c.body.len() < 4000)
        {
            let body = format!("{}\n{}", intro.body, &risk.body[at.start()..]);
            let reference = risk.body[..at.start()].to_owned();
            add(
                &mut out,
                "item_7",
                &body,
                "heading_scan",
                "combined discussion continues after the short Item 7A cross-reference",
            );
            add(
                &mut out,
                "item_7a",
                &reference,
                "heading_scan",
                "cross-reference before combined discussion",
            );
        }
    }
    if q {
        quarter::seed(doc, &heads, &mut out);
        combined_market(
            &mut out,
            "part1_item2",
            "part1_item3",
            re!(r"(?i)^items?\s*2[. \t]+and\s+3\b"),
        );
    }
    if form == "20-F"
        && let Some(c) = out.get("item_3")
        && let Some(r) = re!(
            r"(?im)^(?:(?:item\s*)?3[.]\s*(?:d\.?|1)\s*[-–—.:]?\s*|d[.]?\s*)?risk factors[ \t]*$"
        )
        .find(&c.body)
    {
        let body = c.body[r.start()..].to_owned();
        add(
            &mut out,
            "item_3d",
            &body,
            "heading_scan",
            "risk factors within Item 3",
        )
    }
    apply_indexed(indexed, q, &mut out);
    if matches!(form, "10-K" | "10-Q") {
        reconcile_toc(doc, form, &mut out);
    }
    if q {
        quarter::repair(doc, &heads, &mut out);
    }
    out
}

fn reconcile_toc(doc: &Document, form: &str, out: &mut Cuts) {
    let mut linked = toc::spans(doc, form);
    if form == "10-K" {
        let printed = contents_headings(&doc.text);
        for w in printed.windows(2) {
            let [(start, key), (end, _)] = w else {
                continue;
            };
            if end > start {
                let span = toc::Span {
                    start: *start,
                    end: *end,
                    own: false,
                };
                linked
                    .entry(key.clone())
                    .and_modify(|found| {
                        if found.start == span.start && span.end < found.end {
                            found.end = span.end;
                        }
                    })
                    .or_insert(span);
            }
        }
    }
    let close = |a: usize, b: usize| {
        let (lo, hi) = (a.min(b), a.max(b));
        hi - lo <= 550 && doc.text[lo..hi].lines().take(5).count() <= 4
    };
    for (key, toc) in linked {
        let body = trim(&doc.text[toc.start..toc.end]);
        if body.lines().nth(1).is_none()
            || matches!(key.as_str(), "part1_item1" | "part1_item2") && contents_list(body)
        {
            continue;
        }
        let chosen = || Cut {
            body: body.to_owned(),
            method: "toc",
            pages: None,
            note: "from the contents target to the next verified item",
            check: None,
            span: Some((toc.start, toc.end)),
            compared: None,
        };
        let Some(scan) = out.get_mut(&key) else {
            out.insert(key, chosen());
            continue;
        };
        let scan_span = scan
            .span
            .or_else(|| doc.text.find(&scan.body).map(|a| (a, a + scan.body.len())));
        // A verified link to prefatory material includes more than the title
        // reached by snapping a second (page-level) anchor forward.
        if scan.note == "contents link includes prefatory material"
            && scan_span.is_some_and(|(a, b)| a < toc.start && close(b, toc.end))
        {
            continue;
        }
        let agrees = scan_span.is_some_and(|(a, b)| close(a, toc.start) && close(b, toc.end))
            || scan.body == body;
        if agrees {
            if scan.method != "toc" {
                scan.method = "both";
                scan.note = "contents and heading boundaries agree";
            }
            continue;
        }
        // A physical printed-page index or a separately bounded appendix
        // can disprove a link that only leads to the item's referral stub.
        let points_toc = pointer(body);
        if (points_toc || body.len() < 1800 && scan.body.len() > 5000)
            && !pointer(&scan.body)
            && matches!(scan.method, "page_index" | "financial_section")
        {
            continue;
        }
        let headed = scan_span.is_some_and(|(a, b)| {
            let start = &doc.text[a..doc.text.floor_char_boundary((a + 500).min(doc.text.len()))];
            head(form, start).as_deref() == Some(key.as_str())
                && b <= doc.text.len()
                && scan.check.is_none()
                && !unfinished(scan.body.lines().next_back().unwrap_or_default())
        });
        if !toc.own && headed {
            continue;
        }
        let real_toc = toc.own;
        if headed
            && let Some((a, b)) = scan_span
            && close(b, toc.end)
            && a > toc.start
        {
            let lead = &doc.text[toc.start..a];
            if lead.len()<2200
                && re!(r"(?im)^\s*(?:table of contents|index to (?:condensed )?(?:consolidated )?financial statements)\b").is_match(lead)
                && lead.lines().all(|line| line.len()<170)
            {
                continue;
            }
        }
        if real_toc && !headed && scan.method != "page_index" {
            *scan = chosen();
            continue;
        }
        if scan.method == "toc" && real_toc {
            *scan = chosen();
            continue;
        }
        if scan.method == "page_index" {
            continue;
        }
        let reported = (body.chars().count(), scan.body.chars().count());
        scan.check = Some("contents and heading boundaries disagree; neither pair is decisive");
        scan.compared = Some(reported);
    }
}

fn combined_market(out: &mut Cuts, mdna: &str, risk: &str, title: &regex::Regex) {
    if out.contains_key(risk) {
        return;
    }
    if let Some(mda) = out.get(mdna)
        && title.is_match(&mda.body)
        && re!(
            r"(?is)management.s discussion.{0,180}(?:quantitative|qualitative).{0,70}market risk"
        )
        .is_match(&mda.body[..mda.body.floor_char_boundary(400.min(mda.body.len()))])
    {
        let body = mda.body.clone();
        add(
            out,
            risk,
            &body,
            "heading_scan",
            "the filed combined heading assigns this body to both items",
        );
    }
}

fn early_cut(doc: &Document, quarter: bool, heads: &[(usize, String)]) -> Option<&'static str> {
    let [(a, first), (b, next), rest @ ..] = heads else {
        return None;
    };
    let rank = |name: &str| -> Option<usize> {
        if quarter {
            return Q.iter().position(|&k| k == name);
        }
        let n = name.strip_prefix("item_")?;
        let end = n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len());
        Some(
            n[..end].parse::<usize>().ok()? * 10
                + n[end..]
                    .bytes()
                    .next()
                    .map_or(0, |b| usize::from(b.saturating_sub(b'a').saturating_add(1))),
        )
    };
    let low = rank(first)?;
    let high = rank(next)?;
    let strong = |p| doc.headings.binary_search_by_key(&p, |h| h.start).is_ok();
    if strong(*b) {
        return None;
    }
    rest.iter()
        .find(|(at, k)| rank(k).is_some_and(|r| low < r && r <= high) && strong(*at))
        .filter(|(end, _)| (*end - *a) / 3 > *b - *a)
        .map(|_| "cut ends far before the next verified item heading")
}

fn shared_part2_page<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut headings = Vec::new();
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        let end = text.floor_char_boundary((start + 500).min(text.len()));
        if let Some(name) = head("10-Q", &text[start..end])
            && name.starts_with("part2_item")
        {
            headings.push((start, name));
        }
    }
    if headings.len() < 2 {
        return None;
    }
    let mut found = headings
        .iter()
        .enumerate()
        .filter(|(_, (_, name))| name == key);
    let (i, (start, _)) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let body = trim(&text[*start..headings.get(i + 1).map_or(text.len(), |(end, _)| *end)]);
    body.lines().nth(1).is_some().then_some(body)
}

fn apply_indexed(indexed: HashMap<String, (String, String)>, q: bool, out: &mut Cuts) {
    let mut part2_pages = HashMap::new();
    if q {
        for (key, (_, pages)) in &indexed {
            if key.starts_with("part2_item") {
                *part2_pages.entry(pages.clone()).or_insert(0) += 1;
            }
        }
    }
    for (key, (mut body, pages)) in indexed {
        // Several short Part II items can cite the same page. Split it on
        // the printed headings or leave an independently bounded cut alone.
        let shared =
            key.starts_with("part2_item") && part2_pages.get(&pages).is_some_and(|&n| n > 1);
        if shared {
            let Some(span) = shared_part2_page(&body, &key) else {
                continue;
            };
            body = span.to_owned();
        }
        if key == "item_1a" {
            if let Some(r) = re!(r"(?im)^risk factors[ \t]*\n").find(&body) {
                body = body[r.end()..].to_owned()
            }
            if let Some(r) = re!(r"(?im)^legal proceedings[.:]").find(&body) {
                body.truncate(r.start())
            }
        }
        out.insert(
            key,
            Cut {
                body,
                method: "page_index",
                note: if shared {
                    "item heading within pages cited in the filing's cross-reference index"
                } else {
                    "pages cited in the filing's cross-reference index"
                },
                pages: Some(pages),
                check: None,
                span: None,
                compared: None,
            },
        );
    }
}

// Some joint filings number the two registrants' statements separately. Use
// the filed headings (including the names) and require both sets, not a TOC hit.
fn split_statements(t: &str, heads: &[(usize, String)], out: &mut Cuts) {
    let titled = re!(
        r"(?i)^item\s*8\s*[ab][. :]+(?:consolidated )?financial statements and supplement(?:ary|al) data (?:of|for) (\S.+)$"
    );
    let audit = re!(r"(?im)^report of independent registered public accounting firm\b");
    let mut pairs = heads.windows(3).filter_map(|w| {
        let [(a, first), (b, second), (end, next)] = w else {
            return None;
        };
        if first != "item_8a" || second != "item_8b" || !next.starts_with("item_9") {
            return None;
        }
        let [one, two] = [&t[*a..*b], &t[*b..*end]];
        let name = |s: &str| {
            titled
                .captures(s.lines().next()?.trim())?
                .get(1)
                .map(|m| m.as_str().to_ascii_lowercase())
        };
        (name(one)? != name(two)?
            && [one, two]
                .iter()
                .all(|body| !short_annual_item("item_8", body) && audit.is_match(body)))
        .then_some(trim(&t[*a..*end]))
    });
    if let Some(body) = pairs.next()
        && pairs.next().is_none()
    {
        add(
            out,
            "item_8",
            body,
            "heading_scan",
            "combined Items 8A and 8B; registrants named in the filed headings",
        );
    }
}

fn annual_appendix(d: &Document, bounds: &HashMap<&str, (usize, usize)>, out: &mut Cuts) {
    let t = &d.text;
    for key in ["item_1", "item_7"] {
        if let Some(&(a, b)) = bounds.get(key) {
            for (x, y, id) in &d.links {
                if *x >= a {
                    break;
                }
                let Some(&z) = d.ids.get(id) else { continue };
                if z >= a || z <= *y {
                    continue;
                }
                let Some(link) = t.get(*x..*y) else { continue };
                let Some(prefix) = t.get(z..a) else { continue };
                if (key == "item_1"
                    && re!(r"(?i)^(?:(?:special note regarding|note (?:about|regarding|on)|cautionary statement (?:regarding|concerning|about)) forward[- ]looking statements\b|the private securities litigation reform act of 1995 provides (?:a|the) safe harbor for forward[- ]looking statements\b)").is_match(prefix.trim())
                    && link.trim().eq_ignore_ascii_case("business"))
                    || (key == "item_7"
                        && prefix.len() < 300
                        && re!(r"(?i)management.s discussion and analysis").is_match(prefix)
                        && re!(r"(?i)^management.s discussion and analysis").is_match(link.trim()))
                {
                    add(
                        out,
                        key,
                        trim(&t[z..b]),
                        "toc",
                        "contents link includes prefatory material",
                    );
                    break;
                }
            }
        }
    }
    let (Some(&(_, end)), Some(&(start, _))) = (bounds.get("item_7"), bounds.get("item_8")) else {
        return;
    };
    if end > start {
        return;
    }
    let appendix = &t[start..];
    if out.get("item_7").is_none_or(|c| c.body.len() > 2000) {
        return;
    }
    let Some(audit)=re!(r"(?im)^management.s (?:annual )?report on internal control over financial reporting[.\s]*\n").find_iter(appendix).find(|m|m.start()>40000&&!re!(r"^\s*\d{1,3}\s*\n").is_match(&appendix[m.end()..]))else{return};
    let pre = &appendix[..audit.start()];
    let Some(begin)=re!(r"(?im)^(?:financial\nthree-year summary of consolidated financial highlights|[^\n]{1,100}and subsidiary companies\nindex of annual reports|key financial results$|forward-looking statements$)").find_iter(pre).find(|m|!re!(r"^\s*\d{1,3}\s*\n").is_match(&pre[m.end()..])&&(m.start()>6500||m.as_str().to_lowercase().contains("index of annual reports")))else{return};
    let statements = &appendix[audit.start()..];
    let Some(finish)=re!(r"(?im)^(?:index to exhibits|exhibit index|signatures?|item 15\.\s+exhibit|item 9\.\s+changes in).*?$").find_iter(statements).find(|m|m.start()>30000)else{return};
    let reason = "separate financial section, split at the internal control report";
    add(
        out,
        "item_7",
        if begin
            .as_str()
            .to_lowercase()
            .contains("index of annual reports")
        {
            let body = &pre[begin.end()..];
            re!(r"(?im)^.{1,100}and subsidiary companies management.s discussion and analysis\b")
                .find(body)
                .map_or(&pre[begin.start()..], |m| &body[m.start()..])
        } else {
            &pre[begin.start()..]
        },
        "financial_section",
        reason,
    );
    let body = &statements[..finish.start()];
    add(
        out,
        "item_8",
        if finish
            .as_str()
            .to_lowercase()
            .starts_with("index to exhibit")
        {
            body
        } else {
            trim(body)
        },
        "financial_section",
        reason,
    );
}

#[derive(Default)]
pub struct ReferenceScopes {
    pub annual: Option<(usize, usize)>,
    pub annual_referral: Option<String>,
    pub quarter: Option<(usize, usize)>,
}

pub fn extract(
    doc: &Document,
    form: &str,
    wanted: &[String],
    ix: bool,
) -> Result<(V, ReferenceScopes)> {
    let base_form = crate::form::base_form(form);
    let base = match base_form.as_str() {
        "10-KT" => "10-K",
        "10-QT" => "10-Q",
        "20-FT" => "20-F",
        f => f,
    };
    let (names, required): (&[&str], &[&str]) = match base {
        "10-K" => (K, &["item_1", "item_1a", "item_7", "item_8"]),
        "10-Q" => (Q, &Q[..2]),
        "20-F" => (F, &["item_3", "item_5"]),
        "8-K" => (&["full"], &["full"]),
        "S-1" => (
            &["risk_factors", "use_of_proceeds"],
            &["risk_factors", "use_of_proceeds"],
        ),
        _ => bail!("unsupported form: {form}"),
    };
    let mut cuts = Cuts::new();
    if names == ["full"] {
        add(
            &mut cuts,
            "full",
            &doc.text,
            "whole_document",
            "primary document only",
        )
    } else if base == "S-1" {
        let marks:Vec<_>=re!(r"(?im)^(?:risk factors|use of proceeds|dividend policy|capitalization|dilution|special note regarding forward-looking statements|cautionary note regarding forward-looking statements|management.s discussion and analysis)[ \t]*$").find_iter(&doc.text).collect();
        for p in marks.windows(2) {
            if p[1].start() - p[0].start() > 300 {
                add(
                    &mut cuts,
                    &p[0].as_str().trim().to_lowercase().replace(' ', "_"),
                    &doc.text[p[0].start()..p[1].start()],
                    "heading_scan",
                    "heading pair",
                )
            }
        }
    } else {
        cuts = sections(doc, base)
    }
    let furniture = pages::Furniture::new(doc);
    for (name, c) in &mut cuts {
        if name != "full" {
            c.body = furniture.clean(&c.body)
        }
    }
    let verified = |name| {
        cuts.get(name)
            .filter(|c| c.check.is_none() && !pointer(&c.body))
            .and_then(|c| c.span)
    };
    let scopes = ReferenceScopes {
        annual: verified("item_7"),
        annual_referral: cuts
            .get("item_7")
            .filter(|c| pointer(&c.body))
            .map(|c| c.body.clone()),
        quarter: verified("part1_item1"),
    };
    Ok((
        assemble(doc, base, ix, names, required, wanted, &cuts)?,
        scopes,
    ))
}
fn assemble(
    doc: &Document,
    base: &str,
    ix: bool,
    names: &[&str],
    required: &[&str],
    wanted: &[String],
    cuts: &Cuts,
) -> Result<V> {
    let mut statuses = json!({});
    let mut text = json!({});
    let mut pointers = json!({});
    let mut unavailable = json!({});
    let mut warnings = vec![];
    let mut methods = json!({});
    let degraded = required.iter().any(|n| !cuts.contains_key(*n));
    let mut count = 0;

    for &name in names {
        let show = wanted.is_empty() || wanted.iter().any(|n| n.trim() == name);
        if let Some(c) = cuts.get(name) {
            let points = name != "part2_item6"
                && name != "full"
                && pointer(&c.body)
                && !(base == "10-Q" && quarterly_nil(&c.body));
            if !points {
                count += 1
            }
            methods[name] = c.method.into();
            if !show {
                continue;
            }
            let short = short_annual_item(name, &c.body);
            let last = c.body.lines().next_back().unwrap_or_default();
            let broken = matches!(
                name,
                "item_1" | "item_1a" | "item_7" | "part1_item2" | "part2_item1" | "part2_item1a"
            ) && (unfinished(last)
                || (last.len() >= 50
                    && re!(r"(?i)\b(?:and|or|of|in|to|the|for|from)\s*$").is_match(last)));
            let indexed_list = matches!(
                name,
                "item_1"
                    | "item_1a"
                    | "item_3d"
                    | "item_4"
                    | "item_5"
                    | "item_7"
                    | "item_8"
                    | "item_18"
                    | "part1_item1"
                    | "part1_item2"
            ) && contents_list(&c.body);
            let (state, confidence) = if points {
                ("pointer", 0.9)
            } else if short || broken || c.check.is_some() || indexed_list {
                ("check", 0.6)
            } else if c.pages.is_some() {
                ("ok", 0.85)
            } else {
                ("ok", 0.9)
            };
            let mut notes = vec![c.note.to_owned()];
            if state == "check" {
                if indexed_list {
                    notes.push(
                        "candidate contains an index of captions and folios, not filed narrative"
                            .into(),
                    );
                }
                if short {
                    notes.push(
                        "fewer than 500 non-whitespace characters; verify the extraction".into(),
                    );
                }
                if broken {
                    notes.push("section ends in an unfinished reference or sentence".into());
                }
                notes.extend(c.check.map(str::to_owned));
                if let Some((toc, scan)) = c.compared {
                    notes.push(format!(
                        "contents: {toc} characters; heading scan: {scan} characters"
                    ));
                }
            }
            statuses[name] = json!({"state":state,"method":c.method,"confidence":confidence,"chars":c.body.chars().count(),"notes":notes});
            if let Some(p) = &c.pages {
                statuses[name]["pages"] = p.clone().into()
            }
            if points {
                pointers[name] = c.body.clone().into();
                unavailable[name] = "pointer_to_other_text".into()
            } else {
                text[name] = c.body.clone().into()
            }
        } else {
            if required.contains(&name) {
                warnings.push(format!(
                    "Section '{name}' not extracted: no reliable boundaries"
                ))
            }
            if show {
                statuses[name] =
                    json!({"state":"missing","notes":["no reliable boundaries found"]});
                unavailable[name] = if degraded {
                    "unavailable_due_to_degraded_extraction"
                } else {
                    "section_not_extracted_or_absent"
                }
                .into()
            }
        }
    }
    for n in wanted {
        if !names.contains(&n.trim()) {
            unavailable[n] = "unsupported_section_name".into()
        }
    }
    if cuts.is_empty() && wanted.is_empty() {
        text["_whole_doc"] = doc.text.clone().into()
    }
    let parser = concat!("edgr-", env!("CARGO_PKG_VERSION"));
    Ok(
        json!({"sections":text,"section_status":statuses,"section_pointers":pointers,"section_unavailable":unavailable,"warnings":warnings,"meta":{"form_type":base,"is_ixbrl":ix,"section_count":count,"toc_entries":cuts.len(),"parser":parser,"status":if degraded{"degraded"}else{"ok"},"section_methods":methods},"section_parser":parser,"cache_scope":{"full_sections":true}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn body_beats_the_contents_and_an_inline_item_reference() {
        let doc = Document::parse_headed(&format!(
            "<p><a href='#business'>Items 1 and 2.</a></p><p>Business and Properties</p><p>K3</p><h2 id='business'>Item 1. Business and Item 2. Properties</h2><p>{} For further details, see</p><p><a href='#mda'>Item 7. Management's Discussion and Analysis</a>.</p><p>Body evidence after the link.</p><h2>Item 1A. Risk Factors</h2><p>Risk disclosure.</p><h2 id='mda'>Item 7. Management's Discussion and Analysis</h2><p>MD&A body.</p><h2>Item 8. Financial Statements</h2>",
            "Filed business narrative. ".repeat(75)
        ));
        let out = sections(&doc, "10-K");
        assert!(
            out["item_1"]
                .body
                .starts_with("Item 1. Business and Item 2. Properties")
        );
        assert!(
            out["item_1"]
                .body
                .ends_with("Body evidence after the link.")
        );
        assert!(out["item_7"].body.ends_with("MD&A body."));
    }
    #[test]
    fn distinguishes_cross_part_citations_contents_and_negative_answers() {
        let citation = "Part I, Item 1. Business - Business Overview and Business Strategy and Part II, Item 8. Note 16, Segment Information";
        assert!(head("10-K", citation).is_none());
        assert!(head("10-K", "Items 1 and 2. Business and Properties").is_some());
        assert!(contents_list(
            "Management’s Discussion and Analysis\n1\nConsolidated Income Statements\n26\nConsolidated Balance Sheets\n30\nNotes to Financial Statements\n34"
        ));
        assert!(quarterly_nil(
            "Item 3. Defaults Upon Senior Securities\nThere were no events required to be reported under Item 3 for the three months ended September 30, 2026."
        ));
        assert!(!quarterly_nil("Item 1. Legal Proceedings\nSee Note 9."));
    }
    #[test]
    fn bare_number_and_verified_unnumbered_contents_targets() {
        let d = Document::parse_headed(&format!(
            "<p>Part I</p><h2>Item 1</h2><h2>Business</h2><p>{}</p><h2>Item 1A. Risk Factors</h2><p>Risk.</p><h2>Item 1B. Unresolved Staff Comments</h2>",
            "Filed body. ".repeat(150)
        ));
        assert!(
            sections(&d, "10-K")["item_1"]
                .body
                .starts_with("Item 1\nBusiness")
        );
        let captions = [
            ("1", "Our Business"),
            ("1A", "Risk Factors"),
            ("7", "Management's Discussion and Analysis"),
            (
                "7A",
                "Quantitative and Qualitative Disclosures About Market Risk",
            ),
            ("8", "Financial Statements"),
            ("9A", "Controls and Procedures"),
        ];
        let mut src = String::new();
        let mut body = String::new();
        for (i, (num, title)) in captions.into_iter().enumerate() {
            src.push_str(&format!(
                "<p>Item {num}.</p><p><a href='#i{i}'>{title}</a></p>"
            ));
            body.push_str(&format!(
                "<h2 id='i{i}'>{title}</h2><p>{}</p>",
                "Literal filing narrative. ".repeat(90)
            ));
        }
        let doc = Document::parse_headed(&(src + &body));
        let out = sections(&doc, "10-K");
        for key in K {
            assert_eq!(out[*key].method, "toc");
        }
    }
    #[test]
    fn premature_boundaries_require_check_without_a_reference_reader() {
        let doc = Document::parse_headed(&format!(
            "<h2>Item 1. Business</h2><p>{} For further information, see</p><h2>Item 1A. Risk Factors</h2><p>{}</p><h2>Item 1B. Unresolved Staff Comments</h2>",
            "Business disclosure. ".repeat(90),
            "Risk paragraph. ".repeat(90)
        ));
        let (v, _) = extract(&doc, "10-K", &[], false).unwrap();
        assert_eq!(v["section_status"]["item_1"]["state"], "check");
        assert!(
            v["section_status"]["item_1"]["notes"]
                .to_string()
                .contains("unfinished")
        );
        let doc = Document::parse_headed(&format!(
            "<h2>Item 1. Business</h2><p>Disclosures.</p><p>Item 7. Management's Discussion and Analysis</p><p>{}</p><h2>Item 1A. Risk Factors</h2><p>Risk.</p>",
            "More disclosure. ".repeat(90)
        ));
        let heads = headings(&doc, "10-K", false);
        assert_eq!(
            early_cut(&doc, false, &heads),
            Some("cut ends far before the next verified item heading")
        );
    }
    #[test]
    fn item_one_preface_requires_the_filed_business_link() {
        let prefix = "Note About Forward-Looking Statements";
        let sample = |dest| {
            Document::parse(&format!(
                "<p><a href='#{dest}'>Business</a></p><h2 id='preface'>{prefix}</h2><p>Introductory disclosure.</p><h2 id='business'>Item 1. Business</h2><p>{}</p><h2>Item 1A. Risk Factors</h2><p>Risk.</p><h2>Item 1B. Unresolved Staff Comments</h2>",
                "Filed business narrative. ".repeat(70)
            ))
        };
        assert!(
            sections(&sample("preface"), "10-K")["item_1"]
                .body
                .starts_with(prefix)
        );
        assert!(
            sections(&sample("business"), "10-K")["item_1"]
                .body
                .starts_with("Item 1. Business")
        );
    }
    #[test]
    fn a_shared_quarterly_index_page_does_not_overwrite_separate_headings() {
        let mut cuts = Cuts::new();
        add(
            &mut cuts,
            "part2_item1",
            "Item 1. Legal Proceedings\nSee Note 9.",
            "heading_scan",
            "filed item",
        );
        let shared = ("PART II – OTHER INFORMATION\nItem 1. Legal Proceedings\nSee Note 9.\nItem 1A. Risk Factors\nThere were no material changes.\nItem 5. Other Information\nOther filed disclosure.".into(), "126".into());
        apply_indexed(
            HashMap::from([
                ("part2_item1".into(), shared.clone()),
                ("part2_item1a".into(), shared),
            ]),
            true,
            &mut cuts,
        );
        assert!(cuts["part2_item1"].body.ends_with("See Note 9."));
        assert_eq!(
            cuts["part2_item1a"].body,
            "Item 1A. Risk Factors\nThere were no material changes."
        );
    }
}
