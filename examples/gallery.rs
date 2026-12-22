//! Every widget in a settings window laid out the way the vino apps lay theirs
//! out: a sidebar when the window is wide, underline tabs when it isn't, and
//! groups of rows in a capped column. `cargo run --example gallery`, then
//! drag the window narrower. tests/screenshots.rs draws the README's
//! pictures from it.

use eframe::egui;
use vino_user_interface::egui::{RichText, Ui};
use vino_user_interface::widgets::{self, Edge};
use vino_user_interface::{
    Answer, Button, ButtonKind, ChipKind, Column, Dialog, Format, Icon, MenuItem, Row, Slider,
    TextField, Tile, Tone, a11y, file_tile, icons, logo, theme, window,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    General,
    Models,
    Shortcuts,
    Controls,
    Widgets,
}

impl Page {
    const ALL: [Page; 5] = [
        Page::General,
        Page::Models,
        Page::Shortcuts,
        Page::Controls,
        Page::Widgets,
    ];

    fn title(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Models => "Models",
            Page::Shortcuts => "Shortcuts",
            Page::Controls => "Controls",
            Page::Widgets => "Widgets",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::General => Icon::Settings,
            Page::Models => Icon::Model,
            Page::Shortcuts => Icon::Keyboard,
            Page::Controls => Icon::Sliders,
            Page::Widgets => Icon::Flask,
        }
    }

    /// Pages of two columns get the room for both; Shortcuts, one list, stops
    /// at one.
    fn max_width(self) -> f32 {
        match self {
            Page::Shortcuts => widgets::CONTENT_MAX,
            _ => widgets::WIDE_MAX,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Device {
    Npu,
    Gpu,
    Cpu,
}

pub struct Gallery {
    pub page: Page,
    images: bool,
    documents: bool,
    minutes: u32,
    folder: String,
    query: String,
    confirm_delete: bool,
    device: Device,
    model: &'static str,
    only_images: bool,
    only_documents: bool,
    threshold: f32,
    gain: f32,
    keep_original: bool,
    history: u32,
    server: String,
    notes: String,
    background: usize,
    colour: usize,
    muted: bool,
    effect_on: bool,
    effect_open: bool,
    renaming: bool,
    asking: bool,
    /// The window buttons are the app's, in its header, not the desktop's.
    pub app_title_bar: bool,
}

impl Default for Gallery {
    fn default() -> Self {
        Gallery {
            page: Page::General,
            images: true,
            documents: true,
            minutes: 15,
            folder: "~/Pictures".to_owned(),
            query: String::new(),
            confirm_delete: false,
            device: Device::Npu,
            model: "SigLIP 2, base",
            only_images: true,
            only_documents: false,
            threshold: 0.35,
            gain: 70.0,
            keep_original: true,
            history: 30,
            server: "http://nas.local".to_owned(),
            notes: "Names to spell right:\nOpenVINO, Plasma".to_owned(),
            background: 0,
            colour: 1,
            muted: false,
            effect_on: true,
            effect_open: true,
            renaming: false,
            asking: false,
            app_title_bar: false,
        }
    }
}

impl Gallery {
    pub fn on(page: Page) -> Self {
        Gallery {
            page,
            ..Default::default()
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let p = theme::palette(&ctx);
        let header = theme::header(&ctx, None, true);
        let window = ctx.content_rect().width();
        let wide = window >= widgets::SIDEBAR_FROM;

        if wide {
            egui::Panel::left("pages")
                .resizable(false)
                .show_separator_line(false)
                .exact_size(widgets::sidebar_width(window))
                .frame(widgets::sidebar_frame(p))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let brand = ui
                        .scope(|ui| {
                            widgets::sidebar_brand(
                                ui,
                                Some(logo::search),
                                "vino gallery",
                                "Settings",
                            );
                        })
                        .response
                        .rect;
                    if self.app_title_bar {
                        // After the brand, so its name drags the window rather than selecting.
                        let clip = ui.clip_rect();
                        window::drag(
                            ui,
                            egui::Rect::from_x_y_ranges(
                                clip.x_range(),
                                clip.top()..=brand.bottom(),
                            ),
                            "brand",
                        );
                    }
                    ui.add_space(14.0);
                    a11y::tab_list(ui, "Pages");
                    for page in Page::ALL {
                        let badge = (page == Page::Widgets).then_some("Beta");
                        if widgets::nav_item(
                            ui,
                            page.icon(),
                            page.title(),
                            page.title(),
                            self.page == page,
                            badge,
                        )
                        .clicked()
                        {
                            self.page = page;
                        }
                    }
                    widgets::sidebar_foot(ui, |ui| {
                        a11y::live(&widgets::chip(ui, ChipKind::Ok, "Index up to date"));
                    });
                    widgets::panel_rule(ui, Edge::Left);
                });
        } else {
            egui::Panel::top("header")
                .show_separator_line(false)
                .frame(widgets::header_frame(header, p).inner_margin(egui::Margin {
                    left: 16,
                    right: 16,
                    top: 8,
                    bottom: 0,
                }))
                .show(ui, |ui| {
                    if self.app_title_bar {
                        window::drag(ui, ui.clip_rect(), "header");
                    }
                    ui.horizontal(|ui| {
                        logo::search(ui, 22.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new("vino gallery")
                                    .size(15.0)
                                    .family(theme::bold())
                                    .color(header.text),
                            )
                            .selectable(false),
                        );
                        if self.app_title_bar {
                            window::controls(ui);
                        }
                    });
                    // Wrapped: at the desktop's largest text the tabs don't fit on one line.
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(18.0, 0.0);
                        a11y::tab_list(ui, "Pages");
                        for page in Page::ALL {
                            if widgets::tab(ui, page.title(), self.page == page, true, header)
                                .clicked()
                            {
                                self.page = page;
                            }
                        }
                    });
                });
        }

        // A wide window with the app's title bar moves the page title up into
        // `window::bar`, which the window is dragged by.
        let bar = wide && self.app_title_bar;
        if bar {
            window::bar(
                ui,
                widgets::page_inset(window),
                |ui| self.page_title(ui),
                |_| {},
            );
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.bg)
                    .inner_margin(page_margin(window, wide, bar)),
            )
            .show(ui, |ui| {
                let max = self.page.max_width();
                widgets::page_scroll(ui, self.page.title(), max, |ui| {
                    if !bar {
                        ui.horizontal(|ui| self.page_title(ui));
                    }
                    match self.page {
                        Page::General => self.general(ui),
                        Page::Models => self.models(ui),
                        Page::Shortcuts => shortcuts(ui),
                        Page::Controls => self.controls_page(ui),
                        Page::Widgets => self.widgets(ui),
                    }
                });
            });
    }

    fn page_title(&self, ui: &mut Ui) {
        widgets::title(ui, self.page.title());
        if self.page == Page::Widgets {
            let tag = widgets::tag(ui, Tone::Neutral, "Beta");
            a11y::decorative(ui, tag.id);
        }
    }

    fn general(&mut self, ui: &mut Ui) {
        widgets::search_field(
            ui,
            &mut self.query,
            "Search your files",
            "Search",
            ui.available_width(),
        );
        widgets::columns(ui, |ui, column| match column {
            Column::Left => self.what_to_index(ui),
            Column::Right => self.index(ui),
        });
    }

    fn what_to_index(&mut self, ui: &mut Ui) {
        widgets::group_label(ui, "What to index");
        widgets::group(ui, |ui| {
            Row::new("Images")
                .help("Index image contents as well as file names.")
                .show(ui, |ui, _| {
                    widgets::switch(ui, &mut self.images, "Images");
                });
            Row::new("Documents")
                .help("PDFs, Office files, and plain text.")
                .show(ui, |ui, _| {
                    widgets::switch(ui, &mut self.documents, "Documents");
                });
            Row::new("Folder").show(ui, |ui, named| {
                named(ui.add(widgets::field(&mut self.folder, "~/Pictures", 180.0)));
            });
            Row::new("Unload model after")
                .help("Idle minutes before unloading. Set to 0 to keep loaded.")
                .show(ui, |ui, named| {
                    named(ui.add(egui::DragValue::new(&mut self.minutes).suffix(" min")));
                });
        });
    }

    fn index(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        widgets::group_label(ui, "Index");
        widgets::group(ui, |ui| {
            widgets::group_section(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 32.0;
                    widgets::stat(ui, "48,213", "files");
                    widgets::stat(ui, "3.1 GB", "on disk");
                    widgets::stat(ui, "2 min", "since last change");
                });
                widgets::share_bar(
                    ui,
                    &[
                        (0.52, p.kinds[0]),
                        (0.27, p.kinds[1]),
                        (0.15, p.kinds[2]),
                        (0.06, p.kinds[3]),
                    ],
                    8.0,
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for (i, kind) in ["Text", "Documents", "Images", "Code"]
                        .into_iter()
                        .enumerate()
                    {
                        widgets::legend(ui, p.kinds[i], kind);
                    }
                });
            });
            let delete = Row::new("Delete index").help(if self.confirm_delete {
                "All files will be re-indexed from scratch. This may take up to an hour."
            } else {
                "Remove the index and rebuild it from scratch."
            });
            let delete = if self.confirm_delete {
                delete.tint(p.error_tint).tone(Tone::Error)
            } else {
                delete
            };
            delete.show(ui, |ui, _| {
                if self.confirm_delete {
                    if ui.add(Button::destructive("Delete")).clicked() {
                        self.confirm_delete = false;
                    }
                    if ui.add(Button::ghost("Cancel")).clicked() {
                        self.confirm_delete = false;
                    }
                } else if ui.add(Button::secondary("Delete…")).clicked() {
                    self.confirm_delete = true;
                }
            });
        });
    }

    fn models(&mut self, ui: &mut Ui) {
        widgets::banner(
            ui,
            Tone::Warn,
            "The vision model is not downloaded yet. Images will be matched by filename only.",
            |ui| {
                ui.add(Button::primary("Download").icon(Icon::Download).small());
            },
        );
        widgets::columns(ui, |ui, column| match column {
            Column::Left => self.vision_model(ui),
            Column::Right => text_model(ui),
        });
    }

    fn vision_model(&mut self, ui: &mut Ui) {
        widgets::group_label(ui, "Vision model");
        widgets::group(ui, |ui| {
            Row::new("Runs on")
                .help("Using the NPU reduces battery drain and fan noise.")
                .show(ui, |ui, _| {
                    widgets::segmented(
                        ui,
                        "Runs on",
                        &mut self.device,
                        &[
                            (Device::Npu, "NPU"),
                            (Device::Gpu, "GPU"),
                            (Device::Cpu, "CPU"),
                        ],
                    );
                });
            Row::new("Model").show(ui, |ui, named| {
                let picked =
                    widgets::combo(ui, "model", self.model.to_owned(), 180.0).show_ui(ui, |ui| {
                        for model in ["SigLIP 2, base", "SigLIP 2, large"] {
                            ui.selectable_value(&mut self.model, model, model);
                        }
                    });
                named(picked.response);
            });
            Row::new("Download")
                .help("Verified against pinned SHA-256 checksums.")
                .show(ui, |ui, _| {
                    ui.add(Button::secondary("Verify").small());
                    widgets::hover_card_text(
                        widgets::chip(ui, ChipKind::Warn, "Not downloaded"),
                        "SigLIP 2, base (370 MB)",
                        "Stored under ~/.local/share/vinosearch/models and verified against pinned SHA-256 checksums.",
                    );
                });
        });
    }

    fn widgets(&mut self, ui: &mut Ui) {
        widgets::columns(ui, |ui, column| match column {
            Column::Left => self.controls(ui),
            Column::Right => notices_and_art(ui),
        });
    }

    fn controls_page(&mut self, ui: &mut Ui) {
        widgets::columns(ui, |ui, column| match column {
            Column::Left => self.picks(ui),
            Column::Right => self.text_and_dialogs(ui),
        });
    }

    fn picks(&mut self, ui: &mut Ui) {
        widgets::group_label(ui, "Sliders");
        widgets::group(ui, |ui| {
            Row::new("Unload model after").show(ui, |ui, named| {
                Slider::new(&mut self.minutes, 0..=60)
                    .suffix(" min")
                    .zero("Never")
                    .show(ui, named);
            });
            Row::new("Matches").show(ui, |ui, named| {
                Slider::new(&mut self.threshold, 0.0..=1.0)
                    .step(0.01)
                    .ends("Strict", "Broad")
                    .number(false)
                    .show(ui, named);
            });
            Row::new("Volume").show(ui, |ui, named| {
                Slider::new(&mut self.gain, 0.0..=100.0)
                    .step(1.0)
                    .suffix(" %")
                    .number(false)
                    .dimmed(self.muted)
                    .show(ui, named);
                widgets::toggle_button(
                    ui,
                    &mut self.muted,
                    ButtonKind::Ghost,
                    Icon::VolumeOff,
                    "Mute",
                );
            });
        });
        widgets::group_label(ui, "Keep");
        widgets::group(ui, |ui| {
            widgets::group_section(ui, |ui| {
                let options = [(0, "Nothing"), (7, "The last week"), (30, "Everything")];
                widgets::radio_group(ui, "Keep", &mut self.history, &options);
                widgets::checkbox(ui, &mut self.keep_original, "Keep the original recording");
            });
        });
        widgets::group_label(ui, "Background");
        widgets::group(ui, |ui| {
            Row::new("Replace background").show(ui, |ui, _| {
                if widgets::expander(ui, self.effect_open, "background").clicked() {
                    self.effect_open = !self.effect_open;
                }
                widgets::switch(ui, &mut self.effect_on, "Replace background");
            });
            let id = ui.scope_id().with("background");
            widgets::expandable(ui, id, self.effect_open, |ui| {
                widgets::group_section(ui, |ui| self.backgrounds(ui));
            });
        });
    }

    fn backgrounds(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Dawn", "Forest", "Night"].into_iter().enumerate() {
                let tile = Tile::new(egui::vec2(84.0, 50.0), name).selected(self.background == i);
                let shown = tile.show(ui, |painter, rect, radius| {
                    painter.rect_filled(rect, radius, p.kinds[i].gamma_multiply(0.55));
                });
                if shown.clicked() {
                    self.background = i;
                }
            }
            Tile::new(egui::vec2(84.0, 50.0), "Choose image…").show(ui, |painter, rect, _| {
                let at = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(18.0));
                icons::paint(painter, at, Icon::Plus, p.text);
            });
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (i, name) in ["Green", "Blue", "Violet", "Grey"].into_iter().enumerate() {
                if widgets::swatch(ui, p.kinds[i], self.colour == i, name).clicked() {
                    self.colour = i;
                }
            }
        });
    }

    fn text_and_dialogs(&mut self, ui: &mut Ui) {
        widgets::group_label(ui, "Text");
        widgets::group(ui, |ui| {
            Row::new("Server").show(ui, |ui, named| {
                let problem =
                    (!self.server.starts_with("https://")).then_some("Start with https://");
                let server = TextField::new(&mut self.server).width(200.0);
                named(server.error(problem).show(ui));
            });
            widgets::group_section(ui, |ui| {
                TextField::new(&mut self.notes)
                    .name("Vocabulary")
                    .rows(3)
                    .show(ui);
            });
        });
        widgets::group_label(ui, "Menus and dialogs");
        widgets::group(ui, |ui| {
            widgets::group_section(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.add(Button::secondary("Rename…")).clicked() {
                        self.renaming = true;
                    }
                    if ui.add(Button::secondary("Delete…")).clicked() {
                        self.asking = true;
                    }
                    widgets::split_button(ui, Button::tonal("Export"), "Export options", |ui| {
                        ui.add(MenuItem::new("Copy").icon(Icon::Copy).shortcut("Ctrl+C"));
                        ui.add(MenuItem::new("Open folder").icon(Icon::Folder));
                        widgets::menu_rule(ui);
                        ui.add(MenuItem::new("Delete").icon(Icon::Trash).danger());
                    });
                    ui.add(Button::primary("Saving…").busy(true));
                });
            });
        });
        widgets::group_label(ui, "Waiting");
        widgets::card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                widgets::loader(ui, 44.0);
                widgets::muted(ui, "Starting the camera…");
                widgets::progress(ui, 0.64, 180.0);
                ui.add_space(12.0);
            });
        });
        self.dialogs(ui.ctx());
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.renaming {
            let shown = Dialog::new("Rename folder").show(ctx, |ui| {
                TextField::new(&mut self.folder).name("Name").show(ui);
                widgets::dialog_actions(ui, |ui| {
                    let save = ui.add(Button::primary("Rename")).clicked();
                    save || ui.add(Button::ghost("Cancel")).clicked()
                })
            });
            self.renaming = !(shown.closed || shown.inner);
        }
        if self.asking {
            let text = "The transcript and its summary go too.";
            let answer = widgets::confirm(ctx, "Delete this session?", text, "Delete");
            self.asking = !matches!(answer, Some(Answer::Yes | Answer::No));
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        widgets::group_label(ui, "Buttons");
        widgets::group(ui, |ui| {
            widgets::group_section(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(Button::primary("Save"));
                    ui.add(Button::tonal("Update"));
                    widgets::split_button(ui, Button::tonal("Install"), "Install options", |ui| {
                        let _ = ui.button("Install from release");
                        let _ = ui.button("Install from source");
                    });
                    ui.add(Button::secondary("Open folder").icon(Icon::Folder));
                    ui.add(Button::ghost("Cancel"));
                    ui.add(Button::destructive("Delete"));
                    widgets::icon_button(ui, ButtonKind::Secondary, Icon::Refresh, "Refresh");
                    widgets::icon_button(ui, ButtonKind::Ghost, Icon::More, "More");
                });
                widgets::button_group(
                    ui,
                    "Runs on",
                    &mut self.device,
                    &[
                        (Device::Npu, "NPU"),
                        (Device::Gpu, "GPU"),
                        (Device::Cpu, "CPU"),
                    ],
                );
            });
        });
        widgets::group_label(ui, "Status");
        widgets::group(ui, |ui| {
            widgets::group_section(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    widgets::chip(ui, ChipKind::Ok, "Running");
                    widgets::chip(ui, ChipKind::Warn, "Needs a restart");
                    widgets::chip(ui, ChipKind::Err, "Failed");
                    widgets::chip(ui, ChipKind::Neutral, "Paused");
                });
                ui.horizontal(|ui| {
                    widgets::spinner(ui);
                    widgets::small(ui, "Connecting to service…");
                });
                ui.horizontal_wrapped(|ui| {
                    widgets::toggle_chip(ui, &mut self.only_images, "Images", Some(128));
                    widgets::toggle_chip(ui, &mut self.only_documents, "Documents", Some(42));
                    widgets::tag(ui, Tone::Neutral, "Beta");
                    widgets::tag(ui, Tone::Neutral, "PDF");
                    widgets::keys(ui, "Ctrl+Shift+F");
                });
            });
        });
    }
}

