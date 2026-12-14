# Releasing

1. **Pick the version and update every place it lives**
   - `Cargo.toml` → `[workspace.package] version`
   - `web/package.json` (not shown in the UI; keep it aligned)
   - move the `Unreleased` notes in `CHANGELOG.md` under `## [x.y.z] - YYYY-MM-DD`
2. **Run everything locally**
   ```bash
   cargo fmt --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   cd web && npm ci && npm test && npm run build
   ```
3. **Tag and push**
   ```bash
   git tag v0.1.0
   git push origin main --tags
   ```
   The `Release` workflow builds macOS (arm64 + x86_64), Linux x86_64 and Windows x86_64 archives with checksums, then renders `skill-hub.rb` from those checksums and attaches it to the release.
4. **Verify the release** — download one archive, run `skillhub --version`, and smoke-test `install.sh` against the tag (`SKILLHUB_VERSION=v0.1.0`).
5. **Homebrew** — copy the attached `skill-hub.rb` into a tap repository at `Formula/skill-hub.rb`, then `brew install lexingsen/tap/skill-hub`.
6. **crates.io (optional)** — publish in dependency order; each later crate resolves the previous one from crates.io:
   ```bash
   cargo publish -p hub-core
   cargo publish -p skillhub-server
   cargo publish -p hub-cli
   ```
   The crates already carry `description`, `license`, `repository`, `readme` and versioned path dependencies.
