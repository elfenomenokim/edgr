//! A flat token walk: no tree recursion or recursive drop on broken filings.
use html_escape::decode_html_entities as decode;
use memchr::{memchr, memchr2};
use std::collections::HashMap;

pub struct Tokens<'a>(pub &'a str);
pub enum Token<'a> {
    Text(&'a str),
    Tag(&'a str, &'a str, bool, bool),
}
impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let s = self.0;
            if s.is_empty() {
                return None;
            }
            let i = memchr(b'<', s.as_bytes()).unwrap_or(s.len());
            if i > 0 {
                self.0 = &s[i..];
                return Some(Token::Text(&s[..i]));
            }
            if s.starts_with("<!--") {
                self.0 = s.split_once("-->").map_or("", |(_, r)| r);
                continue;
            }
            let Some(end) = memchr2(b'<', b'>', &s.as_bytes()[1..]).map(|i| i + 1) else {
                self.0 = "";
                return Some(Token::Text(s));
            };
            if s.as_bytes()[end] == b'<' {
                self.0 = &s[end..];
                if s.as_bytes()[1].is_ascii_alphabetic() {
                    continue;
                }
                return Some(Token::Text(&s[..end]));
            }
            self.0 = &s[end + 1..];
            let t = s[1..end].trim();
            if t.starts_with(['!', '?']) {
                continue;
            }
            let closing = t.starts_with('/');
            let empty = t.ends_with('/');
            let inner = t.trim_matches('/').trim();
            let n = inner.find(char::is_whitespace).unwrap_or(inner.len());
            return Some(Token::Tag(&inner[..n], inner[n..].trim(), closing, empty));
        }
    }
}
pub fn attr<'a>(mut raw: &'a str, key: &str) -> Option<&'a str> {
    while !raw.is_empty() {
        let end = raw
            .find(|c: char| c == '=' || c.is_whitespace())
            .unwrap_or(raw.len());
        let name = &raw[..end];
        raw = raw[end..].trim_start();
        if !raw.starts_with('=') {
            continue;
        }
        raw = raw[1..].trim_start();
        let val = if raw.starts_with(['\'', '"']) {
            let q = raw.as_bytes()[0];
            raw = &raw[1..];
            let end = memchr(q, raw.as_bytes())?;
            let v = &raw[..end];
            raw = &raw[end + 1..];
            v
        } else {
            let end = raw.find(char::is_whitespace).unwrap_or(raw.len());
            let v = &raw[..end];
            raw = &raw[end..];
            v
        };
        if name.eq_ignore_ascii_case(key) {
            return Some(val);
        }
        raw = raw.trim_start()
    }
    None
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Face {
    pub size: Option<(f32, bool)>, // CSS value and whether it uses pt (not px)
    line_height: Option<f32>,
    colored: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}
