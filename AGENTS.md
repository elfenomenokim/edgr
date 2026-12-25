# edgr

## Set up for a user

1. Check `rustc --version` and `cargo --version`. Use current stable Rust.
   If unavailable, direct the user to https://rustup.rs/.
2. From the checkout, run `cargo install --locked --path .`. Check that
   Cargo's bin directory is on PATH and run `edgr --version`.
3. Ask the user to set SEC_USER_AGENT locally with their name or organization
   and a valid contact email, in ASCII letters. Do not ask them to paste it in a message.
4. Run `edgr map AAPL --fields ticker,cik,status`. Expect status "ok" and
   CIK "0000320193". Use `--offline` only after caching the data.
5. For a stale-cache warning, refresh the relevant input. For a rate limit,
   wait for the stated cooldown. Do not rotate identities or bypass it.

## Development

Use `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
`cargo test --locked` and `cargo build --release --locked`. Keep tests offline.
Use local HTML and an independent key with `python3 tools/score.py KEY`.
Keep downloaded filings, local state and identities out of Git.

- `net.rs` owns transport, locking and bounded storage.
- `company.rs` owns ticker selection, registrants and filing windows.
- `html.rs`, `sections.rs`, `pages.rs`, `references.rs` and `canada.rs`
  own text, headings, page ranges and cross-references.
- `finance.rs`, `inline.rs` and `statements.rs` own financial data.
- `events.rs` and `forms.rs` parse exhibits, ownership and fund reports.
- `main.rs` and `mcp.rs` share execution. Keep transport logic separate.

## Code Review Rules

Report incorrect dates, units, registrants, boundaries and source accessions.
A pointer sentence is not a substantive section. Do not invent missing values,
add balances over time or report an inferred quarter as directly filed.
Reject regressions that expose private files, make unexpected network calls,
break the shared SEC cooldown or let MCP change the watchlist.
Keep stdout machine-readable, tests deterministic and unsafe code forbidden.
