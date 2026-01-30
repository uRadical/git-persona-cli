# Releasing

This project uses [cargo-dist](https://opensource.axo.dev/cargo-dist/) for releases.

## First-time setup

```bash
# Install cargo-dist
cargo install cargo-dist

# Initialize (run once, creates release workflow)
cargo dist init
```

This will:
- Add `[workspace.metadata.dist]` to Cargo.toml
- Create `.github/workflows/release.yml`
- Configure build targets for Linux and macOS

## Creating a release

1. Update version in `Cargo.toml`
2. Commit the change
3. Tag and push:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The GitHub Action will:
- Build binaries for Linux (x86_64, aarch64) and macOS (x86_64, Apple Silicon)
- Create a GitHub release with downloadable archives
- Generate shell installer script

## Manual build

```bash
cargo build --release
```

Binary will be at `target/release/git-persona`.
