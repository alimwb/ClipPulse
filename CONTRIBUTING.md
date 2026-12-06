# Contributing to ClipPulse

Use a short branch name such as `feature/settings` or `fix/search-focus`. Describe the observable change in the commit message, for example `Improve history keyboard focus`.

```sh
git switch -c feature/settings
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
./scripts/package.sh
git diff --check
```

- Keep diagnostics, CLI behavior, and history logic in Rust. Put AppKit integration in `native/`.
- Check UI changes in both light and dark appearance. Try search, empty states, filters, arrow-key navigation, and closing with Esc.
- Use sample clipboard data when testing. For repair changes, inspect `fix --dry-run` before running a repair.
- When reporting a bug, include the macOS version, Mac architecture, expected behavior, and steps to reproduce it. Use sample data in screenshots, clipboard history, and logs.

Run `./scripts/package.sh universal` to build an app for Apple Silicon and Intel. The packaging workflow saves the DMG, ZIP, and checksums as GitHub Actions artifacts. Pushing a matching version tag or updating the versioned release notes on `main` attaches those files to a draft GitHub Release. Review the draft, signing status, and downloads before publishing. Local packages go in `dist/`, and Cargo build files go in `target/`.
