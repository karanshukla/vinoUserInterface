# Development

Test invariants, source layout, visual verification, and releasing. For UI layout and component guidelines, see [DESIGN.md](../DESIGN.md).

## Public API

Every `pub` item reachable from the crate root is used by downstream vinoPilot apps and tray processes (`default-features = false`). Renaming or removing public items, or changing visual tokens and spacing, affects every downstream window. Deprecate items first before removing them.

## Test invariants

| Invariant | Verified by |
|---|---|
| Text contrast >= 4.5:1 and control edges >= 3:1 in both themes | `cargo test --lib contrast` |
| Controls have roles, names, WCAG hit targets, and Tab navigation | `tests/a11y.rs` |
| Rows stack below `NARROW` unless `LABEL_MIN` remains for the label | `widgets::rows::tests` |
| `SIDEBAR_FROM` and `TWO_COLUMNS_FROM` leave rows at least `NARROW` wide | `widgets::tests` |
| Stacked rows preserve horizontal control order | `a_stacked_row_keeps_the_order_it_has_beside_the_label` |
| Plasma config keys read only from their expected group, skipping malformed lines | `theme::desktop::tests` |
| Update tags contain only `v`, ASCII alphanumerics, dots, and dashes | `update::tests::only_a_plausible_tag_is_taken` |
| Springs settle at any frame rate, and only spatial ones overshoot | `theme::motion::tests` |
| A stacked slider keeps its width while its number is edited | `a_stacked_slider_keeps_its_width_as_its_number_is_edited` |
| Client-side title bar controls, drag area, and resize edges | `tests/window.rs` |

Review conventions:
- Rows lay out controls right-to-left; composite controls (`segmented`, `keys`) compute width up front and lay out internals left-to-right.
- `widgets::switch` and `Button` are custom widgets so they expose accurate screen-reader roles and names.
- Bundled fonts are Latin subsets ([assets/fonts/README.md](../assets/fonts/README.md)). Verify any non-Latin glyph before using it in UI text so tests do not panic on missing glyphs.

## Source layout

```
src/
  lib.rs          module list and root re-exports
  theme/
    mod.rs        dark/light tokens, bundled fonts, egui visuals and spacing
    motion.rs     springs, and how a press moves a control
    shape.rs      corner radii, and morphing between them
    desktop.rs    desktop preference detection (Settings portal, Plasma config files)
  widgets/
    mod.rs        layout constants and shared widget helpers
    text.rs       titles, labels, and body text
    rows.rs       group, Row, and responsive row layout
    choices.rs    switch, checkbox, radio, segmented control, button group, filter chip
    combo.rs      combo box and its type-ahead
    slider.rs     slider, its scale, and its number box
    fields.rs     text fields and search
    menus.rs      menu items and the rule between them
    dialogs.rs    dialog, confirmation, card
    buttons.rs    buttons, split and icon buttons, toggle buttons
    status.rs     status text, tags, key caps, progress/share bars, spinner, loader
    banners.rs    banner and notice widgets
    navigation.rs sidebar entries, tabs, header and sidebar frames
    lists.rs      selected row and tile styling, tiles and swatches to pick
    page.rs       page scroll area, multi-column layout, fluid sidebar and inset
    tests.rs      widget unit tests over the AccessKit tree
  icons.rs        stroke icons and SVG path painter
  logo.rs         vector app logos
  file_tile.rs    format-specific file tiles
  a11y.rs         accessibility roles, names, headings, and live regions
  input.rs        touchpad scrolling helpers
  window.rs       client-side title bar and resize handles
  about.rs        shared About page
  family.rs       vinoPilot app catalog and links    (no egui)
  tray.rs         tray menu symbolic icon names      (no egui)
  update.rs       update check and install runner    (no egui)
```

Files under `widgets/` and `theme/` are private and re-exported through their `mod.rs` files. Runtime dependencies are minimal ([SECURITY.md](../SECURITY.md)): `egui` and `svgtypes` behind the `egui` feature, plus `serde_json` for GitHub release JSON; version comparison and INI parsing (`ini_entries`) are implemented directly.

## Comments

Prefer extracting a function, naming a constant, or writing a test before adding a comment. Cite invariant tests as ``(pinned by `tests::name`)``; `tests/doc_links.rs` fails if a cited `#[test]` does not exist. See [comment-style.md](comment-style.md).

## CI checks

Commands run by `.github/workflows/ci.yml`:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked                                                        # includes --test doc_links
cargo clippy --locked --no-default-features --all-targets -- -D warnings   # tray builds
cargo test --locked --no-default-features --lib
cargo publish --dry-run --locked
cargo +1.95 check --locked --all-targets                                   # rust-version
cargo deny check                                                           # non-blocking check
```

## Visual verification

Screenshots in `docs/images` are rendered offscreen from `examples/gallery.rs` via wgpu:

```sh
cargo test --test screenshots -- --ignored
```

After visual changes, regenerate and commit `docs/images`. Software renderers (such as Mesa llvmpipe) do not match GPU-rendered PNGs byte for byte; compare against a baseline rendered in the same environment when verifying locally.

Set `VINO_UI_THEME=light` or `dark` to override the theme without a Settings portal, or use `scripts/shot.sh OUT THEME W H CMD...` under headless sway to capture with `grim`.

## Releasing

Update `version` in `Cargo.toml`, merge to `main`, and push a matching tag:

```sh
git tag -a v0.2.2 -m "vino-user-interface 0.2.2" && git push origin v0.2.2
```

The release workflow reruns CI checks, publishes to crates.io, and creates a GitHub Release.
