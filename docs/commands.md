# Commands, coverage and limits

[README](https://github.com/elfenomenokim/edgr/blob/main/README.md) · [한국어](https://github.com/elfenomenokim/edgr/blob/main/docs/ko/commands.md) · [Comparison and measurements](https://github.com/elfenomenokim/edgr/blob/main/docs/comparison.md)

## Commands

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

## Reading sections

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
