//! Attachments are only fetched from the same accession directory.
use crate::*;
use html::{Document, Token, Tokens, attr};
#[derive(Clone)]
pub struct Attachment {
    pub kind: String,
    pub file: String,
    pub description: String,
}
pub fn list(sec: &Sec, accession: &str, url: &str) -> Result<Vec<Attachment>> {
    let root = url.rsplit_once('/').context("missing archive directory")?.0;
    let page = sec.document(
        &format!("{accession}.index"),
        &format!("{root}/{accession}-index.htm"),
        false,
    )?;
    let mut result = vec![];
    for row in re!(r"(?is)<tr\b[^>]*>.*?</tr>").find_iter(&page) {
        let doc = Document::parse(row.as_str());
        let cells: Vec<_> = doc.text.trim().split('\t').map(str::trim).collect();
        let Some(kind) = cells.iter().rev().find(|v| {
            v.starts_with("EX-")
                || v.eq_ignore_ascii_case("INFORMATION TABLE")
                || v.eq_ignore_ascii_case("NPORT-P")
        }) else {
            continue;
        };
        let Some(file) = Tokens(row.as_str()).find_map(|t| match t {
            Token::Tag(n, a, false, _) if n.eq_ignore_ascii_case("a") => {
                attr(a, "href").and_then(|v| v.rsplit('/').next())
            }
            _ => None,
        }) else {
            continue;
        };
        if !file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || !matches!(file.rsplit('.').next(), Some("htm" | "html" | "xml"))
        {
            continue;
        }
        if !result.iter().any(|e: &Attachment| e.file == file) {
            result.push(Attachment {
                kind: kind.to_string(),
                file: file.into(),
                description: cells.get(1).unwrap_or(&"").to_string(),
            })
        }
    }
    Ok(result)
}
pub fn read(sec: &Sec, accession: &str, url: &str, file: &str) -> Result<(String, String)> {
    let root = url.rsplit_once('/').context("missing archive directory")?.0;
    let src = format!("{root}/{file}");
    let body = sec.document(&format!("{accession}.{file}"), &src, false)?;
    Ok((src, body))
}
