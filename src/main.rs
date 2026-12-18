#![forbid(unsafe_code)]
mod archive;
mod canada;
mod company;
mod events;
mod finance;
mod foreign;
mod form;
mod forms;
mod html;
mod inline;
mod mcp;
mod net;
mod pages;
mod references;
mod sections;
mod statements;
mod watch;
use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand};
use net::Sec;
use serde_json::{Value as V, json};
use std::{
    io::{self, IsTerminal, Write},
    path::PathBuf,
};
fn s(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
fn arr(v: &V) -> &[V] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn fields(v: &V) -> impl Iterator<Item = (&String, &V)> {
    v.as_object().into_iter().flatten()
}
macro_rules! re {
    ($pat:expr) => {{
        static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new($pat).expect("static regular expression")
        });
        &*RE
    }};
}
use re;
#[derive(Parser)]
#[command(version, about, arg_required_else_help = true)]
struct Cli {
    /// Emit compact JSON (automatic for pipes)
    #[arg(long, global = true)]
    json: bool,
    /// Never connect to the SEC
    #[arg(long, global = true)]
    offline: bool,
    /// Comma-separated top-level fields
    #[arg(long, global = true, value_delimiter = ',')]
    fields: Vec<String>,
    #[command(subcommand)]
    cmd: Command,
}
#[derive(Subcommand)]
enum Command {
    /// Resolve a ticker or look up a numeric CIK
    Map {
        ticker: String,
        #[arg(long)]
        refresh: bool,
    },
    /// List submissions across registrants
    Filings {
        ticker: String,
        #[arg(long = "type")]
        form: Option<String>,
        #[arg(long, default_value = "")]
        since: String,
        #[arg(long)]
        refresh: bool,
        #[arg(long)]
        all_pages: bool,
        #[arg(long, default_value_t = 0)]
        max_pages: usize,
        #[arg(long, default_value_t = 7.)]
        max_cache_age_days: f64,
    },
    /// Query live EDGAR full-text search
    Search {
        query: String,
        #[arg(long)]
        forms: Option<String>,
        #[arg(long)]
        since: Option<String>,
        #[arg(long)]
        until: Option<String>,
        #[arg(long, default_value_t = 0)]
        page: usize,
    },
    /// Maintain a local watchlist or check for new filings
    Follow(watch::Follow),
    /// Inspect raw company facts, including stopped tags
    Facts {
        ticker: String,
        #[arg(long)]
        concept: Option<String>,
        /// Return the selected registrant's complete SEC companyfacts payload
        #[arg(long, conflicts_with = "concept")]
        raw: bool,
        #[arg(long)]
        refresh: bool,
        #[arg(long, default_value_t = 7.)]
        max_cache_age_days: f64,
    },
    /// Annual amounts and single quarters, with operands for derived values
    Financials {
        ticker: String,
        #[arg(long, default_value_t = 5)]
        years: usize,
        #[arg(long, default_value_t = 8)]
        quarters: usize,
        #[arg(long)]
        refresh: bool,
    },
    /// Standardized statements including TTM and instant balances
    Statements {
        ticker: String,
        #[arg(long, default_value_t = 5)]
        years: usize,
        #[arg(long, default_value_t = 8)]
        quarters: usize,
        #[arg(long)]
        refresh: bool,
    },
    /// Compare a statement line without mixing currencies or periods
    Compare {
        metric: String,
        #[arg(required = true, value_delimiter = ',')]
        tickers: Vec<String>,
        #[arg(long,default_value="annual",value_parser=["annual","quarterly","ttm"])]
        period: String,
        #[arg(long, default_value_t = 3)]
        limit: usize,
    },
    /// Read 8-K items and the associated earnings exhibit tables
    Events {
        ticker: String,
        #[arg(long)]
        accession: Option<String>,
        #[arg(long)]
        earnings: bool,
    },
    /// Read original and amended ownership disclosures
    Insider {
        ticker: String,
        #[arg(long,value_parser=["3","4","5"])]
        form: Option<String>,
        #[arg(long, default_value_t = 1)]
        limit: usize,
        #[arg(long)]
        accession: Option<String>,
    },
    /// Compare a manager's original 13F-HR to the prior quarter
    Holdings {
        ticker: String,
        #[arg(long)]
        accession: Option<String>,
    },
    /// List a fund's NPORT-P positions using its registrant CIK
    Nport {
        ticker: String,
        #[arg(long)]
        series: Option<String>,
        #[arg(long)]
        accession: Option<String>,
    },
    /// Latest SEC filings in the current Atom feed
    Feed {
        #[arg(long)]
        form: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Read the primary document as Markdown
    Markdown {
        ticker: String,
        #[arg(default_value = "10-K")]
        form: String,
        #[arg(long)]
        accession: Option<String>,
    },
    /// Serve the read-only tools over stdio
    Mcp,
    /// Read sections with boundaries, pointers and gap notes
    Doc(DocOptions),
}
#[derive(clap::Args)]
struct DocOptions {
    ticker: String,
    #[arg(default_value = "10-K")]
    form: String,
    #[arg(long)]
    accession: Option<String>,
    #[arg(long, value_delimiter = ',')]
    sections: Vec<String>,
    #[arg(long)]
    no_cache: bool,
    #[arg(long, default_value_t = 7.)]
    max_cache_age_days: f64,
    #[arg(long)]
    file: Option<PathBuf>,
}
fn execute(sec: &Sec, cmd: Command) -> Result<V> {
    use company::{Options, filings};
    match cmd {
        Command::Map { ticker, refresh } => company::lookup(sec, &ticker, refresh),
        Command::Filings {
            ticker,
            form,
            since,
            refresh,
            all_pages,
            max_pages,
            max_cache_age_days,
        } => {
            let mut v = filings(
                sec,
                &ticker,
                Options {
                    refresh,
                    all: all_pages,
                    max: max_pages,
                    since: &since,
                    ttl: Some(max_cache_age_days),
                    ..Default::default()
                },
            )?;
            let rows = v["filings"].as_array_mut().context("filings")?;
            rows.retain(|r| {
                form.as_ref()
                    .is_none_or(|f| f.eq_ignore_ascii_case(s(&r["form"])))
                    && s(&r["filing_date"]) >= since.as_str()
            });
            v["count"] = rows.len().into();
            if v["truncated"] == true {
                eprintln!("Older filings may exist: use --all-pages.")
            }
            Ok(v)
        }
        Command::Search {
            query,
            forms,
            since,
            until,
            page,
        } => watch::search(sec, &query, forms, since, until, page),
        Command::Follow(opt) => watch::follow(sec, opt),
        Command::Facts {
            ticker,
            concept,
            raw,
            refresh,
            max_cache_age_days,
        } => finance::facts(sec, &ticker, concept, raw, refresh, max_cache_age_days),
        Command::Financials {
            ticker,
            years,
            quarters,
            refresh,
        } => Ok(finance::financials(sec, &ticker, years, quarters, refresh, finance::METRICS)?.0),
        Command::Statements {
            ticker,
            years,
            quarters,
            refresh,
        } => statements::statements(sec, &ticker, years, quarters, refresh),
        Command::Compare {
            tickers,
            metric,
            period,
            limit,
        } => statements::compare(sec, &tickers, &metric, &period, limit),
        Command::Events {
            ticker,
            accession,
            earnings,
        } => events::events(sec, &ticker, accession.as_deref(), earnings),
        Command::Insider {
            ticker,
            form,
            limit,
            accession,
        } => forms::insider(sec, &ticker, form.as_deref(), limit, accession.as_deref()),
        Command::Holdings { ticker, accession } => {
            forms::holdings(sec, &ticker, accession.as_deref())
        }
        Command::Nport {
            ticker,
            series,
            accession,
        } => forms::nport(sec, &ticker, series.as_deref(), accession.as_deref()),
        Command::Feed { form, limit } => forms::feed(sec, form.as_deref(), limit),
        Command::Markdown {
            ticker,
            form,
            accession,
        } => {
            let sub = filings(sec, &ticker, Default::default())?;
            let r = company::select(&sub, &form, accession.as_deref())?;
            let url = company::url(r)?;
            let body = sec.document(s(&r["accession"]), &url, false)?;
            Ok(
                json!({"filing":r,"filing_url":url,"markdown":events::markdown(&html::Document::parse(&body))}),
            )
        }
        Command::Mcp => bail!("cannot nest MCP sessions"),
        Command::Doc(options) => document(sec, options),
    }
}
fn document(sec: &Sec, options: DocOptions) -> Result<V> {
    use company::{Options, filings};
    let DocOptions {
        ticker,
        form,
        accession,
        sections,
        no_cache,
        max_cache_age_days,
        file,
    } = options;
    let form = form.to_uppercase();
    let (body, mut meta) = if let Some(path) = file {
        (std::fs::read_to_string(path)?, json!({"source":"file"}))
    } else {
        let sub = filings(
            sec,
            &ticker,
            Options {
                refresh: no_cache,
                ttl: Some(max_cache_age_days),
                ..Default::default()
            },
        )?;
        let row = company::select(&sub, &form, accession.as_deref())?;
        let url = company::url(row)?;
        let text = sec.document(s(&row["accession"]), &url, no_cache)?;
        (
            text,
            json!({"cik":row["cik"],"ticker_cik":sub["cik"],"filing_date":row["filing_date"],"report_date":row["report_date"],"accession":row["accession"],"filing_url":url,"submissions_cache":sub["cache"],"stale_submissions_cache":sub["stale_cache"]}),
        )
    };
    meta["ticker"] = ticker.to_uppercase().into();
    meta["form_type"] = form.clone().into();
    let start = std::time::Instant::now();
    let base = form::base_form(&form);
    let doc = if matches!(base.as_str(), "10-K" | "10-KT" | "10-Q" | "10-QT") {
        html::Document::parse_headed(&body)
    } else if matches!(base.as_str(), "20-F" | "20-FT") {
        html::Document::parse_paginated(&body)
    } else {
        html::Document::parse(&body)
    };
    let (mut parsed, scopes) = if base == "40-F" {
        (
            canada::extract(sec, &doc, &meta, &sections)?,
            sections::ReferenceScopes::default(),
        )
    } else {
        sections::extract(&doc, &form, &sections, body.contains("ix:non"))?
    };
    match base.as_str() {
        "10-K" => references::follow(sec, &doc, &meta, &scopes, &mut parsed),
        "10-Q" => references::follow_quarter(&doc, &meta, scopes.quarter, &mut parsed),
        "20-F" | "20-FT" => foreign::follow(sec, &doc, &meta, &mut parsed),
        _ => (),
    }
    if std::env::var_os("EDGR_TIMING").is_some() {
        eprintln!("parse_ms={:.3}", start.elapsed().as_secs_f64() * 1000.)
    }
    if let V::Object(fields) = parsed {
        meta.as_object_mut().unwrap().extend(fields)
    }
    Ok(meta)
}
fn emit(v: &V, compact: bool) -> Result<()> {
    let mut out = io::stdout().lock();
    if compact {
        serde_json::to_writer(&mut out, v)?
    } else {
        serde_json::to_writer_pretty(&mut out, v)?
    }
    writeln!(out)?;
    Ok(())
}
fn error_output(e: &anyhow::Error) -> (i32, V) {
    if let Some(search) = e.downcast_ref::<watch::UnexpectedSearch>() {
        (2, search.output())
    } else {
        (
            1,
            json!({"ok":false,"error":{"code":"read_failed","message":format!("{e:#}")}}),
        )
    }
}

fn main() {
    let cli = Cli::parse();
    let compact = cli.json || !io::stdout().is_terminal();
    let sec = Sec::new(cli.offline);
    if matches!(cli.cmd, Command::Mcp) {
        if let Err(e) = mcp::serve(&sec) {
            eprintln!("edgr mcp: {e}");
            std::process::exit(1)
        }
        return;
    }
    let markdown =
        matches!(cli.cmd, Command::Markdown { .. }) && !cli.json && cli.fields.is_empty();
    match execute(&sec, cli.cmd) {
        Ok(mut v) => {
            if markdown {
                if io::stdout()
                    .lock()
                    .write_all(s(&v["markdown"]).as_bytes())
                    .is_err()
                {
                    std::process::exit(1)
                }
                return;
            }
            if v["stale_cache"] == true || v["stale_submissions_cache"] == true {
                eprintln!("[stale-cache] refresh before using current figures")
            }
            if !v["succession_unreviewed"].is_null() {
                eprintln!("{}", v["succession_unreviewed"])
            }
            for note in arr(&v["warnings"]) {
                eprintln!("{}", s(note))
            }
            if let Some(obj) = v.as_object_mut() {
                if !cli.fields.is_empty() {
                    obj.retain(|k, _| cli.fields.contains(k))
                }
                obj.insert("ok".into(), true.into());
            }
            if emit(&v, compact).is_err() {
                std::process::exit(1)
            }
        }
        Err(e) => {
            eprintln!("edgr: {e:#}");
            let (code, output) = error_output(&e);
            let _ = emit(&output, true);
            std::process::exit(code)
        }
    }
}
