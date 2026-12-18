use crate::*;
use html::Document;
use std::fmt::Write;

fn items(text: &str) -> V {
    let mut result = json!({});
    let re = re!(r"(?im)^[ \t]*items?\s+(\d{1,2}\.\d{2})\b");
    let mut marks = vec![];
    for c in re.captures_iter(text) {
        let Some(full) = c.get(0) else { continue };
        if marks
            .last()
            .is_some_and(|(_, key): &(usize, &str)| *key == &c[1])
        {
            continue;
        }
        marks.push((full.start(), c.get(1).unwrap().as_str()));
    }
    let end = re!(r"(?im)^signatures?[ \t]*$")
        .find_iter(text)
        .last()
        .map_or(text.len(), |m| m.start());
    marks.push((end, ""));
    for pair in marks.windows(2) {
        let ((a, key), (b, _)) = (pair[0], pair[1]);
        if let Some(t) = text.get(a..b)
            && t.len() > s(&result[key]).len()
        {
            result[key] = t.trim().into()
        }
    }
    result
}
fn tables(doc: &Document) -> Vec<V> {
    doc.tables
        .iter()
        .filter_map(|&(a, b)| {
            let rows: Vec<Vec<&str>> = doc
                .rows
                .iter()
                .filter(|row| row.first().is_some_and(|(p, _)| *p >= a && *p < b))
                .map(|row| {
                    row.iter()
                        .map(|&(x, y)| doc.text.get(x..y).unwrap_or("").trim())
                        .collect()
                })
                .collect();
            if rows.len() < 2
                || !rows.iter().any(|row| {
                    row.len() >= 2 && row.iter().any(|v| v.bytes().any(|b| b.is_ascii_digit()))
                })
            {
                return None;
            }
            let context = &doc.text[doc.text.ceil_char_boundary(a.saturating_sub(220))..a];
            Some(json!({"context":context.trim(),"rows":rows}))
        })
        .collect()
}
pub fn events(sec: &Sec, ticker: &str, accession: Option<&str>, earnings: bool) -> Result<V> {
    let sub = company::filings(sec, ticker, Default::default())?;
    let r = arr(&sub["filings"])
        .iter()
        .find(|r| {
            matches!(s(&r["form"]), "8-K" | "8-K/A")
                && accession.is_none_or(|a| r["accession"] == a)
                && (!earnings || s(&r["items"]).contains("2.02"))
        })
        .context("no matching 8-K in the recent window")?;
    let url = company::url(r)?;
    let acc = s(&r["accession"]);
    let body = sec.document(acc, &url, false)?;
    let doc = Document::parse(&body);
    let mut out = json!({"filing":r,"filing_url":url,"items":items(&doc.text),"exhibit":null,"tables":[],"warnings":[]});
    if fields(&out["items"]).next().is_none() {
        out["warnings"] = json!(["no labelled 8-K items found"])
    }
    if earnings || s(&r["items"]).contains("2.02") {
        let files = archive::list(sec, acc, &url)?;
        if let Some(f) = files
            .iter()
            .find(|f| matches!(f.kind.as_str(), "EX-99.1" | "EX-99.01" | "EX-99"))
        {
            let (src, html) = archive::read(sec, acc, &url, &f.file)?;
            out["exhibit"] = json!({"url":src,"type":f.kind,"description":f.description});
            out["tables"] = tables(&Document::parse(&html)).into();
            if arr(&out["tables"]).is_empty() {
                out["warnings"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!("no numeric tables in exhibit"))
            }
        } else {
            out["warnings"]
                .as_array_mut()
                .unwrap()
                .push(json!("no HTML exhibit 99.1"))
        }
    }
    Ok(out)
}

pub fn markdown(doc: &Document) -> String {
    let mut out = String::new();
    let mut lines = doc.text.lines().peekable();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if line.is_empty()
            || line.eq_ignore_ascii_case("table of contents")
            || re!(r"^\d{1,3}$").is_match(line)
        {
            continue;
        }
        if line.contains('\t') {
            let mut table = vec![line];
            while lines.peek().is_some_and(|l| l.contains('\t')) {
                table.push(lines.next().unwrap().trim())
            }
            let width = table
                .iter()
                .map(|l| l.split('\t').count())
                .max()
                .unwrap_or(1);
            if width <= 64 {
                for (i, r) in table.iter().enumerate() {
                    let mut cells: Vec<_> = r
                        .split('\t')
                        .map(|s| s.trim().replace('|', "\\|"))
                        .collect();
                    cells.resize(width, String::new());
                    let _ = writeln!(out, "| {} |", cells.join(" | "));
                    if i == 0 {
                        let _ = writeln!(out, "|{}", " --- |".repeat(width));
                    }
                }
                out.push('\n')
            } else {
                out.push_str(&table.join("\n"));
                out.push_str("\n\n")
            }
        } else {
            if re!(r"(?i)^(?:part [iv]+\b|items?\s*\d|signatures?$|risk factors$|management.s discussion and analysis)").is_match(line)&&line.len()<180{out.push_str("## ")}
            let _ = writeln!(out, "{}\n", line.replace('<', "&lt;").replace('>', "&gt;"));
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuts_signature() {
        let text = "Item 2.02 Results\nIncome\nItem 9.01\nExhibit\nSIGNATURES\nSigned";
        let v = items(text);
        assert_eq!(v["9.01"], "Item 9.01\nExhibit")
    }
    #[test]
    fn numeric_rows() {
        let doc = Document::parse(
            "<table><tr><th>Sales</th><th>Year</th></tr><tr><td>Net</td><td>10</td></tr></table>",
        );
        assert_eq!(tables(&doc)[0]["rows"][1][1], "10");
        assert!(markdown(&doc).contains("| Net | 10 |"));
    }
}
