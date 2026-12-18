//! Period selection is per tag, currency and period end. The first six tag
//! priorities follow EdgarTools synonym groups via the reference CLI (NOTICE).
use crate::*;
use chrono::{Days, NaiveDate, Utc};
use company::{ANNUAL, Options, periodic};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub type Metric = (&'static str, &'static [&'static str]);
pub const METRICS: &[Metric] = &[
    (
        "revenue",
        &[
            "Revenues",
            "RegulatedAndUnregulatedOperatingRevenue",
            "RevenueFromContractWithCustomerExcludingAssessedTax",
            "RevenueFromContractWithCustomerIncludingAssessedTax",
            "Revenue",
            "SalesRevenueNet",
            "SalesRevenueGoodsNet",
            "RevenuesNetOfInterestExpense",
            "RevenueFromContractsWithCustomers",
        ],
    ),
    (
        "net_income",
        &[
            "NetIncomeLoss",
            "ProfitLossAttributableToOwnersOfParent",
            "ProfitLoss",
        ],
    ),
    (
        "operating_income",
        &["OperatingIncomeLoss", "ProfitLossFromOperatingActivities"],
    ),
    (
        "eps_diluted",
        &[
            "EarningsPerShareDiluted",
            "DilutedEarningsLossPerShare",
            "EarningsPerShareBasicAndDiluted",
        ],
    ),
    (
        "operating_cash_flow",
        &[
            "NetCashProvidedByUsedInOperatingActivities",
            "NetCashProvidedByUsedInOperatingActivitiesContinuingOperations",
            "CashFlowsFromUsedInOperatingActivities",
        ],
    ),
    (
        "capital_expenditure",
        &[
            "PaymentsToAcquirePropertyPlantAndEquipment",
            "PaymentsToAcquireProductiveAssets",
            "PurchaseOfPropertyPlantAndEquipmentClassifiedAsInvestingActivities",
            "PaymentsToAcquireOtherPropertyPlantAndEquipment",
            "PaymentsForCapitalImprovements",
        ],
    ),
];
const TAX: [&str; 2] = ["us-gaap", "ifrs-full"];

fn date(t: &str) -> Option<NaiveDate> {
    t.parse().ok()
}
fn days(a: &str, b: &str) -> Option<i64> {
    Some((date(b)? - date(a)?).num_days())
}
fn year(n: i64) -> bool {
    (340..=385).contains(&n)
}
fn quarter(n: i64) -> bool {
    (70..=130).contains(&n)
}
fn base(r: &V) -> &str {
    s(&r["form"]).trim_end_matches("/A")
}
fn merge(facts: &mut V, source: &mut V, id: &str, until: &str) {
    let Some(taxes) = source.as_object_mut() else {
        return;
    };
    for (tax, tags) in taxes {
        let Some(tags) = tags.as_object_mut() else {
            continue;
        };
        for (tag, node) in tags {
            let target = &mut facts[tax][tag];
            let mut units = node["units"].take();
            if target.is_null() {
                *target = node.take();
                target["units"] = json!({})
            }
            let Some(map) = units.as_object_mut() else {
                continue;
            };
            for (unit, values) in map {
                let dest = &mut target["units"][unit];
                if dest.is_null() {
                    *dest = json!([])
                }
                let seen: HashSet<_> = arr(dest)
                    .iter()
                    .map(|r| [r["accn"].clone(), r["start"].clone(), r["end"].clone()])
                    .collect();
                if let Some(rows) = values.as_array_mut() {
                    for mut row in rows.drain(..) {
                        if !row.is_object()
                            || (!until.is_empty() && s(&row["end"]) >= until)
                            || (!seen.is_empty()
                                && seen.contains(&[
                                    row["accn"].clone(),
                                    row["start"].clone(),
                                    row["end"].clone(),
                                ]))
                        {
                            continue;
                        }
                        row["cik"] = id.into();
                        dest.as_array_mut().unwrap().push(row)
                    }
                }
            }
        }
    }
}
fn coverage(facts: &V) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for tax in TAX {
        for (_, n) in fields(&facts[tax]) {
            for (_, values) in fields(&n["units"]) {
                for r in arr(values) {
                    *out.entry(s(&r["accn"])).or_default() += 1
                }
            }
        }
    }
    out.into_iter().map(|(k, v)| (k.into(), v)).collect()
}
fn companyfacts(sec: &Sec, id: &str, refresh: bool, ttl: f64) -> Result<(V, V)> {
    let (body, cache) = sec.json("companyfacts", &format!("CIK{id}"), refresh, ttl)?;
    ensure!(body["facts"].is_object(), "invalid companyfacts for {id}");
    Ok((body, cache))
}

fn load(sec: &Sec, id: &str, refresh: bool, ttl: f64, fresh: bool) -> Result<(V, V, V)> {
    let mut all = json!({});
    let mut name = V::Null;
    let mut root = V::Null;
    for reg in company::chain(id) {
        let code = s(&reg["cik"]);
        let (mut v, mut meta) = companyfacts(sec, code, refresh, ttl)?;
        if fresh && !sec.offline && meta["stale_cache"] == true {
            (v, meta) = companyfacts(sec, code, true, ttl)?
        }
        if code == id {
            name = v["entityName"].take();
            root = meta
        }
        merge(&mut all, &mut v["facts"], code, s(&reg["until"]));
    }
    Ok((all, root, name))
}
fn latest(node: &V) -> &str {
    fields(&node["units"])
        .flat_map(|(_, v)| arr(v))
        .map(|r| s(&r["end"]))
        .max()
        .unwrap_or("")
}
fn values(node: &V) -> HashSet<(&str, &str, &str, String)> {
    fields(&node["units"])
        .flat_map(|(k, v)| {
            arr(v)
                .iter()
                .filter(|r| r["val"].as_f64().is_some_and(|n| n != 0.))
                .map(|r| {
                    (
                        k.as_str(),
                        s(&r["start"]),
                        s(&r["end"]),
                        r["val"].to_string(),
                    )
                })
        })
        .collect()
}
fn substitute(facts: &V, name: &str, since: &str) -> V {
    if let Some((_, group)) = METRICS.iter().find(|(_, g)| g.contains(&name)) {
        for &tag in *group {
            for tax in TAX {
                let end = latest(&facts[tax][tag]);
                if tag != name && end >= since {
                    return json!({"tag":tag,"taxonomy":tax,"last_value_end":end,"basis":"same line item"});
                }
            }
        }
        return V::Null;
    }
    let Some(old) = TAX.iter().find_map(|t| facts[t].get(name)) else {
        return V::Null;
    };
    let old = values(old);
    let mut best = 1;
    let mut result = V::Null;
    for tax in TAX {
        for (tag, node) in fields(&facts[tax]) {
            let end = latest(node);
            if tag == name || end < since {
                continue;
            }
            let n = values(node).intersection(&old).count();
            if n > best {
                best = n;
                result = json!({"tag":tag,"taxonomy":tax,"last_value_end":end,"basis":format!("same value in {n} earlier periods")})
            }
        }
    }
    result
}
pub fn facts(
    sec: &Sec,
    ticker: &str,
    concept: Option<String>,
    raw: bool,
    refresh: bool,
    ttl: f64,
) -> Result<V> {
    let id = company::resolve(sec, ticker)?;
    let mut out =
        json!({"ticker":ticker.to_uppercase(),"cik":id,"registrants":company::chain(&id)});
    if raw {
        let (body, cache) = companyfacts(sec, &id, refresh, ttl)?;
        out["companyfacts"] = body;
        company::add_cache(&mut out, cache);
        return Ok(out);
    }
    let (mut facts, cache, name) = load(sec, &id, refresh, ttl, false)?;
    company::add_cache(&mut out, cache);
    if let Some(n) = concept {
        let sub = company::filings(
            sec,
            ticker,
            Options {
                refresh,
                ..Default::default()
            },
        )?;
        let annual = company::annual(&sub);
        let end = fields(&facts)
            .map(|(_, v)| latest(&v[&n]))
            .max()
            .unwrap_or("");
        let mut status = json!({"last_value_end":end,"latest_annual_filing":annual,"current":null});
        if let Some(since) = date(s(&annual["period_end"]))
            .and_then(|d| d.checked_sub_days(Days::new(7)))
            .map(|d| d.to_string())
        {
            let have = coverage(&facts);
            let gaps: Vec<_> = arr(&sub["filings"])
                .iter()
                .filter(|r| {
                    periodic(s(&r["form"]))
                        && s(&r["report_date"]) >= since.as_str()
                        && have.get(s(&r["accession"])).copied().unwrap_or_default() < 10
                })
                .map(|r| &r["accession"])
                .collect();
            if !gaps.is_empty() {
                status["filings_not_in_companyfacts"] = json!(gaps)
            }
            status["current"] = (end >= since.as_str()).into();
            if status["current"] == false {
                let replacement = substitute(&facts, &n, &since);
                let hint = if replacement.is_null() {
                    "no replacement confirmed; check the filing".into()
                } else {
                    format!("now reported as {}", s(&replacement["tag"]))
                };
                let message = format!(
                    "{n}: last value {end}, latest annual period {}; {hint}",
                    s(&annual["period_end"])
                );
                status["message"] = message.clone().into();
                status["tag_in_use"] = replacement;
                eprintln!("[edgar-facts] {message}");
            }
        } else {
            status["message"] = "no annual report found to compare with".into()
        }
        let tax = TAX
            .into_iter()
            .chain(fields(&facts).map(|(t, _)| t.as_str()))
            .find(|t| facts[*t].get(&n).is_some())
            .with_context(|| format!("concept {n} not found; {}", s(&status["message"])))?
            .to_owned();
        out["data"] = facts[&tax][&n].take();
        out["concept"] = n.into();
        out["taxonomy"] = tax.into();
        out["concept_status"] = status;
    } else {
        out["entity_name"] = name;
        let keys = |v: &V| json!(fields(v).map(|(k, _)| k).collect::<Vec<_>>());
        out["concepts"] = keys(&facts["us-gaap"]);
        out["concept_count"] = arr(&out["concepts"]).len().into();
        if out["concept_count"] == 0 {
            for (tax, n) in fields(&facts) {
                out["other_taxonomies"][tax] = keys(n)
            }
        }
    }
    Ok(out)
}
pub fn rows<'a>(facts: &'a V, tag: &str, unit: &str) -> impl Iterator<Item = &'a V> {
    TAX.into_iter()
        .flat_map(move |tax| arr(&facts[tax][tag]["units"][unit]))
        .filter(|r| periodic(base(r)) && r["val"].is_number() && r["end"].is_string())
}
fn currency(facts: &V) -> Option<&str> {
    let mut cnt = HashMap::new();
    let mut order = vec![];
    for (_, tags) in &METRICS[..2] {
        for &tag in *tags {
            for tax in TAX {
                for (unit, rs) in fields(&facts[tax][tag]["units"]) {
                    if unit.len() != 3 || !unit.bytes().all(|b| b.is_ascii_uppercase()) {
                        continue;
                    }
                    if !cnt.contains_key(unit.as_str()) {
                        order.push(unit.as_str())
                    }
                    let set = cnt.entry(unit.as_str()).or_insert_with(HashSet::new);
                    for r in arr(rs) {
                        if periodic(base(r)) && r["start"].is_string() && r["val"].is_number() {
                            set.insert((s(&r["start"]), s(&r["end"])));
                        }
                    }
                }
            }
        }
    }
    order
        .into_iter()
        .rev()
        .filter(|k| !cnt[k].is_empty())
        .max_by_key(|k| cnt[k].len())
}
type Labels<'a> = HashMap<&'a str, (i64, &'a str)>;
fn labels<'a>(all: &[&'a V]) -> Labels<'a> {
    let mut latest = HashMap::new();
    for r in all {
        let end = s(&r["end"]);
        let val = latest.entry(s(&r["accn"])).or_insert("");
        *val = end.max(*val)
    }
    let mut known = BTreeMap::new();
    for r in all {
        let end = s(&r["end"]);
        let annual = ANNUAL.contains(&base(r));
        let Some(fy) = r["fy"].as_i64() else { continue };
        if end != latest[s(&r["accn"])]
            || !r["fp"].is_string()
            || (annual && !days(s(&r["start"]), end).is_some_and(year))
        {
            continue;
        }
        let fp = if annual { "FY" } else { s(&r["fp"]) };
        let stamp = (s(&r["filed"]), fy, fp);
        let entry = known.entry(end).or_insert(stamp);
        if stamp.0 < entry.0 {
            *entry = stamp
        }
    }
    let mut labels: Labels = known.iter().map(|(&d, &(_, y, p))| (d, (y, p))).collect();
    for r in all {
        let end = s(&r["end"]);
        if labels.contains_key(end) {
            continue;
        }
        if let Some((_, &(_, y, p))) = known
            .iter()
            .find(|(k, _)| days(end, k).is_some_and(|d| (358..=372).contains(&d)))
        {
            labels.insert(end, (y - 1, p));
        }
    }
    labels
}
fn fiscal(labels: &Labels, end: &str, q: bool) -> V {
    let Some(&(y, p)) = labels.get(end) else {
        return V::Null;
    };
    if q {
        format!("{} FY{y}", if p == "FY" { "Q4" } else { p }).into()
    } else {
        format!("FY{y}").into()
    }
}
fn entry(r: &V, tag: &str, unit: &str, label: V) -> V {
    let mut v = json!({"value":r["val"],"unit":unit,"start":r["start"],"end":r["end"],"fiscal":label,"tag":tag,"form":r["form"],"accession":r["accn"],"filed":r["filed"],"cik":r["cik"],"derived":null});
    if tag == "ProfitLoss" {
        v["note"] = "includes noncontrolling interests".into()
    }
    if tag == "NetCashProvidedByUsedInOperatingActivitiesContinuingOperations" {
        v["note"] = "continuing operations only".into()
    }
    v
}
fn reported(rows: &[&V], tag: &str, unit: &str, label: V) -> V {
    let first = rows[0];
    let mut v = entry(rows[rows.len() - 1], tag, unit, label);
    if first["val"] != v["value"] {
        v["first_reported"] =
            json!({"value":first["val"],"accession":first["accn"],"filed":first["filed"]})
    }
    v
}
pub fn difference(a: &V, b: &V) -> V {
    if let (Some(x), Some(y)) = (a.as_i64(), b.as_i64())
        && let Some(n) = x.checked_sub(y)
    {
        n.into()
    } else {
        json!(
            ((a.as_f64().unwrap_or_default() - b.as_f64().unwrap_or_default()) * 1e6).round() / 1e6
        )
    }
}
type Versions<'a> = BTreeMap<&'a str, Vec<&'a V>>;
fn derive(long: &[&V], prior: &Versions, tag: &str, unit: &str, label: V) -> Option<V> {
    let matched = |r: &V, last: bool| {
        prior
            .iter()
            .filter(|(end, _)| days(end, s(&r["end"])).is_some_and(quarter))
            .find_map(|(_, v)| {
                let mut it = v
                    .iter()
                    .copied()
                    .filter(|p| days(s(&r["start"]), s(&p["start"])).is_some_and(|n| n.abs() <= 3));
                if last { it.next_back() } else { it.next() }
            })
    };
    let first = (long[0], matched(long[0], false)?);
    let latest = *long.last()?;
    let last = (latest, matched(latest, true)?);
    let revised = first.0["val"] != last.0["val"] && first.1["val"] != last.1["val"];
    let ((a, b), (x, y)) = if revised {
        (last, first)
    } else {
        (first, last)
    };
    let mut v = entry(a, tag, unit, label);
    v["start"] = date(s(&b["end"]))?.succ_opt()?.to_string().into();
    v["value"] = difference(&a["val"], &b["val"]);
    let arg = |r: &V| json!({"val":r["val"],"start":r["start"],"end":r["end"],"accn":r["accn"]});
    v["derived"] = json!({"method":format!("year-to-date minus earlier year-to-date, both as {}",if revised{"restated"}else{"first filed"}),"minuend":arg(a),"subtrahend":arg(b)});
    let alt = difference(&x["val"], &y["val"]);
    if alt != v["value"] {
        v["derived"][if revised {
            "as_first_filed"
        } else {
            "with_latest_filed_figures"
        }] = alt
    }
    Some(v)
}
type Series = BTreeMap<String, V>;
fn series(facts: &V, tag: &str, unit: &str, labels: &Labels) -> [Series; 2] {
    let (mut fy, mut q, mut ytd) = (Versions::new(), Versions::new(), Versions::new());
    for r in rows(facts, tag, unit) {
        let end = s(&r["end"]);
        let Some(n) = days(s(&r["start"]), end) else {
            continue;
        };
        if year(n) && ANNUAL.contains(&base(r)) {
            fy.entry(end).or_default().push(r)
        }
        if quarter(n) {
            q.entry(end).or_default().push(r)
        }
        if (70..340).contains(&n) {
            ytd.entry(end).or_default().push(r)
        }
    }
    for rs in fy
        .values_mut()
        .chain(q.values_mut())
        .chain(ytd.values_mut())
    {
        rs.sort_by_key(|r| s(&r["filed"]))
    }
    let mut result = [Series::new(), Series::new()];
    for (i, map) in [&fy, &q].into_iter().enumerate() {
        for (&end, group) in map {
            result[i].insert(
                end.into(),
                reported(group, tag, unit, fiscal(labels, end, i == 1)),
            );
        }
    }
    if !unit.ends_with("/shares") {
        for (&end, rs) in ytd.iter().chain(fy.iter()) {
            if !q.contains_key(end)
                && let Some(v) = derive(rs, &ytd, tag, unit, fiscal(labels, end, true))
            {
                result[1].insert(end.into(), v);
            }
        }
    }
    result
}
fn select(facts: &V, metric: &str, tags: &[&str], unit: &str, labels: &Labels) -> [Series; 2] {
    let mut options: [BTreeMap<String, Vec<V>>; 2] = Default::default();
    for &tag in tags {
        for (dest, source) in options.iter_mut().zip(series(facts, tag, unit, labels)) {
            for (k, v) in source {
                dest.entry(k).or_default().push(v)
            }
        }
    }
    options.map(|map| {
        map.into_iter()
            .map(|(end, mut vs)| {
                let first = vs[0]["value"].as_f64().unwrap_or_default();
                if metric == "revenue"
                    && first > 0.
                    && let Some((i, n)) = vs
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (i, v["value"].as_f64().unwrap_or_default()))
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                    && n >= 3. * first
                {
                    vs.swap(0, i)
                }
                let mut choice = vs.swap_remove(0);
                for v in vs {
                    if v["value"] != choice["value"] {
                        choice["other_tags"][s(&v["tag"])] = v["value"].clone()
                    }
                }
                (end, choice)
            })
            .collect()
    })
}
fn calculate(facts: &V, years: usize, quarters: usize, metrics: &[Metric]) -> V {
    let currency = currency(facts);
    let money = currency.unwrap_or("");
    let per_share = format!("{money}/shares");
    let unit = |n: &str| {
        if n.starts_with("eps_") {
            per_share.as_str()
        } else {
            money
        }
    };
    let mut data = vec![];
    for (metric, tags) in METRICS {
        for &tag in *tags {
            data.extend(rows(facts, tag, unit(metric)).filter(|r| r["start"].is_string()))
        }
    }
    let labels = labels(&data);
    let mut result = json!({"currency":currency,"missing":{"annual":{},"quarterly":{}}});
    let values: Vec<_> = metrics
        .iter()
        .map(|&(m, tags)| (m, select(facts, m, tags, unit(m), &labels)))
        .collect();
    for (i, (table, count)) in [("annual", years), ("quarterly", quarters)]
        .into_iter()
        .enumerate()
    {
        let ends: BTreeSet<_> = values
            .iter()
            .take(2)
            .flat_map(|(_, v)| v[i].keys())
            .collect();
        let ends: Vec<_> = ends.into_iter().rev().take(count).collect();
        for (m, vs) in &values {
            let mut missing = vec![];
            let mut rows = vec![];
            for &end in &ends {
                if let Some(v) = vs[i].get(end) {
                    rows.push(v)
                } else {
                    missing.push(end)
                }
            }
            result[table][m] = json!(rows);
            if !missing.is_empty() {
                result["missing"][table][m] = json!(missing)
            }
        }
        result[format!("{table}_period_ends")] = json!(ends)
    }
    result
}
fn fill_inline(
    sec: &Sec,
    absent: Vec<&V>,
    facts: &mut V,
    warnings: &mut Vec<String>,
) -> Result<Vec<V>> {
    let mut inline = vec![];
    for row in absent {
        let acc = s(&row["accession"]);
        let url = company::url(row)?;
        let body = match sec.document(acc, &url, false) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("{acc} absent from companyfacts; {e}"));
                continue;
            }
        };
        let mut own = inline::facts(&body, row);
        if coverage(&own).get(acc).copied().unwrap_or_default() >= 10 {
            merge(facts, &mut own, s(&row["cik"]), "");
            inline.push(json!({"form":row["form"],"accession":acc,"report_date":row["report_date"],"filing_date":row["filing_date"],"cik":row["cik"]}))
        } else {
            warnings.push(format!(
                "{acc} is missing from companyfacts with no usable inline XBRL"
            ))
        }
    }
    Ok(inline)
}
pub fn financials(
    sec: &Sec,
    ticker: &str,
    years: usize,
    quarters: usize,
    refresh: bool,
    metrics: &[Metric],
) -> Result<(V, V)> {
    ensure!(
        years <= 100 && quarters <= 400,
        "limit is 100 years or 400 quarters"
    );
    let sub = company::filings(
        sec,
        ticker,
        Options {
            refresh,
            fresh: true,
            ..Default::default()
        },
    )?;
    let id = s(&sub["cik"]);
    let (mut facts, mut meta, entity) = load(sec, id, refresh, 7., true)?;
    let today = Utc::now().date_naive();
    let year_floor = (today - Days::new(366 * u64::try_from(years + 1)?)).to_string();
    let q_floor = (today - Days::new(92 * u64::try_from(quarters + 3)?)).to_string();
    let gaps = |facts: &V| {
        let have = coverage(facts);
        arr(&sub["filings"])
            .iter()
            .filter(|r| {
                let form = s(&r["form"]);
                let floor = if ANNUAL.contains(&form) {
                    &year_floor
                } else {
                    &q_floor
                };
                periodic(form)
                    && s(&r["report_date"]) >= floor.as_str()
                    && have.get(s(&r["accession"])).copied().unwrap_or_default() < 10
            })
            .collect::<Vec<_>>()
    };
    let mut absent = gaps(&facts);
    if !absent.is_empty() && meta["from_cache"] == true && !sec.offline {
        (facts, meta, _) = load(sec, id, true, 7., true)?;
        absent = gaps(&facts)
    }
    let mut warnings = vec![];
    let inline = fill_inline(sec, absent, &mut facts, &mut warnings)?;
    let mut v = calculate(&facts, years, quarters, metrics);
    let annual = company::annual(&sub);
    if s(&annual["form"]).ends_with("KT") {
        warnings.push(
            "transition report: short periods are not fiscal years; quarters can overlap".into(),
        )
    } else if years > 0
        && annual.is_object()
        && days(s(&v["annual_period_ends"][0]), s(&annual["period_end"])).is_none_or(|d| d > 7)
    {
        warnings.push(format!(
            "latest annual filing covers {}; figures are older or unavailable",
            s(&annual["period_end"])
        ))
    }
    if let Some(message) = sub["succession_unreviewed"]["message"].as_str() {
        warnings.push(message.into())
    }
    if meta["stale_cache"] == true || sub["stale_cache"] == true {
        warnings.push("using stale cached data offline".into())
    }
    v["ticker"] = ticker.to_uppercase().into();
    v["cik"] = id.into();
    v["entity_name"] = entity;
    v["registrants"] = sub["registrants"].clone();
    v["latest_annual_filing"] = annual;
    v["companyfacts_fetched_at_utc"] = meta["fetched_at_utc"].clone();
    v["warnings"] = json!(warnings);
    v["read_from_filing"] = json!(inline);
    Ok((v, facts))
}