fn text_model(ui: &mut Ui) {
    widgets::group_label(ui, "Text model");
    widgets::group(ui, |ui| {
        Row::new("Text model")
            .help("Downloading, 62 of 140 MB.")
            .show(ui, |ui, _| {
                widgets::progress(ui, 62.0 / 140.0, 120.0);
            });
    });
}

fn notices_and_art(ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    widgets::group_label(ui, "Notices");
    widgets::banner(
        ui,
        Tone::Info,
        "Indexing pauses on battery below 20 %.",
        |_| {},
    );
    widgets::toast(
        ui.ctx(),
        Tone::Error,
        "Could not open the index because the disk is full.",
    );
    widgets::group_label(ui, "Icons and logos");
    widgets::group(ui, |ui| {
        widgets::group_section(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(14.0, 12.0);
                for icon in Icon::ALL {
                    icons::icon(ui, icon, 18.0, p.text).on_hover_text(format!("{icon:?}"));
                }
            });
        });
        widgets::group_section(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(14.0, 12.0);
                for app in vino_user_interface::App::ALL {
                    logo::app(ui, app, 40.0).on_hover_text(app.name());
                }
            });
        });
        widgets::group_section(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                for format in Format::ALL {
                    file_tile::file(ui, format, 30.0).on_hover_text(format.name());
                }
                logo::whisper(ui, 30.0).on_hover_text("Session");
            });
        });
    });
}

