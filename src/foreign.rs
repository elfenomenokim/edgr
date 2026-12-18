//! Form 20-F: a cross-reference table names text; it is not that text.
use crate::*;
use html::Document;
use std::collections::{BTreeSet, HashMap, HashSet};

const ITEMS: &[&str] = &[
    "item_3", "item_3d", "item_4", "item_5", "item_8", "item_11", "item_18",
];
type Folio = (char, usize);

fn pages(cell: &str) -> Option<BTreeSet<Folio>> {
    let mut pages = BTreeSet::new();
    for chunk in cell.trim().split([',', ';']) {
        let c=re!(r"(?i)^\s*(?:([A-Z])\s*[-–]\s*)?(\d{1,3})(?:\s*(?:[-–—]|\bto\b|\bthrough\b)\s*(?:([A-Z])\s*[-–]\s*)?(\d{1,3}))?\s*$").captures(chunk)?;
        let prefix = |i| {
            c.get(i)
                .and_then(|m| m.as_str().chars().next())
                .map(|ch| ch.to_ascii_uppercase())
        };
        let letter = prefix(1).unwrap_or(' ');
        if prefix(3).is_some_and(|ch| ch != letter) {
            return None;
        }
        let a: usize = c[2].parse().ok()?;
        let b: usize = c.get(4).map_or(Some(a), |m| m.as_str().parse().ok())?;
        if a == 0 || b < a || b - a > 220 {
            return None;
        }
        pages.extend((a..=b).map(|n| (letter, n)));
    }
    (!pages.is_empty()).then_some(pages)
}

struct Folios<'a> {
    d: &'a Document,
    page: HashMap<Folio, usize>,
}
impl<'a> Folios<'a> {
    fn new(d: &'a Document) -> Self {
        let mut labels = Vec::<HashSet<Folio>>::new();
        let mut page = HashMap::new();
        for (i, &a) in d.breaks.iter().enumerate() {
            let b = d.breaks.get(i + 1).copied().unwrap_or(d.text.len());
            let text = &d.text[a..b];
            let mut found = HashSet::new();
            for line in text
                .lines()
                .take(10)
                .chain(text.lines().rev().take(3))
                .map(str::trim)
            {
                let label = re!(r"(?i)^(?:[a-z]\s*[-–]\s*)?\d{1,3}$").is_match(line).then_some(line)
                    .or_else(|| re!(r"(?i)^\s*(\d{1,3})\s*[^\n]{0,55}(?:annual report|form 20-f)\b|(?:annual report|form 20-f)[^\n]{0,27}\b20\d\d\s+(\d{1,3})\b").captures(line).and_then(|m|m.get(1).or(m.get(2))).map(|m|m.as_str()));
                if let Some(p) = label.and_then(pages) {
                    found.extend(p);
                }
            }
            labels.push(found);
        }
        let mut ambiguous = HashSet::new();
        for (i, set) in labels.iter().enumerate() {
            for &(prefix, n) in set {
                let matches = |j: isize| {
                    i.checked_add_signed(j)
                        .and_then(|x| labels.get(x))
                        .is_some_and(|s| {
                            n.checked_add_signed(j)
                                .is_some_and(|y| s.contains(&(prefix, y)))
                        })
                };
                if ((matches(-2) && matches(-1))
                    || (matches(-1) && matches(1))
                    || (matches(1) && matches(2)))
                    && page.insert((prefix, n), i).is_some()
                {
                    ambiguous.insert((prefix, n));
                }
            }
        }
        page.retain(|k, _| !ambiguous.contains(k));
        Self { d, page }
    }
    fn at(&self, p: Folio) -> Option<usize> {
        self.page.get(&p).map(|&i| self.d.breaks[i])
    }
    fn risk_chapter(&self, p: Folio, avoid: (usize, usize)) -> Option<String> {
        let heading = re!(
            r"(?im)^(?:principal )?risk factors(?:[. –—-]*(?:\(continued\)|—[^\n]{2,60}))?[ \t]*$"
        );
        let mut through = p.1;
        for n in p.1..p.1 + 45 {
            let a = self.at((p.0, n))?;
            let b = self.at((p.0, n + 1))?;
            let t = &self.d.text[a..b];
            let intro = t.lines().take(32).collect::<Vec<_>>().join("\n");
            if !heading.is_match(&intro) {
                if n<=p.1+1 || !re!(r"(?im)^(?:corporate governance at a glance|governance report|directors. report|financial statements|internal controls?)\b").is_match(&intro) {return None;}
                return self.body(&(p.1..=through).map(|n| (p.0, n)).collect(), Some(avoid));
            }
            through = n;
        }
        None
    }
    fn has_caption(&self, p: Folio, caption: &str) -> bool {
        let Some(&i) = self.page.get(&p) else {
            return false;
        };
        let start = self.d.breaks[i];
        let end = self
            .d
            .breaks
            .get(i + 1)
            .copied()
            .unwrap_or(self.d.text.len());
        self.d.text[start..end]
            .lines()
            .any(|line| line.trim().eq_ignore_ascii_case(caption))
    }
    fn body(&self, requested: &BTreeSet<Folio>, avoid: Option<(usize, usize)>) -> Option<String> {
        let mut spans: Vec<_> = requested
            .iter()
            .map(|p| self.page.get(p).copied())
            .collect::<Option<_>>()?;
        spans.sort_unstable();
        spans.dedup();
        let mut text = String::new();
        for i in spans {
            let a = self.d.breaks[i];
            let b = self
                .d
                .breaks
                .get(i + 1)
                .copied()
                .unwrap_or(self.d.text.len());
            if avoid.is_some_and(|(start, end)| a < end && b > start) {
                return None;
            }
            let body = self.d.text[a..b].trim();
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(body);
        }
        (text.len() > 450 && !sections::contents_list(&text)).then_some(text)
    }
}

