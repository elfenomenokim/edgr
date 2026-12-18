//! XML-only forms. Keep identifiers as strings and amounts at filed precision.
use crate::*;
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

fn named(n: Node<'_, '_>, name: &str) -> bool {
    n.is_element() && n.tag_name().name().eq_ignore_ascii_case(name)
}
fn value<'a>(node: Node<'a, '_>, path: &str) -> Option<&'a str> {
    let mut cur = node;
    for name in path.split('/') {
        cur = cur.children().find(|&x| named(x, name))?
    }
    cur.descendants()
        .filter(Node::is_text)
        .filter_map(|n| n.text())
        .map(str::trim)
        .find(|v| !v.is_empty())
}
fn amount(node: Node<'_, '_>, path: &str) -> V {
    let Some(raw) = value(node, path) else {
        return V::Null;
    };
    // XML decimals permit a leading plus, leading zeros and an empty integer
    // or fractional part. Normalize the spelling without going through f64.
    let (sign, digits) = if let Some(s) = raw.strip_prefix('-') {
        ("-", s)
    } else {
        ("", raw.strip_prefix('+').unwrap_or(raw))
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let number = if (!whole.is_empty() || !fraction.is_empty())
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        let whole = whole.trim_start_matches('0');
        let fraction = fraction.trim_end_matches('0');
        let whole = if whole.is_empty() { "0" } else { whole };
        if fraction.is_empty() {
            format!("{sign}{whole}").parse()
        } else {
            format!("{sign}{whole}.{fraction}").parse()
        }
    } else {
        raw.parse()
    };
    number.map_or_else(|_| raw.into(), V::Number)
}

