use crate::*;
use chrono::Utc;
use std::{fmt, fs, path::Path};

#[derive(Debug)]
pub struct UnexpectedSearch {
    reason: &'static str,
    query: String,
    url: String,
}
impl fmt::Display for UnexpectedSearch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unexpected EFTS response: {}", self.reason)
    }
}
impl std::error::Error for UnexpectedSearch {}
impl UnexpectedSearch {
    pub fn output(&self) -> V {
        json!({"status":"unexpected_response","error":true,"failure_reason":self.reason,"query":self.query,"url":self.url,"total":0,"hits":[],"aggregations":{},"ok":false})
    }
}

pub fn search(
    sec: &Sec,
    query: &str,
    forms: Option<String>,
    since: Option<String>,
    until: Option<String>,
    page: usize,
) -> Result<V> {
    let url = search_url(query, forms, since, until, page)?;
    search_response(&sec.get(url.as_str())?, query, url.as_str())
}

fn search_url(
    query: &str,
    forms: Option<String>,
    since: Option<String>,
    until: Option<String>,
    page: usize,
) -> Result<url::Url> {
    ensure!(!query.trim().is_empty(), "empty query");
    let mut url = url::Url::parse("https://efts.sec.gov/LATEST/search-index")?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("q", &format!("\"{query}\""));
        if let Some(forms) = forms.filter(|v| !v.is_empty()) {
            let trimmed = forms
                .split(',')
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(",");
            q.append_pair("forms", &trimmed);
        }
        if since.is_some() || until.is_some() {
            let start = since.unwrap_or("2001-01-01".into());
            let end = until.unwrap_or_else(|| Utc::now().date_naive().to_string());
            ensure!(
                start.parse::<chrono::NaiveDate>()? <= end.parse()?,
                "invalid date window"
            );
            q.append_pair("dateRange", "custom")
                .append_pair("startdt", &start)
                .append_pair("enddt", &end);
        }
        if page > 0 {
            q.append_pair(
                "from",
                &page.checked_mul(100).context("invalid page")?.to_string(),
            );
        }
    }
    Ok(url)
}

fn search_response(body: &str, query: &str, url: &str) -> Result<V> {
    let error = |reason| UnexpectedSearch {
        reason,
        query: query.into(),
        url: url.into(),
    };
    let payload = serde_json::from_str(body).map_err(|_| error("invalid_json"))?;
    let mut out = search_hits(&payload).map_err(error)?;
    out["query"] = query.into();
    out["url"] = url.into();
    Ok(out)
}
fn search_hits(v: &V) -> std::result::Result<V, &'static str> {
    let envelope = v.get("hits").ok_or("missing_hits")?;
    let total = &envelope["total"];
    let n = total["value"]
        .as_u64()
        .or_else(|| total.as_u64())
        .ok_or("invalid_total")?;
    let mut hits = vec![];
    for e in envelope["hits"].as_array().ok_or("invalid_hits")? {
        let src = &e["_source"];
        if !src["adsh"].is_string() {
            return Err("invalid_hit_record");
        }
        hits.push(json!({"cik":s(&src["ciks"][0]),"display_name":s(&src["display_names"][0]),"form":src["root_forms"][0].as_str().unwrap_or(s(&src["form"])),"file_type":s(&src["file_type"]),"file_date":s(&src["file_date"]),"accession":src["adsh"],"score":e["_score"],"sics":arr(&src["sics"])}))
    }
    let mut agg = json!({});
    for (name, val) in fields(&v["aggregations"]) {
        agg[name] = arr(&val["buckets"])
            .iter()
            .map(|b| json!({"key":b["key"],"count":b["doc_count"]}))
            .collect::<Vec<_>>()
            .into()
    }
    Ok(json!({"status":"ok","error":false,"total":n,"hits":hits,"aggregations":agg}))
}
fn read(path: &Path) -> Result<Option<V>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .with_context(|| format!("invalid follow data in {}; not overwritten", path.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("read follow data in {}", path.display())),
    }
}