impl Face {
    fn formatted(self) -> bool {
        self.bold || self.italic || self.underline || self.colored
    }
    fn with_tag(mut self, tag: &str, attrs: &str) -> Self {
        self.bold |= matches!(tag, "b" | "strong");
        self.italic |= matches!(tag, "i" | "em");
        self.underline |= tag == "u";
        if let Some(style) = attr(attrs, "style") {
            for (key, value) in style.split(';').filter_map(|s| s.split_once(':')) {
                let val = value.trim();
                match key.trim() {
                    "font-size" => {
                        if let Some((n, pt)) = val
                            .strip_suffix("pt")
                            .map(|n| (n, true))
                            .or_else(|| val.strip_suffix("px").map(|n| (n, false)))
                            && let Ok(size) = n.parse::<f32>()
                        {
                            self.size = Some((size, pt));
                        }
                    }
                    "line-height" => {
                        self.line_height = val.strip_suffix('%').and_then(|n| n.parse().ok())
                    }
                    "color" => self.colored = !matches!(val, "#000" | "#000000" | "black"),
                    "font-weight" => {
                        self.bold = matches!(val, "bold" | "bolder")
                            || val.parse::<u16>().is_ok_and(|n| n >= 600);
                    }
                    "font-style" => self.italic = matches!(val, "italic" | "oblique"),
                    "text-decoration" => {
                        self.underline = val.split_whitespace().any(|x| x == "underline")
                    }
                    _ => (),
                }
            }
        }
        self
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeadingRank {
    Html(u8),
    Style(Face),
}
#[derive(Clone, Copy, Debug)]
pub struct Heading {
    pub start: usize,
    pub end: usize,
    pub rank: HeadingRank,
    pub in_table: bool,
}
struct HeadingBlock {
    start: usize,
    tag: String,
    level: Option<u8>,
    styles: Vec<(String, Face)>,
    face: Option<Face>,
    mixed: bool,
    linked: bool,
    in_table: bool,
}
impl HeadingBlock {
    fn text(&mut self, text: &str) {
        if text.chars().any(|c| !c.is_whitespace()) {
            let face = self.styles.last().map_or_else(Face::default, |(_, f)| *f);
            self.mixed |= *self.face.get_or_insert(face) != face;
        }
    }
    fn finish(self, end: usize, text: &str) -> Option<Heading> {
        let label = text.get(self.start..end)?.trim();
        if self.linked || label.is_empty() || label.len() > 240 || label.contains(['\n', '\t']) {
            return None;
        }
        let rank = if let Some(level) = self.level {
            HeadingRank::Html(level)
        } else {
            let face = self.face?;
            if self.mixed || !face.formatted() {
                return None;
            }
            HeadingRank::Style(face)
        };
        Some(Heading {
            start: self.start,
            end,
            rank,
            in_table: self.in_table,
        })
    }
}

#[derive(Default)]
pub struct Document {
    pub text: String,
    pub ids: HashMap<String, usize>,
    pub links: Vec<(usize, usize, String)>,
    pub breaks: Vec<usize>,
    pub tables: Vec<(usize, usize)>,
    pub rows: Vec<Vec<(usize, usize)>>,
    pub headings: Vec<Heading>,
}
impl Document {
    pub fn parse(html: &str) -> Self {
        Self::parse_internal(html, false, false)
    }
    pub fn parse_headed(html: &str) -> Self {
        Self::parse_internal(html, true, false)
    }
    pub fn parse_paginated(html: &str) -> Self {
        Self::parse_internal(html, true, true)
    }
    fn parse_internal(html: &str, track_headings: bool, paginated: bool) -> Self {
        let mut doc = Self::default();
        let out = &mut doc.text;
        let mut hide = String::new();
        let mut depth = 0;
        let mut link = None;
        let mut table = None;
        let mut row = vec![];
        let mut cell_start = None;
        let mut heading: Option<HeadingBlock> = None;
        let mut in_table = 0_usize;
        for token in Tokens(html) {
            match token {
                Token::Text(t) if hide.is_empty() => {
                    let decoded = decode(t);
                    if let Some(h) = &mut heading {
                        h.text(&decoded);
                    }
                    let mut space = false;
                    for c in decoded.chars() {
                        if c.is_whitespace() {
                            space = true;
                            continue;
                        }
                        if matches!(c, '\u{200b}' | '\u{feff}' | '\u{00ad}') {
                            continue;
                        }
                        if space && !out.is_empty() && !out.ends_with(['\n', '\t', ' ']) {
                            out.push(' ')
                        }
                        space = false;
                        out.push(c)
                    }
                    if space && !out.is_empty() && !out.ends_with(['\n', '\t', ' ']) {
                        out.push(' ')
                    }
                }
                Token::Text(_) => (),
                Token::Tag(name, attrs, close, empty) => {
                    let name = name.to_ascii_lowercase();
                    let n = name.as_str();
                    if !hide.is_empty() {
                        if name == hide && !empty {
                            if close {
                                depth -= 1;
                                if depth == 0 {
                                    hide.clear()
                                }
                            } else {
                                depth += 1
                            }
                        }
                        continue;
                    }
                    if !close
                        && !empty
                        && (matches!(
                            n,
                            "head" | "script" | "style" | "ix:header" | "ix:hidden" | "noscript"
                        ) || attrs.contains("display:none")
                            || attrs.contains("display: none"))
                    {
                        hide = name;
                        depth = 1;
                        continue;
                    }
                    let cell = matches!(n, "td" | "th");
                    if cell
                        && close
                        && let Some(a) = cell_start.take()
                    {
                        row.push((a, out.len()))
                    }
                    if n == "tr" && close && !row.is_empty() {
                        doc.rows.push(std::mem::take(&mut row))
                    }
                    let block = matches!(
                        n,
                        "p" | "div"
                            | "tr"
                            | "table"
                            | "li"
                            | "br"
                            | "hr"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                            | "section"
                            | "pre"
                    );
                    if track_headings {
                        if n == "table" {
                            in_table = if close {
                                in_table.saturating_sub(1)
                            } else {
                                in_table + 1
                            };
                        }
                        if block || cell {
                            if let Some(h) = heading.take()
                                && close
                                && h.tag == n
                                && let Some(found) = h.finish(out.len(), out)
                            {
                                doc.headings.push(found);
                            }
                        } else if let Some(h) = &mut heading {
                            if !close && n == "a" && attr(attrs, "href").is_some() {
                                h.linked = true;
                            }
                            if !empty
                                && matches!(
                                    n,
                                    "span" | "b" | "strong" | "i" | "em" | "u" | "font" | "a"
                                )
                            {
                                if close {
                                    if let Some(at) = h.styles.iter().rposition(|(tag, _)| tag == n)
                                        && at > 0
                                    {
                                        h.styles.truncate(at);
                                    }
                                } else {
                                    let face =
                                        h.styles.last().map_or_else(Face::default, |(_, f)| *f);
                                    h.styles.push((n.into(), face.with_tag(n, attrs)));
                                }
                            }
                        }
                    }
                    if block || cell {
                        if out.ends_with(' ') {
                            out.pop();
                        }
                        if block && out.ends_with('\t') {
                            out.pop();
                        }
                        if !out.is_empty() && !out.ends_with(['\n', '\t']) {
                            out.push(if cell { '\t' } else { '\n' })
                        }
                    }
                    if track_headings
                        && !close
                        && !empty
                        && matches!(
                            n,
                            "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "td" | "th"
                        )
                    {
                        let level = n
                            .strip_prefix('h')
                            .and_then(|v| v.parse::<u8>().ok())
                            .or_else(|| {
                                (attr(attrs, "role") == Some("heading"))
                                    .then(|| attr(attrs, "aria-level")?.parse().ok())
                                    .flatten()
                            });
                        heading = Some(HeadingBlock {
                            start: out.len(),
                            tag: n.into(),
                            level,
                            styles: vec![(n.into(), Face::default().with_tag(n, attrs))],
                            face: None,
                            mixed: false,
                            linked: false,
                            in_table: in_table != 0,
                        });
                    }
                    if cell && !close {
                        cell_start = Some(out.len())
                    }
                    if n == "table" {
                        if close {
                            if let Some(start) = table.take() {
                                doc.tables.push((start, out.len()))
                            }
                        } else {
                            table = Some(out.len())
                        }
                    }
                    if !close {
                        let print_page = paginated
                            && n == "div"
                            && attrs.contains("--position:absolute")
                            && attrs.contains("content-visibility:")
                            && attrs.contains("height:");
                        if (attrs.contains("page-break-") && attrs.contains("always")
                            || print_page
                            || paginated
                                && (attrs.contains("break-before:page")
                                    || attrs.contains("break-before: page")))
                            && doc.breaks.last() != Some(&out.len())
                        {
                            doc.breaks.push(out.len())
                        }
                        if (attrs.contains("id=") || attrs.contains("ID=") || n == "a")
                            && let Some(id) = attr(attrs, "id").or_else(|| attr(attrs, "name"))
                        {
                            doc.ids.entry(id.into()).or_insert(out.len());
                        }
                    }
                    if n == "a" {
                        if close {
                            if let Some((a, id)) = link.take() {
                                doc.links.push((a, out.len(), id))
                            }
                        } else if let Some(id) =
                            attr(attrs, "href").and_then(|h| h.strip_prefix('#'))
                        {
                            link = Some((out.len(), id.to_owned()))
                        }
                    }
                }
            }
        }
        if doc.headings.iter().any(|h| h.in_table) {
            // Some issuers put headings in layout tables (one nonempty cell
            // per row). Do not mistake a bold data column for a caption.
            let range = |a: usize, b: usize| {
                let text = &out[a..b];
                (
                    a + text.len() - text.trim_start().len(),
                    a + text.trim_end().len(),
                )
            };
            let singles: std::collections::HashSet<_> = doc
                .rows
                .iter()
                .filter_map(|row| {
                    let mut cells = row.iter().filter(|&&(a, b)| !out[a..b].trim().is_empty());
                    let &(a, b) = cells.next()?;
                    cells.next().is_none().then(|| range(a, b))
                })
                .collect();
            doc.headings
                .retain(|h| !h.in_table || singles.contains(&range(h.start, h.end)));
        }
        doc
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn broken() {
        let d = Document::parse("<head>ignore</head><P>ok &amp; &#163;<b>!</b><div>next<span <!--");
        assert_eq!(d.text, "ok & £!\nnext");
        assert_eq!(attr("x name='a' id=12", "name"), Some("a"))
    }
    #[test]
    fn huge() {
        let mut h = "<div>".repeat(120_000);
        h.push_str(&"字".repeat(5_000_000));
        h.push('<');
        assert!(Document::parse(&h).text.len() >= 15_000_000)
    }
}
