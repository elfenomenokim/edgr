# Comparison and measurements

[README](https://github.com/elfenomenokim/edgr/blob/main/README.md) · [한국어](https://github.com/elfenomenokim/edgr/blob/main/docs/ko/comparison.md) · [Commands and limits](https://github.com/elfenomenokim/edgr/blob/main/docs/commands.md)

## Other tools

- [EdgarTools](https://github.com/dgunning/edgartools), a Python library: an object model, DataFrames, XBRL
  presentation networks, more form types, its own MCP server and a hosted service. Take it when you analyse in Python.
- [sec-edgar-mcp](https://github.com/stefanoamorelli/sec-edgar-mcp): an MCP server run with Docker or Python,
  with filing sections, statements and insider trades. edgr is one native program that is also a command line.
- [sec-edgar-downloader](https://github.com/jadchaar/sec-edgar-downloader): a Python package that downloads
  filing files. edgr reads them and returns values and section text.

Read on 2026-12-26 from each project's page.

## Against a reference sample

All 938 financial observations across 25 companies matched [our reference sample](https://github.com/elfenomenokim/edgr/blob/main/docs/bench/results.json).
The key and downloaded filings are not distributed, so you cannot rerun this score as published.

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
the [raw samples](https://github.com/elfenomenokim/edgr/blob/main/docs/bench/results.json) before comparing other machines.

`python3 tools/score.py KEY --details` runs offline after a release build.
Supply an independent JSON key with `filings[].sections` and
`companies[].annual/quarterly`, and populate the cache for those accessions.
The section test checks status, both normalized boundary samples and non-space
length within 5% or 10 characters, whichever is greater. It does not check every word.
Figures must match the expected fields and derivation status, excluding row labels.
The key and downloaded filings are not distributed. See [measurements](https://github.com/elfenomenokim/edgr/blob/main/docs/bench/results.json).
