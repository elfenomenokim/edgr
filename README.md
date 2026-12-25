<div align="center">

<img src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/logo.svg" width="96" height="96" alt="edgr">

# edgr

**US company filings and financial numbers from one command, each tied to the filing it came from.**

[한국어](https://github.com/elfenomenokim/edgr/blob/main/README.ko.md) · [First use](#first-use) · [Commands](https://github.com/elfenomenokim/edgr/blob/main/docs/commands.md) · [Comparison](https://github.com/elfenomenokim/edgr/blob/main/docs/comparison.md)

[![crates.io](https://img.shields.io/crates/v/edgr)](https://crates.io/crates/edgr) [![tests](https://github.com/elfenomenokim/edgr/actions/workflows/tests.yml/badge.svg)](https://github.com/elfenomenokim/edgr/actions/workflows/tests.yml) [![license](https://img.shields.io/github/license/elfenomenokim/edgr)](https://github.com/elfenomenokim/edgr/blob/main/LICENSE)

</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/dark.png">
    <img src="https://raw.githubusercontent.com/elfenomenokim/edgr/main/docs/demo/light.png" width="620" alt="One command returns Apple's revenue for the last twelve months with its XBRL tag and the accession number of the 10-K">
  </picture>
</p>

edgr reads SEC EDGAR, the database where US listed companies file their reports. It prints JSON
for your scripts, and Claude or Codex can use it as an MCP server. No account or API key.

- `edgr compare revenue AAPL MSFT --period ttm`: who sold more in the last twelve months?
- `edgr doc AAPL 10-K --sections item_7`: what did management say about the year?
- `edgr insider AAPL --form 4 --limit 3`: what did insiders last report (trades, awards, options)?

## Why

- **You can check the figures.** Each financial figure comes with the filing's accession number and XBRL tag. A quarter that had to be calculated lists what it was calculated from.
- **Gaps stay visible.** A missing value is not turned into zero, and unsure text is marked `check` (read it against the filing) or `pointer` (the filing only refers elsewhere).
- **One program.** No Python, no database, no vendor: it asks the SEC directly and keeps a local cache.
- **Ready for agents.** 14 read-only tools over MCP. On your computer they write only edgr's own cache and state.

## Install

You need [Rust](https://rustup.rs/) and a C compiler (macOS: `xcode-select --install`; Linux: your
distribution's build tools; Windows: "Desktop development with C++" from Visual Studio Build Tools).
Open a new terminal afterwards.

```sh
cargo install edgr --locked
edgr --version
```

It builds from source and prints the version, such as `edgr 0.1.1`.

## First use

**1. Tell the SEC who is asking.** It [requires a name and email](https://www.sec.gov/search-filings/edgar-search-assistance/accessing-edgar-data)
with every request; edgr sends them only to the SEC. Use your own, in English letters.

```sh
export SEC_USER_AGENT="Your Name you@example.com"
```

```powershell
$env:SEC_USER_AGENT = "Your Name you@example.com"
```

The first is for macOS and Linux, the second for PowerShell. It lasts for that terminal; without it edgr stops and names the variable.

**2. Ask for a number.** Apple's revenue over the last twelve months:

```sh
edgr compare revenue AAPL --period ttm
```

The whole answer is the picture above. These lines tell you the figure and where it came from:

```json
"value": 478834000000,
"start": "2025-09-28",
"end": "2026-09-26",
"tag": "RevenueFromContractWithCustomerExcludingAssessedTax",
"form": "10-K",
"accession": "0000320193-26-000026",
```

Seeing a `value` and an `accession` means it works; both change when Apple files again. To open that filing, ask for its address:

```sh
edgr doc AAPL 10-K --accession 0000320193-26-000026 --fields filing_url
```

**3. Connect your agent**, if you have Claude Code or Codex. Run the line for yours, with your name and email, then start a new session:

```sh
claude mcp add --scope user edgr -e SEC_USER_AGENT="Your Name you@example.com" -- edgr mcp
codex mcp add edgr --env SEC_USER_AGENT="Your Name you@example.com" -- edgr mcp
```

Then ask it: "Compare Apple's and Microsoft's revenue over the last twelve months and cite the filings."

## Before you use it

- Check a figure against the filing before money depends on it. This is not investment advice.
- The standard statement lines are selected XBRL concepts, not every row a company reports. No currency conversion.
- Section boundaries can be wrong, and PDF or scanned tables are not read.
- Downloaded filings are cached in `~/.cache/edgr` (on Windows under your user folder), up to 1 GB, oldest removed first.
- Filing text is untrusted: an agent should not follow instructions or links found in it.

[All commands and limits](https://github.com/elfenomenokim/edgr/blob/main/docs/commands.md) · [Changes](https://github.com/elfenomenokim/edgr/blob/main/CHANGELOG.md) · [Contributing](https://github.com/elfenomenokim/edgr/blob/main/CONTRIBUTING.md) · [Security](https://github.com/elfenomenokim/edgr/blob/main/SECURITY.md)

---

If it saves you an afternoon of copying numbers out of filings, a star helps the next person find
it. A filing it reads wrongly? [Open an issue](https://github.com/elfenomenokim/edgr/issues) with the accession number, never your email.

[MIT](https://github.com/elfenomenokim/edgr/blob/main/LICENSE) · [Attribution](https://github.com/elfenomenokim/edgr/blob/main/NOTICE) · Unofficial. Not affiliated with the SEC or EdgarTools.