fn shortcuts(ui: &mut Ui) {
    widgets::group_help(ui, "Configured in your desktop keyboard settings.");
    widgets::group(ui, |ui| {
        for (what, help, keys) in [
            ("Search", "Open search from any window.", "Meta+Space"),
            (
                "Dictate",
                "Hold to speak, release to insert text.",
                "Meta+Alt+D",
            ),
            ("Read selection aloud", "", "Meta+Alt+R"),
            (
                "Captions",
                "Show live captions for active audio.",
                "Meta+Alt+C",
            ),
        ] {
            Row::new(what).help(help).show(ui, |ui, _| {
                widgets::keys(ui, keys);
            });
        }
    });
}

#[allow(dead_code)]
fn main() -> eframe::Result {
    let app_title_bar = window::app_title_bar();
    let options = eframe::NativeOptions {
        viewport: window::viewport(
            egui::ViewportBuilder::default()
                .with_title("vino gallery")
                .with_inner_size([960.0, 680.0])
                .with_min_inner_size([340.0, 320.0]),
            app_title_bar,
        ),
        ..Default::default()
    };
    eframe::run_native(
        "vino gallery",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            let mut app = App::default();
            app.gallery.app_title_bar = app_title_bar;
            Ok(Box::new(app))
        }),
    )
}

/// No right margin: the scroll bar belongs on the window's edge. The top
/// keeps the same 15 from title to content as in the scroll area.
fn page_margin(window: f32, wide: bool, bar: bool) -> egui::Margin {
    egui::Margin {
        left: if wide {
            widgets::page_inset(window) as i8
        } else {
            16
        },
        right: 0,
        top: if bar {
            2
        } else if wide {
            20
        } else {
            12
        },
        bottom: 0,
    }
}

#[derive(Default)]
struct App {
    gallery: Gallery,
    focused: bool,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The desktop's theme may have changed while the window was in the background.
        let focused = ui.input(|input| input.focused);
        if focused && !self.focused {
            theme::follow_desktop(ui.ctx());
        }
        self.focused = focused;
        self.gallery.ui(ui);
        if self.gallery.app_title_bar {
            window::edges(ui);
        }
    }
}