fn major(c: &[&str]) -> Option<(String, usize)> {
    let (n, title, skip) = if let Some(m) =
        re!(r"(?i)^(?:item\s*)?(\d{1,2})[. ]*[-–—:]?\s*$").captures(c.first()?)
    {
        (m[1].to_owned(), *c.get(1)?, 2)
    } else {
        let m = re!(r"(?i)^(?:item\s*)?(\d{1,2})[. ]*[-–—:]?\s+([a-z].+)$").captures(c.first()?)?;
        (m[1].to_owned(), m.get(2)?.as_str(), 1)
    };
    sections::title("20-F", &n, title)
        .or_else(|| {
            let lo = title.to_ascii_lowercase();
            let n = n.as_str();
            (matches!(n, "7" | "10" | "13" | "14" | "15" | "16" | "17")
                && [
                    "major shareholders",
                    "additional information",
                    "defaults",
                    "material modifications",
                    "controls",
                    "financial statements",
                    "reserved",
                ]
                .iter()
                .any(|v| lo.starts_with(v)))
            .then(|| format!("item_{n}"))
        })
        .map(|key| (key, skip))
}
#[derive(Default)]
struct Citation {
    text: String,
    folios: BTreeSet<Folio>,
    named_pages: Vec<(Folio, String)>,
    partial: bool,
}
struct Index {
    items: HashMap<String, Citation>,
    span: (usize, usize),
    multi_source: bool,
}
fn index(d: &Document) -> Option<Index> {
    let mut rows: Vec<_> = d
        .rows
        .iter()
        .filter_map(|r| Some((r.first()?.0, r.last()?.1, r)))
        .collect();
    rows.sort_unstable_by_key(|r| r.0);
    let cells = |r: &[(usize, usize)]| {
        r.iter()
            .map(|&(a, b)| d.text[a..b].trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
    };
    for i in 0..rows.len() {
        let (a, _, r) = rows[i];
        if major(&cells(r)).is_none_or(|(k, _)| k != "item_3") {
            continue;
        }
        let marker = &d.text[d.text.ceil_char_boundary(a.saturating_sub(2600))..a];
        let identified=re!(r"(?i)form\s*20-f\s*(?:cross[- ]?reference|caption)|cross[- ]?reference\s+(?:to\s+form\s*20-f|table|guide)").is_match(marker);
        let multi_source =
            re!(r"(?is)\bexhibit\s+15(?:\.\d+)?:?\s+(?:the\s+)?annual report\b").is_match(marker);
        let mut ranged = 0;
        let mut items = HashMap::<String, Citation>::new();
        let mut key = String::new();
        let mut end = a;
        let mut seen = HashSet::new();
        for &(_, y, r) in rows[i..].iter().take(260).take_while(|r| r.0 - a < 80_000) {
            let c = cells(r);
            if c.is_empty() {
                continue;
            }
            if c.last().and_then(|v| pages(v)).is_some_and(|p| p.len() > 1) {
                ranged += 1;
            }
            let direct = major(&c).or_else(|| {
                let n = re!(r"(?i)^item\s+(3|4|5|8|11|18|19)\.?$").captures(c.first()?)?;
                Some((format!("item_{}", &n[1]), 1))
            });
            let skip = if let Some((k, skip)) = direct {
                if k == "item_19" || k == "item_3" && seen.contains(&k) {
                    break;
                }
                if k == "item_3"
                    && identified
                    && c.len() >= 4
                    && c[..skip]
                        .iter()
                        .any(|s| re!(r"(?im)^\s*d\.\s*risk factors\s*$").is_match(s))
                {
                    // One physical row may stack all subtitles and all references
                    // across multiple source columns. Keep the filed row as a
                    // pointer; do not guess how those stacked columns align.
                    let row = items.entry("item_3d".into()).or_default();
                    row.text.push_str(&c.join(" "));
                    row.text.push('\n');
                    row.partial = true;
                }
                seen.insert(k.clone());
                key = k;
                skip
            } else if key == "item_3"
                && c.iter().take(2).any(|s| {
                    re!(r"(?i)^(?:3[. ]*)?d\s*[. –—-]*\s*risk factors\b|^d[.]?$").is_match(s)
                })
                && c.iter()
                    .take(2)
                    .any(|s| s.to_ascii_lowercase().contains("risk factors"))
            {
                let n = usize::from(re!(r"(?i)^d[.]?$").is_match(c[0])) + 1;
                let row = items.entry("item_3d".into()).or_default();
                add_row(row, &c, n, false);
                end = y;
                continue;
            } else if c.first().is_some_and(|s| {
                re!(r"(?i)^(?:\d{1,2}[. ])?[a-h](?:[. –—-]+|$)").is_match(s)
                    || key == "item_8" && re!(r"(?i)^8[ab][. –—-]+\b").is_match(s)
            }) {
                usize::from(re!(r"(?i)^[a-h][.]?$").is_match(c[0])) + 1
            } else if c.len() >= 2
                && c.last().and_then(|v| pages(v)).is_some()
                && c[0].chars().any(char::is_alphabetic)
                && c[0].len() < 550
            {
                // Spanned item cells can continue with only target columns.
                if let Some(row) = items.get_mut(&key) {
                    add_row(row, &c, 0, key == "item_8");
                    end = y;
                }
                continue;
            } else {
                continue;
            };
            if ITEMS.contains(&key.as_str()) {
                add_row(
                    items.entry(key.clone()).or_default(),
                    &c,
                    skip,
                    key == "item_8",
                );
            }
            end = y;
        }
        if (identified || ranged >= 3)
            && items.contains_key("item_3d")
            && seen.len() >= 5
            && items
                .values()
                .filter(|s| !s.folios.is_empty() || s.partial || !s.named_pages.is_empty())
                .count()
                >= 4
        {
            // Item 3 also includes the D row rather than an empty heading.
            if let Some(d) = items.get("item_3d") {
                let s = (
                    d.text.clone(),
                    d.folios.clone(),
                    d.named_pages.clone(),
                    d.partial,
                );
                let parent = items.entry("item_3".into()).or_default();
                if !parent.text.contains(&s.0) {
                    parent.text.push_str(&s.0);
                }
                parent.folios.extend(s.1);
                parent.named_pages.extend(s.2);
                parent.partial |= s.3;
            }
            return Some(Index {
                items,
                span: (a, end),
                multi_source,
            });
        }
    }
    None
}
fn add_row(out: &mut Citation, c: &[&str], skip: usize, allow_named_page: bool) {
    out.text.push_str(&c.join(" "));
    out.text.push('\n');
    let rest = c.get(skip..).unwrap_or_default();
    if rest.is_empty()
        || rest
            .iter()
            .all(|v| re!(r"(?i)^(?:n/?a|not applicable|not required|none|[–—-])\.?$").is_match(v))
    {
        return;
    }
    if let Some(p) = rest.last().and_then(|v| pages(v))
        && (rest.len() == 1
            || p.len() > 1
                && !rest[..rest.len() - 1]
                    .iter()
                    .any(|s| re!(r"(?i)\bexcept\b|\bexcluding\b|\bsee exhibit\b").is_match(s)))
    {
        out.folios.extend(p);
    } else if allow_named_page
        && let [caption, printed] = rest
        && let Some(p) = pages(printed).filter(|p| p.len() == 1)
        && !caption.contains('\n')
        && caption.len() < 125
        && pages(caption).is_none()
    {
        out.named_pages
            .push((*p.first().unwrap(), (*caption).to_owned()));
    } else {
        out.partial = true;
    }
}

fn mark_pointer(result: &mut V, key: &str, text: &str, reason: &str) {
    if let Some(m) = result["sections"].as_object_mut() {
        m.remove(key);
    }
    result["section_status"][key] = json!({"state":"pointer","method":"reference","confidence":0.9,"chars":text.chars().count(),"notes":[reason]});
    result["section_pointers"][key] = text.into();
    result["section_unavailable"][key] = json!(reason);
    result["meta"]["section_methods"][key] = "reference".into();
}
fn show(result: &V, key: &str) -> bool {
    result["section_status"].get(key).is_some()
}
fn resolved(result: &mut V, key: &str, source: &str, doc: &str, part: &str, body: &str) {
    result["section_status"][key] = json!({"state":"ok","method":"reference","confidence":0.85,"chars":body.chars().count(),"notes":["original cross-reference retained in section_pointers"],"source":{"document":doc,"url":source,"part":part}});
    result["sections"][key] = body.into();
    result["meta"]["section_methods"][key] = "reference".into();
    if let Some(m) = result["section_unavailable"].as_object_mut() {
        m.remove(key);
    }
}
fn trim_financial_appendices(text: &str) -> &str {
    let min = text.len() / 2;
    let appendix = re!(
        r"(?im)^appendix\s*[–—-]\s*(?:principal accountant fees|property, plant and equipment|taxation|reference table|documents on display)\b|^other[ \t\n]+appendices[ \t]*\n\d{1,3}\nprincipal accountant fees and services[ \t]*\n\d{1,3}\b"
    );
    text[..appendix
        .find_at(text, text.ceil_char_boundary(min))
        .map_or(text.len(), |m| m.start())]
        .trim_end()
}
fn linked_statements(d: &Document) -> Option<&str> {
    let t = &d.text;
    let matches = |wanted: &regex::Regex| {
        let mut hits = d
            .links
            .iter()
            .filter_map(|&(a, b, ref id)| {
                let &z = d.ids.get(id)?;
                (a < t.len() / 4 && z > b && wanted.is_match(t[a..b].trim())).then_some(z)
            })
            .collect::<Vec<_>>();
        hits.sort_unstable();
        hits.dedup();
        hits
    };
    let a = matches(re!(r"(?i)^consolidated financial statements$"))
        .into_iter()
        .next()?;
    let b = matches(re!(
        r"(?i)^financial statements of (?:the )?parent company$"
    ))
    .into_iter()
    .find(|&b| b > a + 15_000)?;
    let block = &t[a..b];
    (re!(r"(?i)(?:balance sheets?|statement of financial position)").is_match(block)
        && re!(r"(?i)cash flows?").is_match(block)
        && re!(r"(?i)notes to (?:the )?consolidated financial statements").is_match(block))
    .then_some(block.trim())
}
fn statement_ref<'a>(d: &'a Document, text: &str) -> Option<(&'a str, String)> {
    // Some reports cite the audit separately and then say the statements
    // begin at a later folio. Keep both when their printed runs agree.
    let first = re!(r"(?i)\bpages?\s+([a-z])[-–](\d{1,3})\b")
        .captures_iter(text)
        .filter_map(|c| Some((c[2].parse::<usize>().ok()?, c[1].to_owned())))
        .min_by_key(|v| v.0);
    let merged = first
        .filter(|_| re!(r"(?i)et seq\.?|\bbegin(?:s|ning)?\b").is_match(text))
        .map(|(n, p)| format!("page {p}-{n}"));
    references::financial_pages(d, merged.as_deref().unwrap_or(text)).or_else(|| {
        references::statements(&d.text)
            .map(|t| {
                (
                    trim_financial_appendices(t),
                    "audit, financial statements and notes".into(),
                )
            })
            .or_else(|| {
                linked_statements(d).map(|t| {
                    (
                        t,
                        "linked consolidated financial statements through their notes".into(),
                    )
                })
            })
    })
}
fn numbered_financial(d: &Document, text: &str) -> Option<(String, String)> {
    let m = re!(r"(?i)\b(?:begin|begins|beginning)\s+on\s+page\s+([a-z])[-–](\d{1,3})\b")
        .captures(text)?;
    let letter = m[1].chars().next()?.to_ascii_uppercase();
    let a: usize = m[2].parse().ok()?;
    let f = Folios::new(d);
    let mut p = a;
    let mut last = *f.page.get(&(letter, a))?;
    while let Some(&next) = f.page.get(&(letter, p + 1)) {
        if next != last + 1 {
            return None;
        }
        p += 1;
        last = next;
    }
    if p - a < 7 || f.page.keys().any(|&(k, n)| k == letter && n > p) {
        return None;
    }
    let set = (a..=p).map(|n| (letter, n)).collect();
    let body = f.body(&set, None)?;
    (re!(r"(?i)\b(?:balance sheets?|statements? of financial position)\b").is_match(&body)
        && re!(r"(?i)\bcash flows?\b").is_match(&body)
        && re!(r"(?i)\bnotes to (?:the )?(?:consolidated )?financial statements\b").is_match(&body)
        && re!(r"(?i)\b(?:report of independent registered|independent auditor.s report)\b")
            .is_match(&body))
    .then(|| {
        (
            body,
            format!("printed financial appendix {letter}-{a} through {letter}-{p}"),
        )
    })
}
fn named_index<'a>(d: &'a Document, key: &str, text: &str) -> Option<(&'a str, String)> {
    if matches!(key, "item_3" | "item_3d") {
        let m=re!(r"(?i)\b(?:operating and financial review|annual report section)\s+(\d{1,2})\.(\d{1,2})\b").captures(text)?;
        let first = m[1].parse::<u16>().ok()?;
        let second = m[2].parse::<u16>().ok()?;
        let heading = regex::Regex::new(&format!(
            r"(?im)^{first}\.{second}[ \t]+risk factors[. \t]*$"
        ))
        .ok()?;
        let close = regex::Regex::new(&format!(
            r"(?im)^{first}\.{}[ \t]+\p{{L}}[^\n]{{4,120}}$",
            second + 1
        ))
        .ok()?;
        let mut found = heading.find_iter(&d.text).filter_map(|h| {
            let end = close.find_at(&d.text, h.end())?.start();
            (end - h.start() > 4000 && end - h.start() < 125_000).then(|| &d.text[h.start()..end])
        });
        let one = found.next()?;
        return found.next().is_none().then(|| {
            (
                one,
                format!("Operating and Financial Review {first}.{second}"),
            )
        });
    }
    if key == "item_11" {
        let mut notes = re!(r"(?i)\bnote\s+(\d{1,2})(?:[.]\d+)?\b").captures_iter(text);
        let n = notes.next()?[1].parse::<u16>().ok()?;
        if notes.next().is_some() {
            return None;
        }
        let heading=regex::Regex::new(&format!(r"(?im)^(?:note[ \t]+)?{n}[. :\t]*(?:\n)?[ \t]*(?:financial risk management|financial instruments|risk management)[. \t]*$")).ok()?;
        let close = regex::Regex::new(&format!(
            r"(?im)^(?:note[ \t]+)?{}[. :\t]*(?:\n)?[ \t]*\p{{L}}[^\n]{{3,110}}$",
            n + 1
        ))
        .ok()?;
        let mut found = heading.find_iter(&d.text).filter_map(|h| {
            let end = close.find_at(&d.text, h.end())?.start();
            (end - h.start() > 1400
                && re!(r"(?i)\b(?:market risk|interest rate risk|foreign currency risk)\b")
                    .is_match(&d.text[h.start()..end]))
            .then(|| &d.text[h.start()..end])
        });
        let one = found.next()?;
        return found
            .next()
            .is_none()
            .then(|| (one, format!("financial statements, Note {n}")));
    }
    None
}

