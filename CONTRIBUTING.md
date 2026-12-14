# Contributing

Thanks for taking a look. This is a small project; issues and pull requests are both welcome.

## Before you start

- For anything larger than a bug fix, open an issue first so we can agree on the shape.
- Search existing issues before filing a new one.
- Security problems go through [SECURITY.md](SECURITY.md), not the public issue tracker.

## Development setup

Requirements: Rust 1.75+, Node 20+, `git` and `curl` on PATH.

```bash
cargo build --release          # builds skillhub (CLI + web server)
cargo test --workspace         # 116 unit + 9 HTTP API + 8 CLI tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check

cd web
npm ci
npm test                       # 8 frontend tests (vitest + jsdom)
npm run build
```

The server embeds `web/dist` at compile time, so build the frontend before a release build if you want the real UI; for backend-only work, CI stubs `web/dist/index.html`.

Run the app:

```bash
cargo run -p hub-cli -- serve --web web/dist   # live frontend from disk
./target/release/skillhub serve                # embedded frontend
```

Use `--home /tmp/some-dir` to run against a throwaway directory instead of your real `$HOME`.

## Code layout

```
crates/hub-core     scanning, topology, checks, reconcile, compile, registry, marketplaces
crates/hub-cli      skillhub CLI + serve
crates/hub-server   axum API + embedded SPA (also runnable as skillhub-server)
web                 React + tea-component console
packaging           Homebrew formula template
scripts             release helpers (formula rendering)
```

## Pull requests

- Keep changes focused; one concern per PR.
- Add a test for behavior changes. `cargo test --workspace` must pass.
- Run `cargo fmt` and clippy before pushing; CI rejects warnings.
- Match the surrounding code: comments are sparse, names are explicit, errors carry context.
- If you change the HTTP API or `config.toml`, update the README.

## Platform support

macOS, Linux and Windows x86_64. Paths and symlink handling are covered by the test suite on all three; the CI matrix runs on `ubuntu-latest`, `macos-latest` and `windows-latest`.

## License

By contributing you agree your work is released under the [MIT License](LICENSE).