fn raw(sec: &Sec, r: &V) -> Result<(String, String)> {
    let file = s(&r["primary_document"])
        .rsplit('/')
        .next()
        .context("missing primary file")?;
    ensure!(
        file.to_ascii_lowercase().ends_with(".xml"),
        "this filing predates XML or has no XML primary document"
    );
    let mut row = r.clone();
    row["primary_document"] = file.into();
    let url = company::url(&row)?;
    let acc = s(&r["accession"]);
    let body = sec.document(&format!("{acc}.{file}"), &url, false)?;
    Ok((url, body))
}
fn ownership(body: &str) -> Result<V> {
    let xml = Document::parse(body)?;
    let root = xml.root_element();
    ensure!(
        named(root, "ownershipDocument"),
        "not a Form 3/4/5 ownership document"
    );
    let mut owners = vec![];
    let mut trades = vec![];
    let mut holdings = vec![];
    let mut footnotes = json!({});
    for node in root.descendants().filter(Node::is_element) {
        let label = node.tag_name().name();
        if label == "reportingOwner" {
            owners.push(json!({"name":value(node,"reportingOwnerId/rptOwnerName"),"cik":value(node,"reportingOwnerId/rptOwnerCik"),"title":value(node,"reportingOwnerRelationship/officerTitle"),"director":value(node,"reportingOwnerRelationship/isDirector"),"officer":value(node,"reportingOwnerRelationship/isOfficer"),"ten_percent_owner":value(node,"reportingOwnerRelationship/isTenPercentOwner")}))
        } else if label == "footnote"
            && let Some(id) = node.attribute("id")
        {
            footnotes[id] = json!(node.text())
        } else if matches!(
            label,
            "nonDerivativeTransaction"
                | "derivativeTransaction"
                | "nonDerivativeHolding"
                | "derivativeHolding"
        ) {
            let notes: Vec<_> = node
                .descendants()
                .filter(|&n| named(n, "footnoteId"))
                .filter_map(|n| n.attribute("id"))
                .collect();
            let mut r = json!({"security":value(node,"securityTitle"),"derivative":label.starts_with("derivative"),"shares_after":amount(node,"postTransactionAmounts/sharesOwnedFollowingTransaction"),"ownership":value(node,"ownershipNature/directOrIndirectOwnership"),"underlying":value(node,"underlyingSecurity/underlyingSecurityTitle"),"underlying_shares":amount(node,"underlyingSecurity/underlyingSecurityShares"),"exercise_price":amount(node,"conversionOrExercisePrice"),"expiration":value(node,"expirationDate"),"footnote_ids":notes});
            if label.ends_with("Holding") {
                holdings.push(r)
            } else {
                for (k, path) in [
                    ("date", "transactionDate"),
                    ("code", "transactionCoding/transactionCode"),
                    (
                        "acquired_disposed",
                        "transactionAmounts/transactionAcquiredDisposedCode",
                    ),
                    ("shares", "transactionAmounts/transactionShares"),
                    ("price", "transactionAmounts/transactionPricePerShare"),
                    ("transaction_form", "transactionCoding/transactionFormType"),
                ] {
                    r[k] = if matches!(k, "shares" | "price") {
                        amount(node, path)
                    } else {
                        json!(value(node, path))
                    }
                }
                trades.push(r)
            }
        }
    }
    Ok(
        json!({"issuer":value(root,"issuer/issuerName"),"ticker":value(root,"issuer/issuerTradingSymbol"),"issuer_cik":value(root,"issuer/issuerCik"),"owners":owners,"trades":trades,"holdings":holdings,"footnotes":footnotes}),
    )
}
pub fn insider(
    sec: &Sec,
    ticker: &str,
    form: Option<&str>,
    limit: usize,
    accession: Option<&str>,
) -> Result<V> {
    ensure!((1..=100).contains(&limit), "limit must be 1–100");
    let sub = company::filings(sec, ticker, Default::default())?;
    let mut out = vec![];
    for row in arr(&sub["filings"])
        .iter()
        .filter(|r| {
            let base = s(&r["form"]).trim_end_matches("/A");
            matches!(base, "3" | "4" | "5")
                && form.is_none_or(|f| base == f)
                && accession.is_none_or(|a| r["accession"] == a)
        })
        .take(limit)
    {
        let (url, body) = raw(sec, row)?;
        let mut report = ownership(&body)?;
        report["filing"] = row.clone();
        report["filing_url"] = url.into();
        out.push(report)
    }
    ensure!(
        !out.is_empty(),
        "no matching Form 3, 4 or 5 in recent filings"
    );
    Ok(json!({"count":out.len(),"reports":out}))
}
fn information(body: &str) -> Result<Vec<V>> {
    let xml = Document::parse(body)?;
    let mut holdings = vec![];
    for n in xml.descendants().filter(|&n| named(n, "infoTable")) {
        holdings.push(json!({"issuer":value(n,"nameOfIssuer"),"title":value(n,"titleOfClass"),"cusip":value(n,"cusip"),"value":amount(n,"value"),"shares":amount(n,"shrsOrPrnAmt/sshPrnamt"),"share_type":value(n,"shrsOrPrnAmt/sshPrnamtType"),"put_call":value(n,"putCall"),"discretion":value(n,"investmentDiscretion"),"other_manager":value(n,"otherManager"),"sole_votes":amount(n,"votingAuthority/Sole"),"shared_votes":amount(n,"votingAuthority/Shared"),"no_votes":amount(n,"votingAuthority/None")}))
    }
    ensure!(
        !holdings.is_empty(),
        "13F information table did not contain holdings"
    );
    Ok(holdings)
}
fn report(sec: &Sec, row: &V) -> Result<V> {
    let (url, xml) = raw(sec, row)?;
    let acc = s(&row["accession"]);
    let files = archive::list(sec, acc, &url)?;
    let f = files
        .iter()
        .find(|f| f.kind.eq_ignore_ascii_case("INFORMATION TABLE") && f.file.ends_with(".xml"))
        .context("13F XML information table not found")?;
    let (src, body) = archive::read(sec, acc, &url, &f.file)?;
    let rows = information(&body)?;
    let header = Document::parse(&xml)?;
    let expected = header
        .descendants()
        .find(|&n| named(n, "tableEntryTotal"))
        .and_then(|n| n.text())
        .and_then(|t| t.trim().parse::<usize>().ok());
    ensure!(
        expected.is_none_or(|n| n == rows.len()),
        "13F holdings count disagrees with cover"
    );
    let unit = if s(&row["report_date"]) <= "2022-09-30" {
        "thousands of USD"
    } else {
        "USD"
    };
    Ok(
        json!({"filing":row,"filing_url":url,"table_url":src,"value_unit_by_period":unit,"count":rows.len(),"holdings":rows}),
    )
}
fn changes(current: &V, previous: &V) -> Result<V> {
    type Key = (String, String, String);
    let mut totals = BTreeMap::<Key, [i64; 2]>::new();
    for (i, report) in [current, previous].iter().enumerate() {
        for r in arr(&report["holdings"]) {
            let key = (
                s(&r["cusip"]).to_owned(),
                s(&r["put_call"]).to_owned(),
                s(&r["share_type"]).to_owned(),
            );
            ensure!(!key.0.is_empty(), "cannot compare a position without CUSIP");
            let amount = r["shares"]
                .as_i64()
                .context("13F position changes require integer share counts within i64")?;
            let sum = &mut totals.entry(key).or_default()[i];
            *sum = sum.checked_add(amount).context("13F shares overflow")?;
        }
    }
    let mut result = vec![];
    for ((cusip, option, kind), [now, prior]) in totals {
        let delta = now
            .checked_sub(prior)
            .context("share difference overflow")?;
        if delta == 0 {
            continue;
        }
        result.push(json!({"cusip":cusip,"put_call":option,"share_type":kind,"shares":now,"previous_shares":prior,"share_change":delta,"change":if now==0{"closed"}else if prior==0{"new"}else if delta>0{"increased"}else{"reduced"}}))
    }
    Ok(result.into())
}
pub fn holdings(sec: &Sec, ticker: &str, accession: Option<&str>) -> Result<V> {
    let sub = company::filings(sec, ticker, Default::default())?;
    let rows = arr(&sub["filings"]);
    let reports = || rows.iter().filter(|r| r["form"] == "13F-HR");
    let latest = reports()
        .find(|r| accession.is_none_or(|a| r["accession"] == a))
        .context("no original 13F-HR in recent filings")?;
    let mut data = report(sec, latest)?;
    let date = |r: &V| s(&r["report_date"]).parse::<chrono::NaiveDate>().ok();
    let end = date(latest).context("13F report period missing")?;
    if let Some(prior) =
        reports().find(|r| date(r).is_some_and(|d| (89..=92).contains(&(end - d).num_days())))
    {
        let prev = report(sec, prior)?;
        match changes(&data, &prev) {
            Ok(changes) => data["changes"] = changes,
            Err(e) => {
                data["changes"] = V::Null;
                data["warnings"] = json!([format!("13F comparison unavailable: {e}")]);
            }
        }
        data["previous_filing"] = prior.clone();
    } else {
        data["changes"] = V::Null;
        data["warnings"] = json!(["no original filing from prior quarter; no comparison"])
    }
    Ok(data)
}
fn investments(body: &str) -> Result<V> {
    let xml = Document::parse(body)?;
    let general = xml
        .descendants()
        .find(|&n| named(n, "genInfo"))
        .context("not an N-PORT report")?;
    let mut holdings = vec![];
    for n in xml.descendants().filter(|&n| named(n, "invstOrSec")) {
        let mut row = json!({});
        for k in [
            "name",
            "lei",
            "title",
            "cusip",
            "balance",
            "units",
            "curCd",
            "valUSD",
            "pctVal",
            "payoffProfile",
            "assetCat",
            "issuerCat",
            "invCountry",
            "isRestrictedSec",
            "fairValLevel",
        ] {
            row[k] = json!(value(n, k))
        }
        row["isin"] = json!(
            n.descendants()
                .find(|&e| named(e, "isin"))
                .and_then(|e| e.attribute("value"))
        );
        holdings.push(row)
    }
    ensure!(
        xml.descendants().any(|n| named(n, "invstOrSecs")),
        "N-PORT holdings element missing"
    );
    Ok(
        json!({"registrant":value(general,"regName"),"series":value(general,"seriesName"),"series_id":value(general,"seriesId"),"period":value(general,"repPdDate"),"count":holdings.len(),"holdings":holdings}),
    )
}
pub fn nport(sec: &Sec, ticker: &str, series: Option<&str>, accession: Option<&str>) -> Result<V> {
    let sub = company::filings(sec, ticker, Default::default())?;
    for row in arr(&sub["filings"])
        .iter()
        .filter(|r| {
            matches!(s(&r["form"]), "NPORT-P" | "NPORT-P/A")
                && accession.is_none_or(|a| r["accession"] == a)
        })
        .take(30)
    {
        let (url, xml) = raw(sec, row)?;
        let mut result = investments(&xml)?;
        if series.is_some_and(|id| result["series_id"] != id) {
            continue;
        }
        result["filing"] = row.clone();
        result["filing_url"] = url.into();
        return Ok(result);
    }
    bail!(
        "no matching public N-PORT in the latest 30 reports; specify a registrant CIK and accession"
    )
}
pub fn feed(sec: &Sec, form: Option<&str>, limit: usize) -> Result<V> {
    ensure!((1..=100).contains(&limit), "feed limit must be 1–100");
    let mut url = url::Url::parse(
        "https://www.sec.gov/cgi-bin/browse-edgar?action=getcurrent&owner=include&count=100&output=atom",
    )?;
    if let Some(form) = form {
        url.query_pairs_mut().append_pair("type", form);
    }
    let raw = sec.get(url.as_str())?;
    let xml = Document::parse(&raw)?;
    ensure!(
        named(xml.root_element(), "feed"),
        "unexpected SEC feed response"
    );
    let mut entries = vec![];
    for n in xml.descendants().filter(|&n| named(n, "entry")).take(limit) {
        let attr = |name, key| {
            n.children()
                .find(|&c| named(c, name))
                .and_then(|c| c.attribute(key))
        };
        let id = value(n, "id").unwrap_or_default();
        entries.push(json!({"id":id,"accession":id.split_once("accession-number=").map(|(_,v)|v),"title":value(n,"title"),"updated":value(n,"updated"),"url":attr("link","href"),"form":attr("category","term")}))
    }
    Ok(json!({"url":url.as_str(),"count":entries.len(),"filings":entries}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changes_separate_options() {
        let old = json!({"holdings":[{"cusip":"0001","shares":2,"put_call":"Call"},{"cusip":"0001","shares":3}]});
        let new = json!({"holdings":[{"cusip":"0001","shares":1},{"cusip":"0001","shares":5}]});
        let c = changes(&new, &old).unwrap();
        assert_eq!(c[0]["share_change"], 3);
        assert_eq!(c[1]["change"], "closed");
    }
    #[test]
    fn forms_keep_exact_numeric_amounts_and_text() {
        let v = ownership("<ownershipDocument><derivativeTransaction><transactionAmounts><transactionShares><value>50000.00</value></transactionShares><transactionPricePerShare><value>0.1234567890123456789</value></transactionPricePerShare></transactionAmounts><conversionOrExercisePrice><value>See footnote</value></conversionOrExercisePrice></derivativeTransaction></ownershipDocument>").unwrap();
        assert_eq!(v["trades"][0]["shares"].as_i64(), Some(50000));
        assert_eq!(v["trades"][0]["price"].to_string(), "0.1234567890123456789");
        assert_eq!(v["trades"][0]["exercise_price"], "See footnote");
        assert!(v["trades"][0]["shares_after"].is_null());
        let v = information("<informationTable><infoTable><cusip>00001234</cusip><value>18446744073709551617</value><shrsOrPrnAmt><sshPrnamt>+0009.00</sshPrnamt></shrsOrPrnAmt><votingAuthority><Sole>0</Sole></votingAuthority></infoTable></informationTable>").unwrap();
        assert_eq!(v[0]["cusip"], "00001234");
        assert_eq!(v[0]["value"].to_string(), "18446744073709551617");
        assert_eq!(v[0]["shares"].as_i64(), Some(9));
        assert_eq!(v[0]["sole_votes"].as_i64(), Some(0));
    }
    #[test]
    fn fund_is_not_issuer() {
        let v=investments("<root><genInfo><seriesId>S1</seriesId></genInfo><invstOrSecs><invstOrSec><cusip>0001</cusip><valUSD>2.00</valUSD></invstOrSec></invstOrSecs></root>").unwrap();
        assert_eq!(v["series_id"], "S1");
        assert_eq!(v["holdings"][0]["cusip"], "0001")
    }
}
