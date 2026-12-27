# vinoUserInterface

Shared egui theme and widget library for [vinoPilot](https://vinopilot.ca/) desktop apps, using Inter, flat hairline-separated surfaces, the ink-and-green palette from vinopilot.ca, and the shapes and spring motion of [Material 3 Expressive](https://m3.material.io/).

<p align="center">
  <img src="docs/images/settings-dark.png" width="49%" alt="Settings page in the dark theme showing a sidebar, a group of rows with switches and a text field, and an index statistics strip">
  <img src="docs/images/settings-light.png" width="49%" alt="Models page in the light theme showing a warning banner with a Download button, a segmented control, a combo box, and a progress bar">
</p>

Layouts target laptop displays and half-screen tiled windows. When a window narrows, the sidebar switches to top tabs so rows keep their horizontal layout:

![Two windows side by side](docs/images/side-by-side.png)

## Requirements

- Rust 1.95+ and egui 0.38 (the `eframe` feature re-exports a matching `eframe`).
- `busctl` or `gdbus` on `PATH` for desktop light/dark, text-scale, and reduced-motion detection (falls back to egui defaults at 1x scale).
- `curl`, used for **Check for updates** on the About page and, if the user turns on update reminders, once a day.

## Quick start

```toml
[dependencies]
vino-user-interface = { version = "0.8", features = ["eframe"] }

[dev-dependencies]
vino-user-interface = { version = "0.8", features = ["kittest"] }
```

Use the re-exported `vino_user_interface::eframe` and `vino_user_interface::egui_kittest` so your app stays on one matching egui stack. Optional features `eframe-clipboard`, `eframe-persistence`, `eframe-x11`, `kittest-snapshot`, and `kittest-wgpu` enable the corresponding upstream features.

Tray processes without an egui dependency can set `default-features = false` to keep only `family`, `tray`, and `update`.

```rust
use vino_user_interface::eframe::{self, egui};
use vino_user_interface::{Button, ChipKind, Row, Tone, a11y, theme, widgets};

#[derive(Default)]
struct Settings {
    images: bool,
    folder: String,
}

impl eframe::App for Settings {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let p = theme::palette(ui.ctx());
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(p.bg).inner_margin(egui::Margin {
                left: 28,
                top: 20,
                ..Default::default()
            }))
            .show(ui, |ui| {
                widgets::page_scroll(ui, "Settings", widgets::CONTENT_MAX, |ui| {
                    widgets::title(ui, "Settings");
                    widgets::group_label(ui, "What to index");
                    widgets::group(ui, |ui| {
                        Row::new("Images")
                            .help("Index image contents as well as file names.")
                            .show(ui, |ui, _| {
                                widgets::switch(ui, &mut self.images, "Images");
                            });
                        // `named` sets the row's title as the field's accessible name.
                        Row::new("Folder").show(ui, |ui, named| {
                            named(ui.add(widgets::field(&mut self.folder, "~/Pictures", 180.0)));
                        });
                    });
                    widgets::banner(ui, Tone::Warn, "The vision model is not downloaded yet.", |ui| {
                        ui.add(Button::primary("Download").small());
                    });
                    a11y::live(&widgets::chip(ui, ChipKind::Ok, "Index up to date"));
                });
            });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "Settings",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([960.0, 680.0])
                .with_min_inner_size([340.0, 320.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(Settings::default()))
        }),
    )
}
```

Run the widget gallery and resize the window to preview the breakpoints:

```sh
cargo run --example gallery
```

## Modules

| Module | Contents |
|---|---|
| `theme` | Dark/light colour tokens, corner shapes, spring motion, bundled fonts, egui visuals, and desktop preference detection |
| `widgets` | Row groups, buttons, switches, checkboxes, radio buttons, sliders, text fields, combo boxes, menus, dialogs, tiles, cards, status text, progress, banners, toasts, navigation, and layout helpers |
| `icons` | Stroke icon set painted from SVG paths |
| `logo` | Vector app logos |
| `file_tile` | Format-specific file list tiles |
| `a11y` | Accessibility helpers for headings, tabs, list boxes, live regions, and labels |
| `window` | Client-side title bar and resize handles |
| `about`, `update` | Shared About page, update checker/installer row, and opt-in update reminders |
| `overlay` (feature `overlay`) | Live captions and a dictation pill for a layer-shell surface, drawn on the CPU with no window or GPU |
| `family`, `tray` | App catalog, website links, and symbolic tray icon names (no egui dependency) |

<p align="center">
  <img src="docs/images/controls-dark.png" width="49%" alt="Controls page in the dark theme: sliders, radio buttons, a checkbox, background tiles, and color swatches">
  <img src="docs/images/controls-light.png" width="49%" alt="Controls page in the light theme">
</p>

<p align="center">
  <img src="docs/images/widgets-dark.png" width="49%" alt="All widgets in the dark theme: buttons, status text, filter chips, tags, key caps, banners, icons, logos, and file tiles">
  <img src="docs/images/widgets-light.png" width="49%" alt="All widgets in the light theme">
</p>

## Documentation

- [DESIGN.md](DESIGN.md): Layout rules, breakpoints, tokens, component selection, and copy conventions.
- [docs/development.md](docs/development.md): Test invariants, source layout, screenshots, and releases.
- [CONTRIBUTING.md](CONTRIBUTING.md): Setup, checks to run, and guidelines for pull requests.
- [SECURITY.md](SECURITY.md): System access, security controls, and vulnerability reporting.
