## Summary

What user-visible problem does this change solve?

## Scope

- [ ] Audio engine (Rust/CPAL)
- [ ] Desktop app (GPUI)
- [ ] Interface only
- [ ] Documentation, packaging or CI only

If an engine is not covered, say so here.

## Verification

- [ ] `cargo fmt --all --check`
- [ ] `cargo test -p openbeats-app --no-default-features`
- [ ] `cargo test -p openbeats-audio --lib`
- [ ] `cargo xtask docs-check`
- [ ] Manual smoke test (describe what you played, opened and exported)

## Screenshots

For interface changes, include light/dark and Classic/Modern where relevant.

## Notes

List anything you could not test, such as macOS signing, a physical microphone
or a platform-specific installer.
