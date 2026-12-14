# Security

## Reporting a vulnerability

Open a private report through GitHub's [security advisories](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability) on this repository, or email the maintainer listed in `Cargo.toml`. Please do not open a public issue for an unfixed vulnerability.

You can expect an acknowledgement within a few days. This is a small, single-maintainer project, so fixes are best-effort.

## Threat model

skill-hub is a **local, single-user** tool. It is not designed to run as a shared service.

- The HTTP server binds `127.0.0.1` only and has no authentication. Anyone with access to your user account or a local port forward can use it. Do not expose it through a reverse proxy or `--host 0.0.0.0`.
- Scanning is read-only. It reads skill directories, `marketplace.json` files and plugin metadata; it does not execute any skill code.
- Writes happen only on explicit publish / install / unpublish, reconcile, compile or marketplace generation. Reconcile and compile write inside `~/.skill-hub`, an agent skills directory, the compiled target directories, or the project path you name.
- `reconcile` copies every replaced path to `~/.skill-hub/backups/<id>/` before writing, records the operation in `undo.json`, and refuses to replace content whose hash differs from the chosen truth.
- Uploads are capped at 20 MB. Zip entries are extracted with path-traversal checks; names are validated before they become directory names.
- Third-party sources are fetched with `curl` (falling back to a built-in HTTP client) and installed with `git clone --depth 1` into a temp directory. Only `http(s)`, `git@`, `file://` and absolute paths are accepted.
- Installing a third-party skill copies its files onto disk. Treat remote marketplaces the way you treat any npm/pip install: inspect before you install.

## Supported versions

The latest tagged release receives fixes. Older releases are not maintained.
