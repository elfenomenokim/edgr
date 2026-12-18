//! Selected standardized lines. Keep periods and sources; never sum snapshots.
use crate::*;
use chrono::NaiveDate;
use finance::{METRICS, Metric};
const INCOME: &[Metric] = &[
    (
        "cost_of_revenue",
        &[
            "CostOfRevenue",
            "CostOfGoodsAndServicesSold",
            "CostOfGoodsSold",
            "CostOfSales",
        ],
    ),
    ("gross_profit", &["GrossProfit"]),
    (
        "research_and_development",
        &[
            "ResearchAndDevelopmentExpense",
            "ResearchAndDevelopmentCosts",
        ],
    ),
    (
        "selling_general_administrative",
        &["SellingGeneralAndAdministrativeExpense"],
    ),
    ("operating_expenses", &["OperatingExpenses"]),
    (
        "interest_expense",
        &[
            "InterestExpenseNonOperating",
            "InterestExpense",
            "InterestAndDebtExpense",
        ],
    ),
    (
        "pretax_income",
        &[
            "IncomeLossFromContinuingOperationsBeforeIncomeTaxesExtraordinaryItemsNoncontrollingInterest",
            "ProfitLossBeforeTax",
        ],
    ),
    (
        "income_tax",
        &[
            "IncomeTaxExpenseBenefit",
            "IncomeTaxExpenseContinuingOperations",
        ],
    ),
    (
        "eps_basic",
        &["EarningsPerShareBasic", "BasicEarningsLossPerShare"],
    ),
];
const CASH: &[Metric] = &[
    (
        "depreciation_amortization",
        &[
            "DepreciationDepletionAndAmortization",
            "DepreciationAndAmortization",
            "DepreciationAndAmortisationExpense",
        ],
    ),
    (
        "stock_compensation",
        &[
            "ShareBasedCompensation",
            "AllocatedShareBasedCompensationExpense",
        ],
    ),
    (
        "investing_cash_flow",
        &[
            "NetCashProvidedByUsedInInvestingActivities",
            "CashFlowsFromUsedInInvestingActivities",
        ],
    ),
    (
        "financing_cash_flow",
        &[
            "NetCashProvidedByUsedInFinancingActivities",
            "CashFlowsFromUsedInFinancingActivities",
        ],
    ),
    (
        "dividends_paid",
        &[
            "PaymentsOfDividends",
            "PaymentsOfDividendsCommonStock",
            "DividendsPaidClassifiedAsFinancingActivities",
        ],
    ),
    (
        "buybacks",
        &[
            "PaymentsForRepurchaseOfCommonStock",
            "PaymentsForRepurchaseOfEquity",
        ],
    ),
    (
        "cash_change",
        &[
            "CashCashEquivalentsRestrictedCashAndRestrictedCashEquivalentsPeriodIncreaseDecreaseIncludingExchangeRateEffect",
            "CashAndCashEquivalentsPeriodIncreaseDecrease",
            "IncreaseDecreaseInCashAndCashEquivalents",
        ],
    ),
];
const BALANCE: &[Metric] = &[
    (
        "cash",
        &[
            "CashAndCashEquivalentsAtCarryingValue",
            "CashAndCashEquivalents",
        ],
    ),
    (
        "short_term_investments",
        &["ShortTermInvestments", "MarketableSecuritiesCurrent"],
    ),
    (
        "receivables",
        &[
            "AccountsReceivableNetCurrent",
            "TradeAndOtherCurrentReceivables",
        ],
    ),
    ("inventory", &["InventoryNet", "Inventories"]),
    ("current_assets", &["AssetsCurrent", "CurrentAssets"]),
    (
        "property_plant_equipment",
        &["PropertyPlantAndEquipmentNet", "PropertyPlantAndEquipment"],
    ),
    ("goodwill", &["Goodwill"]),
    ("assets", &["Assets"]),
    (
        "accounts_payable",
        &["AccountsPayableCurrent", "TradeAndOtherCurrentPayables"],
    ),
    (
        "current_liabilities",
        &["LiabilitiesCurrent", "CurrentLiabilities"],
    ),
    (
        "long_term_debt",
        &["LongTermDebtNoncurrent", "LongTermDebt"],
    ),
    ("liabilities", &["Liabilities"]),
    (
        "retained_earnings",
        &["RetainedEarningsAccumulatedDeficit", "RetainedEarnings"],
    ),
    (
        "equity",
        &[
            "StockholdersEquity",
            "EquityAttributableToOwnersOfParent",
            "StockholdersEquityIncludingPortionAttributableToNoncontrollingInterest",
            "Equity",
        ],
    ),
    (
        "liabilities_and_equity",
        &["LiabilitiesAndStockholdersEquity", "EquityAndLiabilities"],
    ),
];
fn ttm(v: &V, metric: &str) -> Option<V> {
    let ends = arr(&v["quarterly_period_ends"]);
    let annual = arr(&v["annual"][metric]).first();
    if let Some(a) = annual
        && ends.first().is_none_or(|end| s(end) <= s(&a["end"]))
    {
        return Some(a.clone());
    }
    if metric.starts_with("eps_") || ends.len() < 4 {
        return None;
    }
    let q = arr(&v["quarterly"][metric]).get(..4)?;
    if q.iter()
        .zip(ends)
        .any(|(r, end)| &r["end"] != end || r["unit"] != q[0]["unit"] || r["tag"] != q[0]["tag"])
    {
        return None;
    }
    let date = |v: &V| s(v).parse::<NaiveDate>().ok();
    for pair in q.windows(2) {
        if date(&pair[1]["end"])?.succ_opt()? != date(&pair[0]["start"])? {
            return None;
        }
    }
    if !(340..=385).contains(&(date(&q[0]["end"])? - date(&q[3]["start"])?).num_days()) {
        return None;
    }
    let sum = if let Some(n) = q
        .iter()
        .try_fold(0_i64, |sum, r| sum.checked_add(r["value"].as_i64()?))
    {
        json!(n)
    } else {
        json!(q.iter().map(|r| r["value"].as_f64()).sum::<Option<f64>>()?)
    };
    Some(
        json!({"value":sum,"start":q[3]["start"],"end":q[0]["end"],"unit":q[0]["unit"],"tag":q[0]["tag"],"derived":{"method":"sum of four contiguous single quarters","inputs":q}}),
    )
}
pub fn statements(
    sec: &Sec,
    ticker: &str,
    years: usize,
    quarters: usize,
    refresh: bool,
) -> Result<V> {
    let flow = [METRICS, INCOME, CASH].concat();
    let (mut v, facts) =
        finance::financials(sec, ticker, years.max(1), quarters.max(4), refresh, &flow)?;
    let mut statements = json!({});
    for (group, tags) in [
        ("income", [&METRICS[..4], INCOME].concat()),
        ("cash_flow", [&METRICS[4..], CASH].concat()),
        ("balance_sheet", BALANCE.to_vec()),
    ] {
        for (metric, alts) in tags {
            let mut line = json!({});
            for (window, n) in [("annual", years), ("quarterly", quarters)] {
                if group == "balance_sheet" {
                    let rows:Vec<_>=arr(&v[format!("{window}_period_ends")]).iter().take(n).filter_map(|end|{
 alts.iter().find_map(|tag|finance::rows(&facts,tag,s(&v["currency"])).filter(|r|r["end"]==*end&&r["start"].is_null()).max_by_key(|r|s(&r["filed"])).map(|r|json!({"value":r["val"],"unit":v["currency"],"tag":tag,"end":end,"form":r["form"],"accession":r["accn"],"filed":r["filed"],"cik":r["cik"]})))
 }).collect();
                    line[window] = json!(rows)
                } else {
                    line[window] = json!(arr(&v[window][metric]).iter().take(n).collect::<Vec<_>>())
                }
            }
            if group != "balance_sheet" {
                line["ttm"] = json!(ttm(&v, metric))
            }
            statements[group][metric] = line;
        }
    }
    let mut out = json!({"statements":statements,"ttm_policy":"annual if current; otherwise four contiguous same-tag quarters; no EPS sum or balance-sheet TTM"});
    for field in [
        "ticker",
        "cik",
        "currency",
        "warnings",
        "read_from_filing",
        "annual_period_ends",
        "quarterly_period_ends",
        "registrants",
        "latest_annual_filing",
        "entity_name",
    ] {
        out[field] = v[field].take()
    }
    for (key, n) in [
        ("annual_period_ends", years),
        ("quarterly_period_ends", quarters),
    ] {
        if let Some(a) = out[key].as_array_mut() {
            a.truncate(n)
        }
    }
    Ok(out)
}
pub fn compare(
    sec: &Sec,
    tickers: &[String],
    metric: &str,
    period: &str,
    years: usize,
) -> Result<V> {
    ensure!(
        (1..=50).contains(&tickers.len()) && (1..=100).contains(&years),
        "specify 1–50 companies and 1–100 periods"
    );
    let group = if BALANCE.iter().any(|v| v.0 == metric) {
        "balance_sheet"
    } else if CASH.iter().chain(&METRICS[4..]).any(|v| v.0 == metric) {
        "cash_flow"
    } else if INCOME.iter().chain(&METRICS[..4]).any(|v| v.0 == metric) {
        "income"
    } else {
        bail!("unknown metric: {metric}")
    };
    ensure!(
        period != "ttm" || group != "balance_sheet",
        "balance sheet values are instants, not TTM"
    );
    let mut results = vec![];
    for ticker in tickers {
        match statements(
            sec,
            ticker,
            years,
            if period == "quarterly" { years } else { 4 },
            false,
        ) {
            Ok(v) => {
                let value = &v["statements"][group][metric][period];
                results.push(json!({"ticker":ticker,"currency":v["currency"],"data":value,"warnings":v["warnings"],"missing":value.is_null()||value.as_array().is_some_and(Vec::is_empty)}))
            }
            Err(e) => results.push(json!({"ticker":ticker,"error":e.to_string()})),
        }
    }
    Ok(json!({"metric":metric,"period":period,"companies":results}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gap_prevents_ttm() {
        let mut v =
            json!({"quarterly_period_ends":["2026-03-31","2025-12-31","2025-09-30","2025-06-30"]});
        for (i, day) in ["2026-01-01", "2025-10-01", "2025-07-01", "2025-04-01"]
            .iter()
            .enumerate()
        {
            v["quarterly"]["sales"][i.to_string()] = json!({"start":day,"end":v["quarterly_period_ends"][i],"unit":"USD","tag":"Sales","value":10});
        }
        v["quarterly"]["sales"] = json!(
            fields(&v["quarterly"]["sales"])
                .map(|(_, r)| r)
                .collect::<Vec<_>>()
        );
        assert_eq!(ttm(&v, "sales").unwrap()["value"], 40);
        v["quarterly"]["sales"][2]["start"] = "2025-06-01".into();
        assert!(ttm(&v, "sales").is_none())
    }
}
