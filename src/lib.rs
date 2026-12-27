//! vino UI: the one look of the vinoPilot egui apps (vinoSearch, vinoWhisper,
//! vinoSpeak, vinoAuthFace), built on vinopilot.ca's site.css: Inter, flat surfaces
//! separated by hairlines, ink and green. One copy here replaces the
//! `theme.rs` each app carried (vinoSearch#148).
//!
//! - [`theme`]: the colour tokens for dark and light, fonts, egui's visuals
//!   and spacing, and what the desktop asks for (light or dark, text size,
//!   reduced motion, KDE's header colours).
//! - [`widgets`]: the parts every window is made of: groups of rows, switches,
//!   segmented controls, buttons, status text, filter chips, tags, key caps,
//!   banners, nav items and tabs, and a spinner for real waits that stands
//!   still when motion is reduced.
//! - [`icons`]: a 16 px stroke icon set painted from SVG paths.
//! - [`logo`]: the vinoPilot app logos, painted so they stay sharp at any
//!   scale.
//! - [`file_tile`]: a file's tile for a list, drawn like the logos, with an
//!   accent that says which format it is.
//! - [`a11y`]: names, roles and headings for screen readers, which egui's
//!   painted widgets don't give by themselves.
//! - [`input`]: touchpad scrolling at the pace of the desktop's own apps.
//! - [`about`]: the About page each window ends with, linking to
//!   vinopilot.ca and the other apps, and with an [`update::Updater`], a row
//!   that checks for a newer release and installs it.
//!
//! - [`window`]: the app's own title bar, for a window opened without the
//!   desktop's: minimise, maximise and close, a header to drag the window by,
//!   and edges to resize it from.
//! - `overlay` (the `overlay` feature): captions and a dictation pill for a
//!   surface over other windows, drawn without a window or a GPU.
//!
//! Four modules need no egui, for the tray processes, which build with
//! `default-features = false`:
//!
//! - [`family`]: the vinoPilot apps, their one-line blurbs and their pages
//!   on vinopilot.ca.
//! - [`tray`]: the icon theme name for each kind of tray menu item, so every
//!   tray uses the same ones.
//! - [`notes`]: a release's notes as plain lines, for the changelog on the
//!   About page.
//! - [`update`]: whether a newer release is out, and running the app's own
//!   command to install it; the About page's update row draws it.

#![forbid(unsafe_code)]

#[cfg(feature = "eframe")]
pub use eframe;
#[cfg(feature = "egui")]
pub use egui;
#[cfg(feature = "kittest")]
pub use egui_kittest;

pub mod family;
pub mod notes;
pub mod tray;
pub mod update;

#[cfg(feature = "egui")]
pub mod a11y;
#[cfg(feature = "egui")]
pub mod about;
#[cfg(feature = "egui")]
pub mod file_tile;
#[cfg(feature = "egui")]
pub mod icons;
#[cfg(feature = "egui")]
pub mod input;
#[cfg(feature = "egui")]
pub mod logo;
#[cfg(feature = "overlay")]
pub mod overlay;
#[cfg(feature = "egui")]
pub mod theme;
#[cfg(feature = "egui")]
pub mod widgets;
#[cfg(feature = "egui")]
pub mod window;

pub use family::App;
#[cfg(feature = "egui")]
pub use file_tile::Format;
#[cfg(feature = "egui")]
pub use icons::Icon;
#[cfg(feature = "egui")]
pub use theme::{Palette, palette};
pub use tray::MenuIcon;
#[cfg(feature = "egui")]
pub use widgets::{
    Answer, Button, ButtonKind, ButtonSize, ChipKind, Column, ComboBox, ComboUi, Dialog, MenuItem,
    Row, SizeClass, Slider, SplitResponse, TextField, Tile, ToastOutcome, Tone,
};
