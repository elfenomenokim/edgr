//! Form 40-F can contain the reports or include them as separate EX-99s.
use crate::*;
use html::Document;
use std::collections::HashMap;
const NAMES: [&str; 3] = ["annual_information_form", "financial_statements", "mdna"];
fn identify(line: &str) -> Option<&'static str> {
    let t = line.trim();
    if re!(r"(?i)\bannual information form\b|\bAIF\b").is_match(t) {
        Some(NAMES[0])
    } else if re!(r"(?i)\bmanagement.s discussion and analysis\b|\bmd&a\b").is_match(t) {
        Some(NAMES[2])
    } else if re!(
        r"(?i)\b(?:audited|consolidated)(?: annual| consolidated)? financial statements\b"
    )
    .is_match(t)
    {
        Some(NAMES[1])
    } else {
        None
    }
}
fn inline(text: &str) -> HashMap<&'static str, &str> {
    let mut heads = vec![];
    for m in re!(r"(?im)^(?:annual information form|(?:audited |consolidated )?(?:annual )?financial statements|management.s discussion and analysis|additional disclosure|exhibit index|signatures?)\.?[ \t]*$").find_iter(text){
 let key=identify(m.as_str());if let Some(&(old,p))=heads.last()&&key==old&&m.start()-p<500{continue}
 heads.push((key,m.start()))
 }
    heads.push((None, text.len()));
    let mut found = HashMap::new();
    for w in heads.windows(2) {
        if let Some(k) = w[0].0
            && w[1].1 - w[0].1 > 8000
        {
            found.insert(k, text[w[0].1..w[1].1].trim());
        }
    }
    found
}
pub fn extract(sec: &Sec, d: &Document, meta: &V, wanted: &[String]) -> Result<V> {
    let src = s(&meta["filing_url"]);
    let acc = s(&meta["accession"]);
    let mut sections = json!({});
    let mut status = json!({});
    let mut unavailable = json!({});
    let mut warnings = vec![];
    let mut methods = json!({});
    let mut bodies = HashMap::new();
    let mut pointers = json!({});
    for (key, body) in inline(&d.text) {
        bodies.insert(key, (body.to_string(), src.to_string(), "40-F".to_owned()));
    }
    if bodies.len() < 3 && !src.is_empty() {
        match archive::list(sec, acc, src) {
            Ok(files) => {
                let mut matches = HashMap::<_, Vec<_>>::new();
                for f in &files {
                    if !f.kind.starts_with("EX-99") {
                        continue;
                    }
                    if let Some(key) = identify(&f.description) {
                        matches.entry(key).or_default().push(f)
                    }
                }
                for (k, files) in matches {
                    if files.len() != 1 || bodies.contains_key(k) {
                        continue;
                    }
                    let f = files[0];
                    pointers[k] = f.description.clone().into();
                    if !wanted.is_empty() && !wanted.iter().any(|x| x == k) {
                        continue;
                    }
                    match archive::read(sec, acc, src, &f.file) {
                        Ok((url, html)) => {
                            let body = Document::parse(&html).text;
                            if body.len() > 4000 {
                                bodies.insert(k, (body, url, f.kind.clone()));
                            }
                        }
                        Err(e) => warnings.push(format!("{}: {e}", f.kind)),
                    }
                }
            }
            Err(e) => warnings.push(format!("exhibit index: {e}")),
        }
    }
    let mut degraded = false;
    for n in NAMES {
        if !wanted.is_empty() && !wanted.iter().any(|x| x == n) {
            continue;
        }
        if let Some((body, url, kind)) = bodies.remove(n) {
            let method = if kind == "40-F" {
                "heading_scan"
            } else {
                "reference"
            };
            sections[n] = body.trim().into();
            methods[n] = method.into();
            status[n] = json!({"state":"ok","method":method,"confidence":0.85,"chars":body.trim().chars().count(),"notes":["annual Canadian disclosure"],"source":{"url":url,"document":kind,"part":n}});
        } else if pointers[n].is_string() {
            status[n] = json!({"state":"pointer","notes":["exhibit text unavailable"]});
            unavailable[n] = "pointer_to_other_text".into()
        } else {
            degraded = true;
            status[n] = json!({"state":"missing","notes":["no unique report heading or labelled exhibit found"]});
            unavailable[n] = "unavailable_due_to_degraded_extraction".into()
        }
    }
    for n in wanted {
        if !NAMES.contains(&n.as_str()) {
            unavailable[n] = "unsupported_section_name".into()
        }
    }
    let count = fields(&sections).count();
    if count == 0 && wanted.is_empty() {
        sections["_whole_doc"] = d.text.clone().into()
    }
    let parser = concat!("edgr-", env!("CARGO_PKG_VERSION"));
    Ok(
        json!({"sections":sections,"section_status":status,"section_pointers":pointers,"section_unavailable":unavailable,"warnings":warnings,"section_parser":parser,"cache_scope":{"full_sections":wanted.is_empty()},"meta":{"parser":parser,"form_type":"40-F","section_count":count,"section_methods":methods,"status":if degraded{"degraded"}else{"ok"}}}),
    )
}
