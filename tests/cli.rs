#![forbid(unsafe_code)]
use serde_json::{Value as V, json};
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(dir: &Path, args: &[&str]) -> V {
    let p = Command::new(env!("CARGO_BIN_EXE_edgr"))
        .env("EDGR_CACHE_DIR", dir)
        .env("EDGR_STATE_DIR", dir)
        .env("HOME", dir)
        .env_remove("SEC_USER_AGENT")
        .env_remove("EDGAR_IDENTITY")
        .args(args)
        .output()
        .unwrap();
    let v: V = serde_json::from_slice(&p.stdout).unwrap();
    assert_eq!(v["ok"], p.status.success(), "{v}");
    v
}
fn fixture(dir: &Path, kind: &str, key: &str, v: V) {
    fs::create_dir_all(dir.join(kind)).unwrap();
    fs::write(dir.join(kind).join(format!("{key}.json")), v.to_string()).unwrap();
}
#[test]
fn missing_identity_is_actionable() {
    let d = tempfile::tempdir().unwrap();
    let v = run(d.path(), &["map", "TEST"]);
    assert_eq!(v["ok"], false);
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("SEC_USER_AGENT")
    );
}
#[test]
fn a_non_ascii_identity_is_told_to_use_ascii() {
    let d = tempfile::tempdir().unwrap();
    let p = Command::new(env!("CARGO_BIN_EXE_edgr"))
        .env("EDGR_CACHE_DIR", d.path())
        .env("EDGR_STATE_DIR", d.path())
        .env("HOME", d.path())
        .env("SEC_USER_AGENT", "홍길동 name@example.com")
        .args(["map", "TEST"])
        .output()
        .unwrap();
    let v: V = serde_json::from_slice(&p.stdout).unwrap();
    assert_eq!(v["ok"], false);
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("ASCII"), "{message}");
}
#[test]
fn primary_links_are_not_section_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.htm");
    fs::write(&path,"<div>Item 1. Business</div><p>Text.</p><p>Item 1A. Risk Factors</p><p>Risk.</p><div>Item 1B. Unresolved Staff Comments</div><p>None.</p><div>Item 7. Management's Discussion</div><p>Sales rose.</p><p>Item 7A. Quantitative and Qualitative Disclosures</p><p>See Item 7.</p><p>Item 8. Financial Statements</p><p>The Consolidated Financial Statements and Schedule listed in the Index to Financial Statements, Schedules and Exhibits on page F-1 are filed as part of this report.</p><div>Item 9. Changes in accounting</div>").unwrap();
    let v = run(
        dir.path(),
        &[
            "--offline",
            "doc",
            "TEST",
            "--file",
            path.to_str().unwrap(),
            "--sections",
            "item_8,item_1a,other",
        ],
    );
    assert_eq!(v["section_status"]["item_8"]["state"], "pointer");
    assert!(v["sections"]["item_8"].is_null());
    assert_eq!(v["section_status"]["item_1a"]["state"], "check");
    assert!(
        v["sections"]["item_1a"]
            .as_str()
            .unwrap()
            .ends_with("Risk.")
    );
    assert_eq!(
        v["section_unavailable"]["other"],
        "unsupported_section_name"
    )
}
#[test]
fn joint_annual_statements_keep_both_registrants() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("joint.htm");
    let first =
        "Item 8A. Consolidated Financial Statements and Supplementary Data of Test Group Inc.";
    let second =
        "Item 8B. Consolidated Financial Statements and Supplementary Data of Test Airlines, Inc.";
    let body = "<p>Report of Independent Registered Public Accounting Firm</p><p>".to_owned()
        + &"Consolidated statement disclosure. ".repeat(25)
        + "</p>";
    let extract = |html| {
        fs::write(&path, html).unwrap();
        run(
            dir.path(),
            &[
                "--offline",
                "doc",
                "TEST",
                "--file",
                path.to_str().unwrap(),
                "--sections",
                "item_8",
            ],
        )
    };
    let next = "<h2>Item 9. Changes in accounting</h2>";
    let v = extract(format!(
        "<h2>{first}</h2>{body}<h2>{second}</h2>{body}{next}"
    ));
    let text = v["sections"]["item_8"].as_str().unwrap();
    assert_eq!(v["section_status"]["item_8"]["state"], "ok");
    assert!(text.starts_with(first) && text.contains(second) && !text.contains("Item 9"));
    let v = extract(format!("<h2>{first}</h2>{body}<h2>{second}</h2>{next}"));
    assert_eq!(v["section_status"]["item_8"]["state"], "missing");
}