pub fn follow(sec: &Sec, d: &Document, meta: &V, result: &mut V) {
    let index = index(d);
    let mut printed = None;
    let url = s(&meta["filing_url"]);
    let accession = s(&meta["accession"]);
    if let Some(idx) = &index {
        let f = printed.get_or_insert_with(|| Folios::new(d));
        for (key, c) in &idx.items {
            if !show(result, key) {
                continue;
            }
            let evidence = c.text.trim();
            mark_pointer(
                result,
                key,
                evidence,
                "filed Form 20-F cross-reference index; page bounds not confirmed",
            );
            if idx.multi_source {
                continue;
            }
            let mut folios = c.folios.clone();
            let captions_proven = c.named_pages.is_empty()
                || key == "item_8"
                    && folios.len() > 1
                    && c.named_pages
                        .iter()
                        .all(|(p, caption)| f.has_caption(*p, caption));
            if captions_proven {
                folios.extend(c.named_pages.iter().map(|(p, _)| *p));
            }
            if !c.partial
                && captions_proven
                && let Some(body) = f.body(&folios, Some(idx.span))
            {
                let pages = folios
                    .iter()
                    .map(|&(p, n)| {
                        if p == ' ' {
                            n.to_string()
                        } else {
                            format!("{p}-{n}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                resolved(
                    result,
                    key,
                    url,
                    "20-F",
                    &format!("index folios {pages}"),
                    &body,
                );
            } else if matches!(key.as_str(), "item_3" | "item_3d")
                && re!(r"(?i)risk factors.*risk factors\b").is_match(evidence)
                && let Some(p) = evidence.lines().last().and_then(trailing_folio)
                && let Some(body) = f.risk_chapter(p, idx.span)
            {
                resolved(
                    result,
                    key,
                    url,
                    "20-F",
                    "linked risk chapter and consecutive continuation pages",
                    &body,
                );
            } else if key == "item_18"
                && re!(r"(?i)financial statements.*financial statements\b").is_match(evidence)
                && let Some(p) = evidence.lines().last().and_then(trailing_folio)
                && let Some(a) = f.at(p).filter(|&a| a < idx.span.0 || a >= idx.span.1)
                && let Some(body) = references::statements(&d.text[a..])
                    .filter(|b| b.as_ptr().addr() - d.text.as_ptr().addr() - a < 24_000)
            {
                resolved(
                    result,
                    key,
                    url,
                    "20-F",
                    "financial statements and notes at the index folio",
                    trim_financial_appendices(body),
                );
            } else if let Some((body, part)) = named_index(d, key, evidence) {
                resolved(result, key, url, "20-F", &part, body);
            } else if key == "item_18"
                && !re!(r"(?i)\bnot applicable\b").is_match(evidence)
                && re!(r"(?i)\bfinancial statements begin").is_match(evidence)
            {
                if let Some((body, part)) = numbered_financial(d, evidence) {
                    resolved(result, key, url, "20-F", &part, &body);
                } else if let Some((body, part)) = statement_ref(d, evidence) {
                    resolved(result, key, url, "20-F", &part, body);
                }
            }
        }
    }
    let report_ref = re!(
        r"(?is)\b(?:annual report|universal registration document)\b.{0,180}\bexhibit\s+(15(?:\.\d{1,2})?)\b|\bexhibit\s+(15(?:\.\d{1,2})?)\b.{0,100}\b(?:annual report|universal registration document)\b"
    );
    let report_kind = report_ref
        .captures(&d.text)
        .and_then(|c| c.get(1).or(c.get(2)))
        .map(|m| format!("EX-{}", m.as_str()));
    let mut annex = None;
    for &key in ITEMS {
        if !show(result, key) || index.as_ref().is_some_and(|i| i.items.contains_key(key)) {
            continue;
        }
        let Some(body) = result["section_pointers"]
            .get(key)
            .or_else(|| result["sections"].get(key))
            .and_then(V::as_str)
            .map(str::to_owned)
        else {
            continue;
        };
        let external=re!(r"(?i)\b(?:annual report\s+20\d\d|universal registration document|exhibit\s+15\b|annual report and form 20-f information)").is_match(&body);
        let filed_elsewhere=external && re!(r"(?i)\b(?:incorporated (?:herein )?by reference|set forth|reference is made|filed as exhibit|form of our annual report)\b").is_match(&body);
        let statements_referral=key=="item_18" && external && re!(r"(?i)\b(?:financial statements required by this item accompany|filed as exhibit\s+15|(?:is|are) incorporated (?:herein )?by reference)\b")
            .is_match(&body[..body.floor_char_boundary(body.len().min(1600))]);
        let note_referral=key=="item_11" && body.len()<2500 && re!(r"(?i)\b(?:please refer|for quantitative and qualitative disclosures).{0,65}\bnotes?\s+\d+\b").is_match(&body);
        let referral = result["section_status"][key]["state"] == "pointer"
            || filed_elsewhere && body.len() < 9500
            || statements_referral
            || note_referral;
        if !referral {
            continue;
        }
        mark_pointer(
            result,
            key,
            &body,
            "filed reference; target or section bounds not confirmed",
        );
        let mut source = (d, url, "20-F");
        let relative = if external && !url.is_empty() && !accession.is_empty() {
            if annex.is_none() {
                annex = Some(archive::list(sec, accession, url).and_then(|files| {
                    let mut matches = files.iter().filter(|f| {
                        report_kind.as_ref().is_some_and(|k| k == &f.kind)
                            || re!(r"(?i)^EX-15(?:\.\d+)?$").is_match(&f.kind)
                                && re!(r"(?i)annual report|registration document")
                                    .is_match(&f.description)
                    });
                    let x = matches
                        .next()
                        .context("annual report not identified in the accession's exhibit list")?;
                    ensure!(
                        matches.next().is_none(),
                        "annual report exhibit is ambiguous"
                    );
                    let (src, html) = archive::read(sec, accession, url, &x.file)?;
                    Ok((Document::parse_paginated(&html), src, x.kind.clone()))
                }));
            }
            if let Some(Ok((doc, link, kind))) = &annex {
                source = (doc, link, kind);
                true
            } else {
                false
            }
        } else {
            false
        };
        if external && !relative {
            continue;
        }
        if key == "item_18" {
            if re!(r"(?i)\bexcluding\b|\bexcept for\b")
                .is_match(&body[..body.floor_char_boundary(body.len().min(1400))])
            {
                continue;
            }
            if let Some((text, part)) = statement_ref(source.0, &body) {
                resolved(result, key, source.1, source.2, &part, text);
            }
        } else if let Some((text, part)) = named_index(source.0, key, &body) {
            resolved(result, key, source.1, source.2, &part, text);
        } else if let Some(range) = explicit_pages(&body) {
            let text = if relative {
                Folios::new(source.0).body(&range, None)
            } else {
                printed
                    .get_or_insert_with(|| Folios::new(d))
                    .body(&range, None)
            };
            if let Some(text) = text {
                resolved(
                    result,
                    key,
                    source.1,
                    source.2,
                    "printed pages expressly incorporated by the item",
                    &text,
                );
            }
        }
    }
    if index.is_some()
        || result["sections"]
            .as_object()
            .is_some_and(|m| m.keys().any(|k| k != "_whole_doc"))
    {
        result["sections"]
            .as_object_mut()
            .unwrap()
            .remove("_whole_doc");
    }
    let missing = ["item_3", "item_5"]
        .into_iter()
        .filter(|k| {
            result["section_status"].get(k).map_or_else(
                || result["meta"]["section_methods"].get(k).is_none(),
                |status| status["state"] == "missing",
            )
        })
        .collect::<Vec<_>>();
    result["warnings"] = json!(
        missing
            .iter()
            .map(|key| format!("Section '{key}' not extracted: no reliable boundaries"))
            .collect::<Vec<_>>()
    );
    result["meta"]["status"] = if missing.is_empty() { "ok" } else { "degraded" }.into();
    result["meta"]["section_count"] = json!(result["sections"].as_object().map_or(0, |m| {
        m.keys().filter(|k| k.as_str() != "_whole_doc").count()
    }));
}
fn trailing_folio(value: &str) -> Option<Folio> {
    let m = re!(r"(?i)\s((?:[a-z][-–])?\d{1,3})[ \t]*$").captures(value)?;
    pages(&m[1])?.into_iter().next()
}
fn explicit_pages(text: &str) -> Option<BTreeSet<Folio>> {
    let re = re!(
        r"(?i)\bpages?\s+((?:[a-z]\s*[-–]\s*)?\d{1,3}(?:\s*(?:[-–—]|to|through)\s*(?:[a-z]\s*[-–]\s*)?\d{1,3})?(?:\s*,\s*\d{1,3}(?:\s*[-–—]\s*\d{1,3})?)*)\b"
    );
    if re!(r"(?i)starting on page|et seq|beginning on page|\bexcluding\b|\bexcept\b").is_match(text)
    {
        return None;
    }
    let mut out = BTreeSet::new();
    for m in re.captures_iter(text) {
        out.extend(pages(&m[1])?);
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contents_are_not_cross_references_and_folios_need_a_run() {
        let mut doc = String::new();
        let rows = [
            ("3", "Key information", ""),
            ("", "D. Risk Factors", "2"),
            ("4", "Information on the Company", "3"),
            ("5", "Operating and Financial Review", "4"),
            ("8", "Financial Information", "5"),
            ("11", "Quantitative Disclosures about Market Risk", "6"),
            ("18", "Financial Statements", "7"),
        ];
        for (n, caption, p) in rows {
            doc.push_str(&format!(
                "<tr><td>{n}</td><td>{caption}</td><td>{p}</td></tr>"
            ));
        }
        assert!(index(&Document::parse_paginated(&format!("<table>{doc}</table>"))).is_none());
        let mut html = format!("<h1>Form 20-F Cross Reference Guide</h1><table>{doc}</table>");
        for n in 1..=8 {
            html.push_str(&format!("<div style='--position:absolute; content-visibility:auto; height:820pt'><p>Company Annual Report on Form 20-F 2025</p><p>{n}</p><p>{}</p></div>","Filed financial disclosure. ".repeat(30)));
        }
        let d = Document::parse_paginated(&html);
        let idx = index(&d).unwrap();
        let proof = Folios::new(&d);
        assert!(
            proof
                .body(&idx.items["item_3d"].folios, Some(idx.span))
                .unwrap()
                .contains("Filed financial disclosure.")
        );
        assert!(proof.body(&pages("2, 21").unwrap(), None).is_none());
    }
}
