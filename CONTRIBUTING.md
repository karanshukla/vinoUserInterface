# Contributing

vinoUserInterface draws the windows of every vinoPilot app, so a small visual change here shows up in all of them. Read [DESIGN.md](DESIGN.md) before changing how anything looks.

## Useful reports

For a visual bug, attach a screenshot and include your desktop, theme (light or dark), display scale and window size. If you can reproduce it in the widget gallery, say which page. Reports from screen reader and keyboard-only users are especially helpful.

## Development setup

This is a standard Cargo project on Rust 1.95 or newer.

```bash
cargo test
cargo run --example gallery
```

The gallery shows every widget. Resize it to check the narrow layouts, and set `VINO_UI_THEME=light` or `dark` to check both themes.

## Before pushing

```bash
cargo fmt --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked
cargo test --locked --features overlay --lib overlay
cargo test --locked --no-default-features --lib
cargo deny check
```

## Guidelines

- **Scope:** Keep each PR to one concern.
- **Public API:** Every `pub` item is used by other apps. Deprecate an item before removing or renaming it. See [Public API](docs/development.md#public-api).
- **Accessibility:** Every control needs a role, an accessible name, a large enough hit target and Tab navigation. `tests/a11y.rs` and the contrast tests check this. See [Test invariants](docs/development.md#test-invariants).
- **Screenshots:** After a visual change, regenerate them with `cargo test --test screenshots -- --ignored` (requires a GPU or `lavapipe`) and commit `docs/images`.
- **Comments:** Prefer extracting, naming, or pinning a rule with a test pair before adding a comment, and cite the governing test. See [docs/comment-style.md](docs/comment-style.md), checked by `tests/doc_links.rs`.
- **Commits:** Use Conventional Commits (`feat:`, `fix:`, `docs:`, etc.).
- **CI actions:** Pin every GitHub Actions `uses:` reference to a full commit SHA with a version comment.
- **Dependency advisories:** Include a written reason beside any advisory ignore in `deny.toml`.

## LLM contributions

LLM contributions are welcome. Please follow these practices:

- **Keep changes small and specific.** One tightly scoped change per PR. Don't lump in multiple fixes unless they depend on each other.
- **Own all your code.** Be ready to explain it, take feedback and make changes.
- **Write simply.** PR descriptions and commit messages should be short and easy to understand. Technical details belong in self-documenting code.
- **Say when you're unsure.** Open a draft PR, and an issue that references it if you want to discuss the approach. Proofs of concept are welcome, but don't expect a quick merge.
- **Ask before introducing anything new.** New standards, architectures, languages and libraries need the maintainer's approval first. Open an issue to discuss them.
- **Refactor safely.** Smaller refactors are welcome if they make the code cleaner and better structured (SOLID principles). Add tests that cover the current behaviour first.
- **Always state your testing hardware and setup:** GPU or software renderer, distro, desktop, theme, display scale, and any app you tried the change in. If you couldn't test something, say so.

See [docs/development.md](docs/development.md) for the source layout, CI checks, and releases.