#[test]
fn dotted_annual_items_and_an_exact_exhibit_99_reference() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let a = "0000000001-26-000001";
    fixture(
        dir,
        "submissions",
        "CIK0000000001",
        json!({"name":"Test","filings":{"recent":{"form":["10-K"],"filingDate":["2026-02-01"],"reportDate":["2025-12-31"],"accessionNumber":[a],"primaryDocument":["main.htm"]}}}),
    );
    fs::create_dir(dir.join("html")).unwrap();
    fs::create_dir(dir.join("archive")).unwrap();
    let detail = "Filed disclosure text. ".repeat(260);
    let primary = format!(
        "<h2>Item 1. Business</h2><p>{detail}</p><h2>Item 1.A. Risk Factors</h2><p>{detail}</p><h2>Item 1.B. Unresolved Staff Comments</h2><p>None.</p><h2>Item 7. Test Corporation and Subsidiaries</h2><h3>Management's Discussion and Analysis</h3><p>See Exhibit 99.1, incorporated herein by reference.</p><h2>Item 7.A. Quantitative and Qualitative Disclosures About Market Risk</h2><p>See “Quantitative and Qualitative Disclosures About Market Risk” in Exhibit 99.1, incorporated herein by reference.</p><h2>Item 8. Financial Statements</h2><p>See Exhibit 99.1, incorporated herein by reference.</p><h2>Item 9. Changes in accounting</h2>"
    );
    fs::write(dir.join(format!("html/{a}.htm")), primary).unwrap();
    let exhibit = format!(
        "<h1>Management's Discussion and Analysis of Financial Condition and</h1><h1>Results of Operations</h1><p>•Results and Liquidity</p><p>•Quantitative and Qualitative Disclosures About Market Risk</p><p>•Accounting Policies</p><h2>Results and Liquidity</h2><p>{detail}</p><h2>Quantitative and Qualitative Disclosures About Market Risk</h2><p>{detail}</p><h2>Sensitivity Analysis</h2><h3>Interest Rate Risk</h3><p>Risk evidence.</p><h2>Accounting Policies</h2><p>Policy text.</p><h2>Report of Independent Registered Public Accounting Firm</h2><p>Audit text.</p><h2>Consolidated Balance Sheets</h2><p>{detail}</p><h2>Consolidated Statements of Cash Flows</h2><p>{detail}</p><h2>Notes to Consolidated Financial Statements</h2><p>{detail}</p><h2>Accounting Policies</h2><p>Note text.</p><h3>Interest Rate Risk Management</h3><p>Note-only risk disclosure.</p>"
    );
    let idx = dir.join(format!("archive/{a}.index.dat"));
    let other = "<tr><td>3</td><td>Other</td><td><a href='other.htm'>other.htm</a></td><td>EX-99.2</td></tr>";
    fs::write(&idx, format!("<table><tr><td>2</td><td>Annual report</td><td><a href='annual.htm'>annual.htm</a></td><td>EX-99.1</td></tr>{other}</table>")).unwrap();
    fs::write(dir.join(format!("archive/{a}.annual.htm.dat")), exhibit).unwrap();
    let args = ["--offline", "doc", "1", "10-K"];
    let v = run(dir, &args);
    assert_eq!(v["section_status"]["item_1"]["state"], "ok");
    assert_eq!(v["section_status"]["item_1a"]["state"], "ok");
    assert!(
        !v["sections"]["item_1"]
            .as_str()
            .unwrap()
            .contains("Risk Factors")
    );
    for item in ["item_7", "item_7a", "item_8"] {
        assert_eq!(
            v["section_status"][item]["source"]["document"], "EX-99.1",
            "{v}"
        );
        assert!(
            v["section_pointers"][item]
                .as_str()
                .unwrap()
                .contains("Exhibit 99.1")
        );
    }
    let market = v["sections"]["item_7a"].as_str().unwrap();
    assert!(market.ends_with("Risk evidence.") && !market.contains("Accounting Policies"));
    fs::write(idx, format!("<table>{other}</table>")).unwrap();
    let v = run(dir, &args);
    assert_eq!(v["section_status"]["item_7"]["state"], "pointer");
    assert!(
        v["meta"]["exhibit_error"]
            .as_str()
            .unwrap()
            .contains("no HTML EX-99.1")
    );
}

