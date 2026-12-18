use crate::*;
use std::collections::HashSet;
pub const ANNUAL: [&str; 5] = ["10-K", "10-KT", "20-F", "20-FT", "40-F"];
pub fn periodic(form: &str) -> bool {
    ANNUAL.contains(&form) || matches!(form, "10-Q" | "10-QT")
}
pub fn cik(input: &str) -> Option<String> {
    let x = input.strip_prefix("CIK").unwrap_or(input);
    (!x.is_empty()
        && x.len() <= 10
        && x.bytes().all(|b| b.is_ascii_digit())
        && !x.trim_start_matches('0').is_empty())
    .then(|| format!("{x:0>10}"))
}
fn links() -> impl Iterator<Item = [String; 4]> {
    include_str!("successions.csv")
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut a = l.split(',');
            Some([
                cik(a.next()?)?,
                cik(a.next()?)?,
                a.next()?.into(),
                a.next()?.into(),
            ])
        })
}
pub fn chain(current: &str) -> Vec<V> {
    let mut out = vec![json!({"cik":current})];
    let mut at = current.to_owned();
    while let Some([_, old, until, evidence]) = links().find(|v| v[0] == at) {
        if out.iter().any(|v| v["cik"] == old) {
            break;
        }
        at = old;
        out.push(json!({"cik":at,"until":until,"evidence":evidence}));
    }
    out
}
pub fn successor(old: &str) -> Option<(String, String)> {
    let mut at = old.to_owned();
    let mut since = String::new();
    let mut seen = HashSet::new();
    while seen.insert(at.clone())
        && let Some([new, _, date, _]) = links().find(|v| v[1] == at)
    {
        at = new;
        since = date
    }
    (!since.is_empty()).then_some((at, since))
}
pub fn lookup(sec: &Sec, ticker: &str, refresh: bool) -> Result<V> {
    let ticker = ticker.trim().to_uppercase();
    let number = cik(&ticker);
    let (data, meta) = sec.json("company_tickers", "company_tickers", refresh, 7.)?;
    let data = if !sec.offline && meta["stale_cache"] == true {
        sec.json("company_tickers", "company_tickers", true, 7.)?.0
    } else {
        data
    };
    let mut matches = vec![];
    for row in data.as_object().context("invalid ticker map")?.values() {
        let symbol = s(&row["ticker"]).trim().to_uppercase();
        if number.is_none() && symbol != ticker {
            continue;
        }
        let Some(id) = cik(&row["cik_str"].to_string().replace('"', "")) else {
            continue;
        };
        if number.as_ref().is_none_or(|n| *n == id) {
            matches.push(json!({"ticker":symbol,"cik":id,"company_name":row["title"]}));
        }
    }
    // Historical symbols are fallback only: never override a current reassignment.
    let mut historical = false;
    if matches.is_empty() && number.is_none() {
        for line in include_str!("historical.tsv").lines() {
            let mut cells = line.splitn(3, '\t');
            if cells.next() != Some(ticker.as_str()) {
                continue;
            }
            if let (Some(id), Some(name)) = (cells.next().and_then(cik), cells.next()) {
                matches.push(json!({"ticker":ticker,"cik":id,"company_name":name}));
                historical = true;
            }
        }
    }
    let (status, id) = if matches.is_empty() {
        ("missing", "")
    } else if matches.iter().any(|r| r["cik"] != matches[0]["cik"]) {
        ("ambiguous", "")
    } else {
        ("ok", s(&matches[0]["cik"]))
    };
    let mut out = json!({"ticker":ticker,"status":status,"cik":id,"matches":matches});
    if historical {
        out["warnings"] = json!([
            "historical SEC ticker (2026-10-05); absent from the current directory, confirm CIK before use"
        ]);
        out["historical"] = true.into()
    }
    Ok(out)
}
pub fn resolve(sec: &Sec, ticker: &str) -> Result<String> {
    if let Some(id) = cik(&ticker.to_uppercase()) {
        return Ok(id);
    }
    let v = lookup(sec, ticker, false)?;
    if v["historical"] == true {
        eprintln!("{ticker}: {} ({})", s(&v["warnings"][0]), s(&v["cik"]))
    }
    ensure!(
        v["status"] == "ok",
        "{ticker}: SEC ticker {}",
        s(&v["status"])
    );
    Ok(s(&v["cik"]).into())
}
fn rows(data: &V, id: &str) -> Result<Vec<V>> {
    let cols = [
        ("form", "form"),
        ("filing_date", "filingDate"),
        ("report_date", "reportDate"),
        ("accession", "accessionNumber"),
        ("primary_document", "primaryDocument"),
        ("items", "items"),
        ("is_inline_ixbrl", "isInlineXBRL"),
    ];
    ensure!(
        data["form"].is_array() && data["accessionNumber"].is_array(),
        "invalid SEC submissions schema"
    );
    let n = cols
        .iter()
        .map(|(_, k)| arr(&data[k]).len())
        .max()
        .unwrap_or_default();
    Ok((0..n)
        .map(|i| {
            let mut row = json!({"cik":id});
            for (field, col) in cols {
                row[field] = data[col].get(i).cloned().unwrap_or_else(|| {
                    if field == "is_inline_ixbrl" {
                        V::Null
                    } else {
                        json!("")
                    }
                })
            }
            row
        })
        .collect())
}
pub fn url(r: &V) -> Result<String> {
    let id = cik(s(&r["cik"])).context("invalid CIK")?;
    let acc = s(&r["accession"]).replace('-', "");
    let doc = s(&r["primary_document"]);
    ensure!(
        acc.len() == 18
            && acc.bytes().all(|b| b.is_ascii_digit())
            && !doc.is_empty()
            && doc.split('/').all(|p| !matches!(p, "" | "." | "..")
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))),
        "invalid accession or primary document"
    );
    Ok(format!(
        "https://www.sec.gov/Archives/edgar/data/{}/{acc}/{doc}",
        id.trim_start_matches('0')
    ))
}
#[derive(Default)]
pub struct Options<'a> {
    pub refresh: bool,
    pub all: bool,
    pub max: usize,
    pub since: &'a str,
    pub ttl: Option<f64>,
    pub fresh: bool,
}
pub fn filings(sec: &Sec, ticker: &str, opt: Options<'_>) -> Result<V> {
    let id = resolve(sec, ticker)?;
    let mut output = json!({"ticker":ticker.to_uppercase(),"cik":id});
    let mut regs = chain(&id);
    let mut windows = vec![];
    let mut seen = HashSet::new();
    let mut all = vec![];
    for (index, reg) in regs.iter_mut().enumerate() {
        let code = s(&reg["cik"]).to_owned();
        let key = format!("CIK{code}");
        let ttl = opt.ttl.unwrap_or(7.);
        let load = |refresh| sec.json("submissions", &key, refresh, ttl);
        let (mut data, mut meta) = load(opt.refresh)?;
        if opt.fresh && !sec.offline && meta["stale_cache"] == true {
            (data, meta) = load(true)?
        }
        if index == 0 {
            add_cache(&mut output, meta);
        }
        reg["name"] = data["name"].clone();
        let until = s(&reg["until"]);
        let mut list = rows(&data["filings"]["recent"], &code)?;
        let files = arr(&data["filings"]["files"]);
        let n = list.len();
        let oldest = |list: &[V]| {
            list.iter()
                .map(|r| s(&r["filing_date"]))
                .filter(|x| !x.is_empty())
                .min()
                .unwrap_or("")
                .to_owned()
        };
        let recent = oldest(&list);
        let available = files.len();
        let loaded = if !opt.all {
            0
        } else if opt.max == 0 {
            available
        } else {
            available.min(opt.max)
        };
        for file in files.iter().take(loaded) {
            let page = sec
                .json(
                    "submissions",
                    s(&file["name"]).trim_end_matches(".json"),
                    opt.refresh,
                    ttl,
                )?
                .0;
            list.extend(rows(
                page.pointer("/filings/recent").unwrap_or(&page),
                &code,
            )?)
        }
        let first = oldest(&list);
        let truncated = available > loaded
            && if opt.since.is_empty() {
                opt.all || n >= 1000
            } else {
                opt.since < first.as_str()
            };
        windows.push(json!({"cik":code,"all_pages":opt.all,"max_pages":opt.max,"available_page_count":available,"loaded_page_count":loaded,"recent_row_count":n,"oldest_in_recent":recent,"oldest_loaded":first,"recent_window_full":n>=1000,"truncated":truncated,"truncation_reason":if !truncated{""}else if opt.all{"older_submission_pages_available_beyond_max_pages"}else{"older_submission_pages_available_but_not_loaded"}}));
        for r in list {
            let date = s(&r["filing_date"]);
            let end = s(&r["report_date"]);
            let acc = s(&r["accession"]);
            if !until.is_empty()
                && date >= until
                && !(periodic(s(&r["form"]).trim_end_matches("/A"))
                    && !end.is_empty()
                    && end < until)
            {
                continue;
            }
            if acc.is_empty() || seen.insert(acc.to_owned()) {
                all.push(r)
            }
        }
    }
    all.sort_by(|a, b| {
        s(&b["filing_date"])
            .cmp(s(&a["filing_date"]))
            .then_with(|| s(&b["accession"]).cmp(s(&a["accession"])))
    });
    let mut page = windows
        .iter()
        .find(|w| w["truncated"] == true)
        .unwrap_or(&windows[0])
        .clone();
    if regs.len() > 1 {
        page["registrants"] = windows.into()
    } else if page["available_page_count"] == page["loaded_page_count"]
        && let Some(notice) = all
            .iter()
            .rev()
            .find(|r| matches!(s(&r["form"]), "8-K12B" | "8-K12G3"))
        && !all
            .iter()
            .any(|r| periodic(s(&r["form"])) && s(&r["filing_date"]) < s(&notice["filing_date"]))
    {
        output["succession_unreviewed"] = json!({"accession":notice["accession"],"filing_date":notice["filing_date"],"message":"this registrant succeeded another one; earlier filings may be missing"});
    }
    output["truncated"] = page["truncated"].clone();
    output["pagination"] = page;
    output["registrants"] = regs.into();
    output["count"] = all.len().into();
    output["filings"] = all.into();
    Ok(output)
}
pub fn add_cache(v: &mut V, meta: V) {
    for k in ["from_cache", "fetched_at_utc", "stale_cache"] {
        v[k] = meta[k].clone()
    }
    v["cache"] = meta;
}
pub fn annual(sub: &V) -> V {
    arr(&sub["filings"]).iter().find(|r|ANNUAL.contains(&s(&r["form"]))).map_or(V::Null,|r|json!({"form":r["form"],"period_end":r["report_date"],"filed":r["filing_date"],"accession":r["accession"],"cik":r["cik"]}))
}
pub fn select<'a>(sub: &'a V, form: &str, accession: Option<&str>) -> Result<&'a V> {
    arr(&sub["filings"])
        .iter()
        .find(|r| {
            s(&r["form"]).eq_ignore_ascii_case(form)
                && accession.is_none_or(|a| a == r["accession"])
        })
        .with_context(|| {
            format!(
                "no matching {form} for {}; latest annual: {}",
                s(&sub["ticker"]),
                annual(sub)
            )
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn successor_chain() {
        assert_eq!(chain("0001730168")[2]["cik"], "0001441634");
        assert_eq!(successor("0001441634").unwrap().0, "0001730168");
    }
    #[test]
    fn shapes() {
        assert_eq!(
            rows(&json!({"form":["10-K"],"accessionNumber":[]}), "1").unwrap()[0]["accession"],
            ""
        );
        assert!(
            url(&json!({"cik":"1","accession":"000000000000000000","primary_document":"../x"}))
                .is_err()
        )
    }
}
