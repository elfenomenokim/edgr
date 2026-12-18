//! Read global, undimensioned inline XBRL facts directly from the filing.
use crate::*;
use html::{Token, Tokens, attr};
use html_escape::decode_html_entities as decode;
use std::collections::{HashMap, HashSet};

fn number(raw: &str, attrs: &str) -> Option<V> {
    if attr(attrs, "xsi:nil") == Some("true") {
        return None;
    }
    let fmt = attr(attrs, "format").unwrap_or("").to_lowercase();
    if fmt.contains("zerodash") || fmt.contains("fixed-zero") {
        return Some(json!(0));
    }
    let comma = fmt.contains("commadecimal") || fmt.contains("comma-decimal");
    let value = raw.replace(char::is_whitespace, "");
    let value = if comma {
        value.replace('.', "").replace(',', ".")
    } else {
        value.replace(',', "")
    };
    let (whole, frac) = value.split_once('.').unwrap_or((&value, ""));
    let digits = format!("{whole}{frac}");
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let scale: i32 = attr(attrs, "scale").unwrap_or("0").parse().ok()?;
    let shift = scale.checked_sub(i32::try_from(frac.len()).ok()?)?;
    if !(-100..=100).contains(&shift) {
        return None;
    }
    let sign = if attr(attrs, "sign") == Some("-") {
        "-"
    } else {
        ""
    };
    let literal = format!("{sign}{digits}");
    if let Ok(n) = literal.parse::<i64>()
        && let Ok(k) = u32::try_from(shift)
        && let Some(n) = 10_i64.checked_pow(k).and_then(|p| n.checked_mul(p))
    {
        return Some(n.into());
    }
    let n = format!("{literal}e{shift}").parse::<f64>().ok()?;
    n.is_finite().then(|| json!(n))
}
pub fn facts(body: &str, row: &V) -> V {
    let mut contexts = HashMap::new();
    let mut units = HashMap::new();
    let mut context = None;
    let mut unit = None;
    let mut buf = String::new();
    let mut stack = vec![];
    let mut values = vec![];
    let mut fy = V::Null;
    let mut fp = V::Null;
    for token in Tokens(body) {
        match token {
            Token::Text(t) => {
                if context.is_some() || unit.is_some() || !stack.is_empty() {
                    buf.push_str(&decode(t))
                }
            }
            Token::Tag(name, attrs, close, empty) => {
                let bare = name.rsplit(':').next().unwrap_or("").to_ascii_lowercase();
                if !close {
                    match bare.as_str() {
                        "context" => context = attr(attrs, "id").map(|id| (id, json!({}))),
                        "unit" => unit = attr(attrs, "id").map(|id| (id, Vec::<String>::new())),
                        "explicitmember" | "typedmember" => context = None,
                        "startdate" | "enddate" | "instant" | "measure" => buf.clear(),
                        "nonfraction" | "nonnumeric" if !empty => {
                            if stack.is_empty() {
                                buf.clear()
                            }
                            stack.push((attrs, buf.len()))
                        }
                        _ => (),
                    }
                } else {
                    match bare.as_str() {
                        "startdate" | "enddate" | "instant" => {
                            if let Some((_, v)) = &mut context {
                                v[if bare == "startdate" { "start" } else { "end" }] =
                                    buf.trim().into()
                            }
                        }
                        "context" => {
                            if let Some((id, v)) = context.take()
                                && v["end"].is_string()
                            {
                                contexts.insert(id, v);
                            }
                        }
                        "measure" => {
                            if let Some((_, m)) = &mut unit {
                                m.push(buf.trim().rsplit(':').next().unwrap_or("").to_owned())
                            }
                        }
                        "unit" => {
                            if let Some((id, m)) = unit.take() {
                                units.insert(id, m.join("/"));
                            }
                        }
                        "nonfraction" | "nonnumeric" => {
                            if let Some((a, start)) = stack.pop()
                                && let Some(literal) = buf.get(start..)
                            {
                                let name = attr(a, "name").unwrap_or("");
                                match name {
                                    "dei:DocumentFiscalYearFocus" => {
                                        fy = json!(literal.trim().parse::<i32>().ok())
                                    }
                                    "dei:DocumentFiscalPeriodFocus" => fp = literal.trim().into(),
                                    _ if bare == "nonfraction" => {
                                        if let Some((tax, tag)) = name.split_once(':')
                                            && matches!(tax, "us-gaap" | "ifrs-full")
                                            && let Some(val) = number(literal, a)
                                        {
                                            values.push((
                                                tax,
                                                tag,
                                                attr(a, "contextRef").unwrap_or(""),
                                                attr(a, "unitRef").unwrap_or(""),
                                                val,
                                            ));
                                        }
                                    }
                                    _ => (),
                                }
                            }
                        }
                        _ => (),
                    }
                }
            }
        }
    }
    let mut seen = HashSet::new();
    let mut out = json!({});
    for (tax, tag, id, u, val) in values {
        let (Some(ctx), Some(unit)) = (contexts.get(id), units.get(u)) else {
            continue;
        };
        if !seen.insert((tax, tag, unit, s(&ctx["start"]), s(&ctx["end"]))) {
            continue;
        }
        let mut r = json!({"val":val,"end":ctx["end"],"accn":row["accession"],"form":row["form"],"filed":row["filing_date"],"fy":fy,"fp":fp});
        if !ctx["start"].is_null() {
            r["start"] = ctx["start"].clone()
        }
        let entries = &mut out[tax][tag]["units"][unit];
        if !entries.is_array() {
            *entries = json!([])
        }
        entries.as_array_mut().unwrap().push(r)
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimals() {
        assert_eq!(number("4.475", "scale=\"9\""), Some(json!(4475000000_i64)));
        assert_eq!(
            number("4.590,1", "format='ixt:num-comma-decimal' sign='-'"),
            Some(json!(-4590.1))
        );
        assert!(number("1", "scale='99999999'").is_none())
    }
    #[test]
    fn dimensions() {
        let doc = r#"<x:context id="a"><x:instant>2026-01-01</x:instant></x:context><x:context id="b"><x:explicitMember>Product</x:explicitMember><x:instant>2026-01-01</x:instant></x:context><x:unit id="u"><x:measure>iso:USD</x:measure></x:unit><ix:nonFraction name="us-gaap:Assets" contextRef="b" unitRef="u">1</ix:nonFraction><ix:nonFraction name="us-gaap:Assets" contextRef="a" unitRef="u">2</ix:nonFraction>"#;
        assert_eq!(
            facts(doc, &json!({}))["us-gaap"]["Assets"]["units"]["USD"][0]["val"],
            2
        )
    }
}