#[test]
fn annual_exhibit_read_error_is_mirrored_to_doc_meta() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let accession = "0000000001-26-000001";
    fixture(
        dir,
        "submissions",
        "CIK0000000001",
        json!({"name":"Test","filings":{"recent":{"form":["10-K"],"filingDate":["2026-02-01"],"reportDate":["2025-12-31"],"accessionNumber":[accession],"primaryDocument":["main.htm"]}}}),
    );
    fs::create_dir(dir.join("html")).unwrap();
    fs::write(dir.join(format!("html/{accession}.htm")), "<h2>Item 7. Management's Discussion</h2><p>For Management’s Discussion and Analysis, see Exhibit 13 to this filing.</p><h2>Item 8. Financial Statements</h2><p>Financial statement text.</p><h2>Item 9. Changes in accounting</h2>").unwrap();
    fs::create_dir(dir.join("archive")).unwrap();
    fs::write(dir.join(format!("archive/{accession}.index.dat")), "<table><tr><td>2</td><td>Annual report</td><td><a href='ex13.htm'>ex13.htm</a></td><td>EX-13</td></tr></table>").unwrap();
    let v = run(
        dir,
        &["--offline", "doc", "1", "10-K", "--sections", "item_7"],
    );
    let expected = "offline: no cached response for https://www.sec.gov/Archives/edgar/data/1/000000000126000001/ex13.htm";
    assert_eq!(v["ok"], true);
    assert_eq!(v["section_status"]["item_7"]["state"], "pointer");
    assert_eq!(v["meta"]["exhibit_error"], expected);
    assert_eq!(
        v["section_status"]["item_7"]["notes"][1],
        format!("not followed: {expected}")
    );
}

#[test]
fn facts_raw_returns_complete_payload_with_cache_metadata() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let raw = json!({"cik":1,"entityName":"Test","extra":{"kept":true},"facts":{"us-gaap":{"Revenues":{"units":{"USD":[{"val":42}]}},"NetIncomeLoss":{"units":{"USD":[{"val":5}]}}},"dei":{"EntityCommonStockSharesOutstanding":{"units":{"shares":[{"val":99}]}}}}});
    fixture(dir, "companyfacts", "CIK0000000001", raw.clone());
    let v = run(dir, &["--offline", "facts", "1", "--raw"]);
    let summary = run(dir, &["--offline", "facts", "1"]);
    assert_eq!(v["companyfacts"], raw);
    assert_eq!(v["cik"], "0000000001");
    for field in ["from_cache", "fetched_at_utc", "stale_cache"] {
        assert_eq!(v[field], v["cache"][field]);
        assert_eq!(v[field], summary[field]);
    }
    assert_eq!(v["cache"]["ttl_days"], 7.0);
    assert_eq!(v["from_cache"], true);
}

