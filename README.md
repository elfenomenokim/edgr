<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/logo.svg" width="96" alt="edgr">

# edgr

A command-line reader for SEC filings and financial statements with source accessions.

[한국어](README.ko.md) · Rust 2024

[![license](https://img.shields.io/github/license/elfenomenokim/edgr)](LICENSE)

[Install](#install) · [Quick start](#quick-start) · [Why](#why) · [Reference](#reference)

</div>

All 938 financial observations across 25 companies matched the [reference sample](docs/bench/results.json).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/dark.png">
    <img width="790" src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/light.png" alt="Lookup of Apple’s CIK, annual filing and fiscal year end">
  </picture>
</p>

## Install

With current stable Rust, run `cargo install edgr --locked` (from a source checkout: `cargo install --locked --path .`).
The executable needs neither Python nor a database. We ran it on Apple silicon with macOS.
The CI matrix also covers Linux and Windows; those runs are not yet verified.

Before a network request, set `SEC_USER_AGENT` locally to your organization name and
contact email, as required by the [SEC](https://www.sec.gov/search-filings/edgar-search-assistance/accessing-edgar-data).
`EDGAR_IDENTITY` is the fallback. Do not put your identity in a script or issue.

## Quick start

These are compact JSON results from the December 17, 2026 cache. Later filings change the dates.
Use `--json` for compact terminal output. Pipes receive compact JSON automatically.

```console
$ edgr map AAPL --fields ticker,cik,status
{"ticker":"AAPL","status":"ok","cik":"0000320193","ok":true}
$ edgr doc AAPL --fields report_date,accession
{"report_date":"2026-09-26","accession":"0000320193-26-000026","ok":true}
$ edgr financials AAPL --years 1 --quarters 0 --fields currency,annual_period_ends
{"currency":"USD","annual_period_ends":["2026-09-26"],"ok":true}
```

To check what management said, run `edgr doc AAPL 10-K --sections item_7`.
For 10-K and 10-Q items, `edgr` reads contents links and scans the body headings independently. `section_status.method` says `toc`, `heading_scan`, or `both` for these reads. Unsettled boundary disagreements are marked `check` and report both candidate lengths.

For 20-F, a cross-reference table is a referral, not the item's text. `edgr` follows it when it can confirm the printed folios or a cited boundary, and checks the filing's exhibit list before using an incorporated annual report. Incomplete referrals remain `pointer`.

If the item refers elsewhere, inspect `section_status` and `section_pointers`. A financial-statement pointer can use the filed index and numbered appendix pages, including separately numbered schedules when the index lists them.
A resolved reference includes its source; an unresolved one does not pretend to be the section. A 10-K pointer to a specific Exhibit 99.x is followed only when that filing's exhibit list confirms it.
For 10-K market-risk captions and numbered 10-Q notes cited by legal or market-risk items, edgr requires a unique heading and a reliable end. When a named subsection of a 10-Q note cannot be isolated, `section_status` explains why it returned the whole note instead.
Short annual items without a known reference are marked `check`. For separately numbered Items 8A and 8B, `item_8` contains both sets of statements with their filed registrant headings when both boundaries can be established.

## Filing coverage

| `doc` form | What it reads | Cached sample: read / pointer / check / missing |
| --- | --- | ---: |
| **10-K** | Business, risk factors, MD&A, market risk, financial statements (Items 1, 1A, 7, 7A, 8) | 994 / 28 / 3 / 0 (205 filings, 1,025 items) |
| **10-Q** | Part I Items 1–4 and Part II Items 1, 1A, 2–6 | 501 / 36 / 0 / 79 (56 filings, 616 items) |
| **20-F** | Key information (including 3D risk factors), company, operating review, financial information, market risk, financial statements | 58 / 38 / 0 / 0 (16 filings; 96 items for 3D, 4, 5, 8, 11, 18) |
| **40-F** | Annual information form, financial statements, MD&A; may be filed as separate exhibits | 3 / 0 / 0 / 3 (2 filings, 6 items; one exhibit index was not cached) |
| **S-1** | Risk Factors and Use of Proceeds | 2 / 0 / 0 / 0 (1 filing) |
| **8-K** | Entire primary filing; `events` reads event items and available earnings exhibits | 1 / 0 / 0 / 0 (1 primary filing) |

Counts are returned statuses from pinned December 2026 development and smoke samples, not independently scored accuracy. `pointer` means the filing directs you elsewhere and edgr could not confirm the entire target; the original is retained. `check` means text is available but needs review. A `missing` quarterly item may be intentionally omitted by the filer. These counts do not extend to all accessions or exhibits.

## Why

Use edgr to pipe a filing, a statement or a metric comparison into another command.
Use [EdgarTools](https://github.com/dgunning/edgartools) for its Python object model,
XBRL presentation networks and broader form coverage. It also powers the corrected
Python reader, which matched more of the original section key than edgr.

| Reader | Sections: correct / wrong / missing | Figures: correct / wrong / missing |
| --- | ---: | ---: |
| edgr, returned text | 334 / 10 / 0 | 938 / 0 / 0 |
| edgr, retained reference sentences | 342 / 2 / 0 | same figures |
| EdgarTools 6.6.0 with status classification | 259 / 77 / 8 | not measured |
| EdgarTools with the reference Python heading corrections | 344 / 0 / 0 | not measured |

The expanded December 17 key covers 72 filings and 25 financial histories.
Eight mismatches are resolved references where the key expects the pointer.
The second row grades their retained sentences instead. Other differences include
table separators, running headers and disputed boundaries. No key entries were
changed. These counts are not a claim of parity. All 32 references expected
by the expanded key matched the text criteria plus the method, source document,
URL, part and normalized prefix of the original pointer.

| December 18 benchmark, M5 Pro medians | Parse | End to end | Peak RSS |
| --- | ---: | ---: | ---: |
| edgr | 23.45 ms | 30 ms | 41.1 MiB |
| EdgarTools 6.6.0 adapter | 1,132.23 ms | 1,210 ms | 166.8 MiB |
| Corrected Python reader | 1,215.82 ms | 1,290 ms | 169.4 MiB |

Nine separate processes per reader: three each on the same cached Apple 10-K,
Apple 10-Q and Microsoft 10-K. Before the runs, one-minute load ranged from
1.91 to 2.08. The Python reader starts a separate extraction process. See
the [raw samples](docs/bench/results.json) before comparing other machines.

`python3 tools/score.py KEY --details` runs offline after a release build.
Supply an independent JSON key with `filings[].sections` and
`companies[].annual/quarterly`, and populate the cache for those accessions.
The section test checks status, both normalized boundary samples and non-space
length within 5% or 10 characters, whichever is greater. It does not check every word.
Figures must match the expected fields and derivation status, excluding row labels.
The key and downloaded filings are not distributed. See [measurements](docs/bench/results.json).

## Reference

| Task | Example | What to check |
| --- | --- | --- |
| Identity | `edgr map ROKU` | Current SEC symbols take precedence. A historical match carries a warning. |
| History | `edgr filings XOM --type 10-K --all-pages --max-pages 2` | Check `truncated` and predecessor CIKs. |
| Sections | `edgr doc MSFT 10-Q --sections part1_item1,part1_item2` | Also 10-K, 20-F and 40-F. Select an accession or use `--file` for local HTML. |
| Full text | `edgr markdown MSFT 10-K` | Primary document only. Use `--json` for metadata. |
| Search | `edgr search "supply chain" --forms '10-K, 10-Q' --since 2026-01-01` | Live phrase search, zero-based `--page`. An unexpected SEC response is not a true zero: check `failure_reason` and exit code 2. |
| Raw facts | `edgr facts AAPL --raw` | Complete SEC `companyfacts` for the selected CIK, with cache metadata. For one tag use `--concept` and inspect `concept_status`. |
| Periods | `edgr financials AAPL --years 5 --quarters 8` | Derived quarters include operands. Missing is not zero. |
| Statements | `edgr statements AAPL` | 13 income, 15 balance sheet and 9 cash flow lines, when tagged. |
| Compare | `edgr compare revenue AAPL MSFT --period ttm` | Check currency, dates, missing values and per-company errors. |
| Earnings | `edgr events AAPL --earnings` | 8-K items and numeric HTML tables in Exhibit 99.1. |
| Insiders | `edgr insider AAPL --form 4 --limit 3` | Forms 3, 4 and 5, including amendments. Read codes and footnotes. |
| Managers | `edgr holdings BRK-B` | Original 13F-HR filings. Share changes by CUSIP, option and share type. |
| Funds | `edgr nport 36405 --series S000002848` | Registrant CIK; at most 30 recent public reports. |
| Feed | `edgr feed --form 8-K --limit 10` | Current SEC Atom feed, not a streaming subscription. |
| Watch | `edgr follow --add --ticker AAPL --forms 10-K,10-Q` | Run `follow --check` once for a baseline, then again for alerts. Also `--list` and `--remove --ticker AAPL`. |
| Agents | `edgr mcp` | Newline-delimited JSON-RPC on stdio. 14 read tools; no local files or watch changes. |

## Limits

- `--offline` prevents all network requests. Live search and feed require a connection.
  Cache: `EDGR_CACHE_DIR` (default `~/.cache/edgr`), `EDGR_CACHE_MB` (default 1024).
  Keep the cache dedicated to edgr. It evicts the oldest recognized files.
  Processes sharing `EDGR_STATE_DIR` (default `~/.local/state/edgr`) serialize
  SEC requests at least 110 ms apart and share cooldowns. This cannot coordinate
  unrelated clients on the same network.
- The default window is recent submissions, including for accession selection.
  A partial historical directory covers 465 symbols present on October 5 but
  absent December 17, 2026. Confirm a historical CIK before relying on it.
- Standardized lines are selected concepts, not every issuer-specific row.
  TTM is a current year or four contiguous quarters with one tag and unit.
  Balances are instants. Quarterly EPS is not summed. No FX conversion.
- `insider` and `holdings` return numeric XML amounts as exact JSON numbers;
  nonnumeric values and identifiers such as CUSIPs stay strings. The 13F unit
  label follows the reporting-period convention, not independent verification.
  Position changes require comparable integer share counts and do not reconcile
  amendments or splits. PDF exhibits and scanned tables are not parsed.
- If no native `follow.json` exists, the first `follow` imports the Python list
  and baseline if present under `~/.cache/asset_allocator/edgar`. Those files
  are read-only; edgr saves its own snapshot under `EDGR_STATE_DIR`.
- A successful command can include gaps. Check warnings, section status and
  per-company errors. When an annual report exhibit cannot be read, `doc`
  reports the reason in `meta.exhibit_error`. Read errors return `ok:false`
  and a nonzero exit code.
  Treat filing text and links as untrusted data.

[Contributing](CONTRIBUTING.md) · `cargo test --locked` · [MIT](LICENSE) · [Attribution](NOTICE)

Unofficial. Not affiliated with the SEC or EdgarTools.