// Called under the same lock as native follow writes. A native snapshot,
// including an empty one, is authoritative on every subsequent invocation.
fn read_or_import(path: &Path) -> Result<V> {
    if let Some(state) = read(path)? {
        return Ok(state);
    }
    let mut state = json!({"follow_list":[],"tickers":{}});
    let Some(home) = net::home() else {
        return Ok(state);
    };
    let root = home.join(".cache/asset_allocator/edgar");
    let list = read(&root.join("follow_list.json"))?;
    let saved = read(&root.join("follow_state.json"))?;
    if list.is_none() && saved.is_none() {
        return Ok(state);
    }
    if let Some(mut list) = list {
        ensure!(
            list["tickers"].is_array(),
            "invalid legacy follow list; not imported"
        );
        state["follow_list"] = list["tickers"].take();
    }
    if let Some(mut saved) = saved {
        ensure!(
            saved["tickers"].is_object(),
            "invalid legacy follow state; not imported"
        );
        state["tickers"] = saved["tickers"].take();
        if let Some(date) = saved.get("last_checked") {
            state["last_checked"] = date.clone();
        }
    }
    net::atomic(path, &serde_json::to_vec_pretty(&state)?)?;
    Ok(state)
}
#[derive(clap::Args)]
#[group(skip)]
#[command(group(clap::ArgGroup::new("actions").required(true).multiple(false).args(["add","remove","list","check"])))]
pub struct Follow {
    #[arg(long)]
    add: bool,
    #[arg(long)]
    remove: bool,
    #[arg(long)]
    list: bool,
    #[arg(long)]
    check: bool,
    #[arg(long,required_if_eq_any=[("add","true"),("remove","true")])]
    ticker: Option<String>,
    #[arg(long, value_delimiter = ',')]
    forms: Vec<String>,
}
pub fn follow(sec: &Sec, opt: Follow) -> Result<V> {
    let _guard = sec.state_lock()?;
    let path = sec.state.join("follow.json");
    let mut state = read_or_import(&path)?;
    ensure!(
        state["tickers"].is_object() && state["follow_list"].is_array(),
        "invalid follow state; not overwritten"
    );
    let mut list = state["follow_list"].take().as_array().unwrap().clone();
    let result = if opt.list {
        return Ok(json!({"count":list.len(),"follow_list":list}));
    } else if opt.add || opt.remove {
        let ticker = opt
            .ticker
            .context("--ticker required")?
            .trim()
            .to_uppercase();
        ensure!(!ticker.is_empty(), "empty ticker");
        let before = list.len();
        list.retain(|e| e["ticker"] != ticker);
        state["tickers"].as_object_mut().unwrap().remove(&ticker);
        if opt.add {
            let id = company::resolve(sec, &ticker)?;
            let forms = if opt.forms.is_empty() {
                vec!["10-K".into(), "10-Q".into(), "8-K".into()]
            } else {
                opt.forms.iter().map(|v| v.trim().to_uppercase()).collect()
            };
            list.push(json!({"ticker":ticker,"forms":forms,"cik":id}));
            json!({"status":"added","ticker":ticker,"forms":forms,"cik":id})
        } else {
            json!({"status":"removed","ticker":ticker,"removed":before-list.len()})
        }
    } else {
        let mut alerts = vec![];
        let mut errors = vec![];
        let mut moved = vec![];
        for entry in &mut list {
            let ticker = s(&entry["ticker"]).to_string();
            let mut id = company::cik(s(&entry["cik"]))
                .or_else(|| company::cik(s(&state["tickers"][&ticker]["cik"])))
                .unwrap_or_default();
            if let Some((new, since)) = company::successor(&id) {
                moved.push(
                    json!({"ticker":ticker,"from_cik":id,"to_cik":new,"effective_date":since}),
                );
                id = new;
                entry["cik"] = id.clone().into();
            }
            let result = (|| -> Result<_> {
                let mapped = company::resolve(sec, &ticker)?;
                if id.is_empty() {
                    id = mapped;
                } else {
                    ensure!(id == mapped, "ticker now maps to unrelated CIK {mapped}");
                }
                entry["cik"] = id.clone().into();
                company::filings(
                    sec,
                    &id,
                    company::Options {
                        refresh: !sec.offline,
                        ..Default::default()
                    },
                )
            })();
            match result {
                Ok(sub) => {
                    let old = &mut state["tickers"][&ticker];
                    alerts.extend(diff(entry, old, arr(&sub["filings"])))
                }
                Err(e) => errors.push(json!({"ticker":ticker,"cik":id,"error":e.to_string()})),
            }
        }
        state["last_checked"] = Utc::now().to_rfc3339().into();
        let mut result = json!({"alerts":alerts,"count":alerts.len(),"errors":errors});
        if !moved.is_empty() {
            result["moved"] = json!(moved)
        }
        result
    };
    state["follow_list"] = list.into();
    net::atomic(&path, &serde_json::to_vec_pretty(&state)?)?;
    Ok(result)
}
fn diff(entry: &V, state: &mut V, rows: &[V]) -> Vec<V> {
    let mut alerts = vec![];
    let last = s(&state["last_accession"]);
    let date = s(&state["last_date"]);
    let mut first = None;
    for r in rows
        .iter()
        .filter(|r| arr(&entry["forms"]).contains(&r["form"]))
    {
        first.get_or_insert(r);
        if last.is_empty() || last == r["accession"] || s(&r["filing_date"]) < date {
            break;
        }
        alerts.push(json!({"ticker":entry["ticker"],"cik":r["cik"],"form":r["form"],"accession":r["accession"],"filing_date":r["filing_date"],"primary_document":r["primary_document"]}))
    }
    if let Some(r) = first {
        *state = json!({"cik":entry["cik"],"last_accession":r["accession"],"last_form":r["form"],"last_date":r["filing_date"]})
    }
    alerts.reverse();
    alerts
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_false_zero() {
        assert!(search_hits(&json!({"hits":{}})).is_err());
        assert_eq!(
            search_hits(&json!({"hits":{"total":0,"hits":[]}})).unwrap()["total"],
            0
        )
    }
    #[test]
    fn unexpected_search_uses_python_cli_failure_shape() {
        let url = "https://efts.sec.gov/LATEST/search-index?q=%22battery%22";
        let e = search_response(r#"{"unexpected":true}"#, "battery", url).unwrap_err();
        assert_eq!(
            crate::error_output(&e),
            (
                2,
                json!({"status":"unexpected_response","error":true,"failure_reason":"missing_hits","query":"battery","url":url,"total":0,"hits":[],"aggregations":{},"ok":false})
            )
        );
        let e = search_response("not JSON", "battery", url).unwrap_err();
        assert_eq!(crate::error_output(&e).1["failure_reason"], "invalid_json");
        assert_eq!(crate::error_output(&anyhow::anyhow!("offline")).0, 1);
    }
    #[test]
    fn search_forms_are_trimmed_before_url_encoding() {
        let url = search_url("battery", Some(" 10-K , 10-Q, 8-K ".into()), None, None, 0).unwrap();
        assert_eq!(
            url.as_str(),
            "https://efts.sec.gov/LATEST/search-index?q=%22battery%22&forms=10-K%2C10-Q%2C8-K"
        );
    }
    #[test]
    fn baseline_then_oldest_first() {
        let e = json!({"ticker":"TEST","cik":"2","forms":["8-K"]});
        let mut state = V::Null;
        let data = |n: &str| json!({"form":"8-K","accession":n,"filing_date":n,"cik":"2"});
        assert!(diff(&e, &mut state, &[data("1")]).is_empty());
        let rows = [data("3"), data("2"), data("1")];
        assert_eq!(diff(&e, &mut state, &rows)[0]["accession"], "2");
        assert!(diff(&e, &mut state, &rows).is_empty());
    }
}