#[test]
fn follow_imports_list_and_baseline_once_without_writing_legacy_files() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let legacy = ".cache/asset_allocator/edgar";
    let entry = json!({"ticker":"TEST","forms":["10-K"],"cik":""});
    let list = json!({"tickers":[entry]});
    let old = "0000000001-25-000001";
    let new = "0000000001-26-000001";
    let state = json!({"last_checked":"2026-01-01T01:00:00+00:00","tickers":{"TEST":{"cik":"0000000001","last_accession":old,"last_form":"10-K","last_date":"2025-02-01"}}});
    fixture(dir, legacy, "follow_list", list.clone());
    fixture(dir, legacy, "follow_state", state.clone());
    fixture(
        dir,
        "company_tickers",
        "company_tickers",
        json!({"0":{"ticker":"TEST","title":"Test","cik_str":1}}),
    );
    fixture(
        dir,
        "submissions",
        "CIK0000000001",
        json!({"name":"Test","filings":{"recent":{"form":["10-K","10-K"],"filingDate":["2026-02-01","2025-02-01"],"reportDate":["2025-12-31","2024-12-31"],"accessionNumber":[new,old],"primaryDocument":["new.htm","old.htm"]}}}),
    );
    let v = run(dir, &["--offline", "follow", "--list"]);
    assert_eq!(v, json!({"count":1,"follow_list":[entry],"ok":true}));
    assert_eq!(
        fs::read_to_string(dir.join(legacy).join("follow_list.json")).unwrap(),
        list.to_string()
    );
    let native: V = serde_json::from_slice(&fs::read(dir.join("follow.json")).unwrap()).unwrap();
    assert_eq!(native["tickers"], state["tickers"]);
    assert_eq!(native["last_checked"], state["last_checked"]);
    let v = run(dir, &["--offline", "follow", "--check"]);
    assert_eq!(v["count"], 1);
    assert_eq!(v["errors"], json!([]));
    assert_eq!(v["alerts"][0]["accession"], new);
    let v = run(dir, &["--offline", "follow", "--check"]);
    assert_eq!(v["count"], 0);
    let v = run(
        dir,
        &["--offline", "follow", "--remove", "--ticker", "TEST"],
    );
    assert_eq!(v["removed"], 1);
    let v = run(dir, &["--offline", "follow", "--list"]);
    assert_eq!(v["count"], 0);
    assert_eq!(
        fs::read_to_string(dir.join(legacy).join("follow_list.json")).unwrap(),
        list.to_string()
    );
    assert_eq!(
        fs::read_to_string(dir.join(legacy).join("follow_state.json")).unwrap(),
        state.to_string()
    );
}

#[test]
fn paging_and_explicit_derivation() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let id = "CIK0000000001";
    fixture(
        dir,
        "company_tickers",
        "company_tickers",
        json!({"0":{"ticker":"TEST","title":"Test","cik_str":1}}),
    );
    fixture(
        dir,
        "submissions",
        id,
        json!({"name":"Test","filings":{"recent":{"form":["10-K"],"filingDate":["2026-02-01"],"reportDate":["2025-12-31"],"accessionNumber":["0000000001-26-000001"],"primaryDocument":["x.htm"]},"files":[{"name":"older.json"}]}}),
    );
    fixture(
        dir,
        "submissions",
        "older",
        json!({"form":["8-K"],"filingDate":["2021-10-01"],"accessionNumber":["old"]}),
    );
    assert_eq!(
        run(dir, &["--offline", "filings", "TEST", "--all-pages"])["count"],
        2
    );
    let amounts = json!([{"start":"2025-01-01","end":"2025-09-30","form":"10-Q","filed":"2025-11-01","fp":"Q3","fy":2025,"accn":"ytd","val":76},{"start":"2025-01-01","end":"2025-12-31","form":"10-K","filed":"2026-02-01","fp":"FY","fy":2025,"accn":"annual","val":100}]);
    fixture(
        dir,
        "companyfacts",
        id,
        json!({"entityName":"Test","facts":{"us-gaap":{"Revenues":{"units":{"USD":amounts}},"EarningsPerShareDiluted":{"units":{"USD/shares":amounts}},"SalesRevenueNet":{"units":{"USD":[{"end":"2019-12-31","val":10}]}}}}}),
    );
    let v = run(
        dir,
        &[
            "--offline",
            "financials",
            "TEST",
            "--years",
            "1",
            "--quarters",
            "1",
        ],
    );
    let q = &v["quarterly"]["revenue"][0];
    assert_eq!(q["fiscal"], "Q4 FY2025");
    assert_eq!(q["value"], 24);
    assert_eq!(q["derived"]["subtrahend"]["accn"], "ytd");
    assert_eq!(v["quarterly"]["eps_diluted"], json!([]));
    let fact = run(
        dir,
        &["--offline", "facts", "TEST", "--concept", "SalesRevenueNet"],
    );
    assert_eq!(fact["concept_status"]["current"], false);
    assert_eq!(fact["concept_status"]["tag_in_use"]["tag"], "Revenues");
}
