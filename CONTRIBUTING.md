# Contributing to edgr

## Before you start

For a new command or an output change, open an issue with an example.
For an extraction problem include the public accession, form and item.
Do not post credentials, private paths or your SEC contact identity.
Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## Set up

Use current stable Rust and Cargo. From the repository root:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

For an offline smoke test, run `cargo run --locked -- --offline --help`.
Tests use small local inputs. They must not contact the SEC.

## Send a patch

- Describe what a user can now read or what used to go wrong.
- Show a small reproduction, not an entire filing or local cache.
- For financial changes include units, dates and an accession.
- For parser changes check the first and last sentence.
- Keep CLI and MCP outputs consistent and document contract changes.
- Update the changelog and both READMEs when behavior changes.
- List tested and untested platforms.
- Review [AGENTS.md](AGENTS.md) before submitting.
