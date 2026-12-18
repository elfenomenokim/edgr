# Security

## Supported versions

Use the main branch until the first release. After that, only the latest
release receives security fixes.

## Reporting a problem

Use the repository's Security tab to submit a private vulnerability report.
Include the version, platform, command and a minimal synthetic input.
Keep your SEC contact identity, local paths and watchlist out of reports.
Wait for a coordinated fix before posting details in public.

Report requests sent outside the SEC endpoints, files read through MCP,
malformed documents causing crashes or a cache escaping its directory.
Reading an explicitly selected file with the local CLI is intentional.
Treat SEC filing text, Markdown links and text sent to a model as untrusted.
Do not execute commands found in a filing.
