# Changelog

## 0.1.1 - 2026-12-26

### Changed

- New, shorter README in English and Korean. Commands, coverage, limits, comparison and measurements moved to `docs/`.

### Fixed

- The message for a missing or unusable `SEC_USER_AGENT` says to write it in plain English (ASCII) letters; a Korean name was refused without saying why.

## 0.1.0 - 2026-12-18

### Added

- SEC lookup, filing text, search and a local watchlist.
- Standardized financial lines, quarterly derivations and TTM.
- Earnings exhibits, ownership reports, holdings and the current feed.
- Markdown output and a read-only MCP stdio server.

### Improved filing text

- Read linked contents and printed headings independently. Report uncertain boundaries as `check`, with both candidate lengths when the readers disagree.
- Read quarterly statements and notes even when a printed folio follows the heading or the contents link names the registrant. Preserve explicit “not applicable” answers.
- Follow verifiable 20-F page ranges, numbered notes and annual reports listed in the same SEC accession. Keep unresolved cross-references as pointers instead of returning the index as if it were the filing text.
- Preserve filed referral text and identify the source document when edgr follows a reference.
