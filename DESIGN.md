# vino UI design guidelines

Layout, token, component, and copy rules for vinoPilot desktop windows. If this file conflicts with the code or tests, treat the tests as authoritative and update this file.

vino apps target laptop displays and are often snapped to half the screen width beside another window, with limited vertical height and optional desktop text scaling.

![Two vino windows snapped side by side](docs/images/side-by-side.png)

## Core principles

- Infer desktop theme, text scale, reduced motion, and hardware defaults (such as NPU) automatically.
- Skip welcome modals and feature tours. If first-run setup is needed, ask only for concrete choices the system cannot infer (such as folders to index or models to download).
- Show secondary details inline with `widgets::hover_card` or `widgets::hover_card_text` rather than forcing navigation to another page.
- Apply settings immediately on change, with inline confirmation for destructive actions.

## Window sizing and breakpoints

- Default window size: `960 x 680` or smaller (fits typical laptop displays with panel and title bar).
- Minimum window size: `340 x 320` (supports quarter-screen tiling).
- Persist window size across launches.

Windows switch layouts based on width using the crate's breakpoint constants:

| Threshold | Layout | Constants |
|---|---|---|
| Page width `TWO_COLUMNS_FROM` (`904`) and up | Sidebar with groups in two columns | `columns`, `WIDE_MAX` |
| Window width `SIDEBAR_FROM` (`702`) and up | Sidebar with single-column groups; control beside label | `sidebar_width`, `page_inset` |
| Under `SIDEBAR_FROM` | Underline tabs under header; control beside label down to `NARROW` | `widgets::tab` |
| Row width under `NARROW` (`440`) | Control stacked below label unless it leaves `LABEL_MIN` (`160`) for the label | `NARROW` |

`SIDEBAR_FROM` is the narrowest window where a sidebar still leaves rows `NARROW` wide, so half-tiled laptop displays use top tabs with horizontal rows instead of stacked rows. `TWO_COLUMNS_FROM` measures page width rather than window width, adapting automatically to sidebar width and text scaling.

### Fluid sizing and responsive primitives

Between `SIDEBAR_FROM` and `FLUID_TO` (`1600`), `sidebar_width` scales from `SIDEBAR_WIDTH` (`200`) to `SIDEBAR_MAX` (`240`) and `page_inset` scales from `PAGE_INSET` (`28`) to `PAGE_INSET_MAX` (`40`). Call them each frame with the current window width. For full-width pages without a sidebar, use `content_inset(window)` to scale from `PAGE_INSET_MIN` (`12`) through `PAGE_INSET` to `PAGE_INSET_MAX`.

- `SizeClass` (`Compact` < `560`, `Medium` `560..900`, `Expanded` >= `900`): query `SizeClass::for_ui(ui)` to tighten padding or hide optional chrome on small tiles.
- `responsive_grid` and `grid_columns`: adapt card or tile grids down to 1 column as space narrows or text scales up.
- `responsive_bar`: keeps leading content left and trailing actions right above `break_width`, stacking below it.
- `popup_width`: caps popovers and `hover_card` previews to the viewport width.
- `button_group`: tightens padding and wraps cleanly when narrower than `available_width`.

![Wide two-column layout](docs/images/wide.png)

![Narrow tabbed layout with stacked controls](docs/images/narrow.png)

### Text scaling and layout width

Desktop text scaling applies via egui's zoom factor, so higher text scale reduces effective logical width and triggers breakpoints automatically. Test windows both at narrow widths and with `set_zoom_factor(2.0)`.

## Layout rules

- Place the page title directly at the top without hero banners or illustrations. Use a single muted line (`empty_state`) for empty lists.
- Keep help text to one sentence; if a setting needs a paragraph, split it or move detail to docs.
- Keep controls beside labels wherever breakpoints allow; compact controls like switches stay inline on narrow rows.
- Do not pin footers taller than a single control row. Since settings apply immediately (see [Patterns](#patterns)), most pages need no footer.
- Wrap each page in one `page_scroll` and avoid nested scroll containers. Give an embedded list a fixed height only when the list is the primary view.
- Keep scroll bars visible (`fade_below` marks remaining content off-screen).
- Cap settings columns at `CONTENT_MAX` (`620`) and left-align next to the sidebar or header tabs. Use `columns` with `WIDE_MAX` for pages with multiple groups (most important group on the left), and allow primary content views (search results, transcripts, logs, previews) to span full width.
- Leave `SCROLL_GAP` (`24`) between content and the edge-aligned scroll bar; omit right margin on the central panel.
- Truncate single-line titles, file paths (`mono`), and combo box values with hover tooltips; wrap help text and banners.

## Tokens

### Colour

Retrieve the active theme palette with `theme::palette(ctx)`.

| Token | Role |
|---|---|
| `bg` | Page canvas |
| `surface` | Sidebar, header, and neutral strips |
| `field` | Text fields, combo boxes, secondary buttons, and menus |
| `pressed` | Pressed control fill and off-state switch track |
| `rule` | Hairline dividers between rows and bounding groups |
| `rule_strong` | Button and menu borders |
| `edge` | Field/checkbox borders, slider rails, and scroll handles |
| `text`, `muted` | Primary and secondary text |
| `accent` | Links, active navigation icon, and focus rings |
| `primary_fill`, `primary_text` | Primary button (dark ink on light, near-white on dark) |
| `tonal_fill` | Tonal button fill for contextual recommended actions |
| `on`, `switch_knob` | Active switch track and knob |
| `danger`, `danger_text` | Destructive action button |
| `tint` | Selected row, active navigation item, or active filter chip |
| `warn`, `warn_tint`, `warn_rule` | Actionable warnings |
| `error`, `error_tint`, `error_rule` | Errors and failures |
| `inverse_surface`, `inverse_text`, `inverse_accent`, `inverse_warn`, `inverse_error` | Floating snackbar/toast overlays |
| `kinds` | Data series for share bars |

- Keep defaults quiet (muted or neutral) so active, warning, and error states stand out.
- Reserve green for active, selected, or completed states, never for primary buttons or decoration.
- Use amber for actionable warnings and red for errors. Unactionable notes belong in muted text; informational labels like "Beta" use a neutral `tag`.
- Keep colour definitions in `Palette` with contrast tests rather than hardcoding colours in apps.
- App logos and `file_tile::file` render on ink tiles with a white mark and fixed format accent colour, paired with distinct shapes per format (`cargo test contrast`).
- Limit shadows to menus, popups, dialogs, and floating toasts; keep other surfaces flat with hairline dividers.

#### Theme mode and desktop colours

Apps offer a light/dark/system selector (`ThemeMode::System` by default) and the desktop's colours (off by default). On KDE that is the whole colour scheme; elsewhere it is the portal's accent over our neutrals.

- Save the values when `window::appearance_group` (or `window::theme_row` / `window::system_colours_row`) returns true. The system colours row draws nothing on a desktop that gives no colours, and the system title bar row draws nothing when the desktop fixes decorations.
- Call `theme::use_mode(ctx, mode)` and `theme::use_system_colours(ctx, on)` after `theme::install`. `theme::follow_desktop` then respects the mode and reads desktop colours again on focus.
- Read every colour from `theme::palette(ctx)`, never from `DARK` or `LIGHT`, and pick hardcoded pairs by `visuals().dark_mode`.
- `System colors` works independently of `Theme`: when the chosen mode matches the desktop scheme, the full scheme is used; when overridden to the opposite polarity, the desktop's accent is applied over our light or dark palette.
- The accent takes green's place. With a whole scheme it also fills the primary button, as KDE's own does. Warnings, errors, `kinds`, and logos keep our colours.
- Colours move toward black or white as far as contrast needs. A scheme that still can't be read gives only its accent.
- To test an app in other colours, call `theme::use_palette` with `Palette::from_scheme` or `Palette::with_accent`.

### Typography

Use Inter for UI copy and JetBrains Mono exclusively for file paths and commands. Use sentence case everywhere except tags (`widgets::tag` uppercases automatically).

| Element | Size | Weight | Widget |
|---|---|---|---|
| Page title | 24 | Bold | `title` |
| Metric figure | 24 | Bold | `stat` |
| Dialog title | 18 | Bold | `Dialog` |
| Header window title | 16 | Semibold | `window_title` |
| Row title | 14 | Medium | `Row` |
| Body text | 14 | Regular | `ui.label` |
| Button label | 13.5 (12.5 small) | Medium (Semibold for primary, tonal, destructive) | `Button` |
| Help text / captions | 12.5 | Regular, muted | `small`, `group_help` |
| Group label | 13, sentence case | Semibold, muted | `group_label` |
| Tag | 10.5, uppercase | Semibold | `tag` |
| Path or command | 12.5 | Monospace | `mono` |

### Sizing and spacing

Use spacing steps from `2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 28` (default `8`). Standard control height is `CONTROL_HEIGHT` (`30`), and `SMALL_HEIGHT` (`26`) for compact rows and banners. `Button::large` (`LARGE_HEIGHT`, `40`) is for the one action a view exists for, such as Play.

Interactive targets must be at least 24 x 24 px or adequately spaced per WCAG 2.5.8 (`tests/a11y.rs`).

### Shape

Corner radii come from `theme::shape`. Never write a radius by hand.

| Token | Radius | Used for |
|---|---|---|
| `EXTRA_SMALL` | 4 | Where two joined buttons meet |
| `SMALL` | 8 | A pressed button, focus rings |
| `MEDIUM` | 12 | Tiles, tinted rows |
| `LARGE` | 16 | Banners, toasts, menus |
| `LARGE_INCREASED` | 20 | Cards, a selected tile |
| `EXTRA_LARGE` | 28 | Dialogs |
| `full(height)` | Half the height | Buttons, chips, tags, navigation, sliders, search |

Shape shows state: a button is round at rest and squares up when pressed, and a picked chip, tile, or swatch has a different corner from the others. Use `shape::morph` with a spring for a custom control that does the same.

## Component selection

| Use case | Widget | Avoid |
|---|---|---|
| On/off setting | `switch` inside `Row` | Checkbox |
| Any of a list, or agreeing to something in a dialog | `checkbox` | `switch` |
| Few short mutually exclusive row options | `segmented` | Radio buttons or combo box |
| Mutually exclusive filters or view modes | `button_group` | Multiple `toggle_chip`s or combo box |
| Few long options worth reading side by side | `radio_group` | `segmented` with cut-off labels |
| Many or long options | `combo` (supports type-ahead search while open) | `segmented` |
| Picking an image, a style, or a color | `Tile`, `swatch` | Hand-painted buttons |
| Short text input | `field` | |
| Several lines, a password, or text that can be wrong | `TextField` | Raw `egui::TextEdit`, an error in a toast |
| Primary view action (at most one per view) | `Button::primary` | Multiple primary buttons |
| Contextual recommended action | `Button::tonal` | Extra `Button::primary` buttons |
| Action with alternate modes | `split_button` | Button beside separate `segmented` |
| Secondary / low-emphasis actions | `Button::secondary` / `Button::ghost` | |
| Destructive action | `Button::destructive` in inline confirmation | Exposed red button |
| Icon-only action | `icon_button` with accessible label | Bare clickable `icons::icon` |
| Icon-only on/off (mute, pin) | `toggle_button` | `icon_button` that swaps icons |
| Button whose work is running | `Button::busy(true)` | A disabled button beside a spinner |
| Item in a popup or context menu | `MenuItem`, `menu_rule` between groups | `ui.button` |
| Editing one thing without leaving the page | `Dialog` with `dialog_actions`, and `holds_work()` when a click outside would lose typing | A page for one field |
| Short status text | `chip` (muted default; amber/red for warn/error) | Status dots or green "OK" pills |
| Indeterminate wait | `spinner` paired with text | Standalone spinner or animated ellipsis |
| Empty view waiting for its first content | `loader` above text | A large `spinner` |
| Determinate progress | `progress` bar with numeric help text | Spinner |
| List filtering | `toggle_chip` | Switches |
| Static metadata label (Beta, PDF) | `tag` (neutral) | `chip` or amber tag |
| File entry in a list | `file_tile::file` (`logo::whisper` for sessions) | Generic document icon |
| Keyboard shortcut | `keys("Meta+Alt+D")` | Plain text |
| Persistent page condition / note | `banner` (`Tone::Warn`, `Error`, or `Info`) | Modal dialog or toast |
| Transient feedback (`"Saved."`, export result) | `toast` / `toast_action` | Layout-shifting inline banner |
| Secondary detail / preview | `hover_card` / `hover_card_text` | Navigating to another page or modal |
| Numeric range setting | `Slider` (or `slider`) inside `Row` (with `named`) | Raw `egui::Slider` |
| Seeking, volume | `Slider` with `number(false)` and a `key_step`, acting on `let_go` | A hand-painted track |
| Copy to clipboard | `copy_button` | Per-app clipboard state |
| Secondary / advanced options | `disclosure` | Extra page or modal |
| Options that belong to one row's switch | `expander` in the row, `expandable` under it | `disclosure` |
| A box in a grid of them, a preview | `card` | `card` around settings rows |
| Empty list with action | `empty_state` | Hero block |
| Hairline list selection | `paint_list_row` + `paint_list_end` | A card per row |
| Page navigation | `nav_item` (wide) / `tab` (narrow) | Showing both at once |

Reserve icons for icon-only buttons, sidebar navigation, standard UI actions, and file tiles; avoid decorative icons on headings or labels. Warning and error banners/toasts include icons so state is not colour-only; info banners/toasts omit icons. Only display counts where actionable (such as filter chips).

### Groups and rows

Place related settings in a borderless `group` of `Row` widgets under a `group_label`, splitting large sets into separate groups or pages.

- `group` draws top, bottom, and inter-row hairlines flush with the column edges instead of rounded cards. (`group_on` is kept for source compatibility.)
- Pass each row's control through the closure's `named` callback so screen readers announce it with the row's title (`switch` takes its name directly).
- Wrap non-row content inside a group (like stat strips) in `group_section`.
- Rows lay out controls right-to-left (first added is rightmost) and preserve that order when stacked vertically.
- Tinted rows (such as inline destructive confirmations) are rounded and inset, like `banner`.

### Sidebar and narrow header

`sidebar_frame` holds `sidebar_brand`, `nav_item` entries, and `sidebar_foot` (status `chip`), bordered by `panel_rule`. In narrow windows, `header_frame` aligns horizontally with page insets and draws a bottom hairline.

### Client-side title bar

Open viewports with `window::viewport(builder, window::app_title_bar())` so apps can draw window controls in their header. In wide windows, the page title moves into `window::bar` with `window::controls` on the right (`BAR_GAP` from the corner); in narrow windows, controls sit in the header's first row. Windows with a permanent top header and no sidebar can use `window::corner`.

Call `window::drag` on bars, headers, and sidebar brand areas before interactive children, and call `window::edges` last in the frame for resize grips and the window outline.

`app_title_bar` defaults to `false` on tiling compositors (`sway`, `i3`, `Hyprland`, `niri`, `river`, `qtile`). Override with `VINO_UI_TITLE_BAR=app` or `system`. Limitations compared to system title bars: no compositor window menu, no custom button ordering, and no server-side drop shadows.

Every app with a window offers the desktop's title bar as a setting, off by default. Put `window::title_bar_group` last on the settings page that holds appearance or desktop options, save the value when it returns true, and open every window with `window::app_title_bar_unless(system)`. A window that can stay open while the setting changes elsewhere calls `window::follow_title_bar` when it regains focus. The group draws nothing where the desktop or `VINO_UI_TITLE_BAR` already decides.

An app that also offers the desktop's colours uses `window::desktop_group`, which holds both switches (see [Desktop colours](#desktop-colours)).

## Patterns

- **Apply changes immediately:** Switches apply on toggle and text fields on focus loss; avoid Save buttons.
- **Confirm destructive actions inline:** Tint the row with `error_tint`, set `Tone::Error` help text explaining the consequence, and swap to `Button::destructive` plus `Button::ghost` Cancel. Use `confirm` only where there is no row to swap, such as a delete from a context menu.
- **Keep app status in one place:** Show overall state in one live `chip` at the bottom of the sidebar, and per-setting state in its row.
- **Use words before spinners:** Show a `spinner` only alongside text during genuine indeterminate waits, never alone. Use `progress` for measurable work.
- **Follow desktop preferences:** Call `theme::install` at startup and `theme::follow_desktop` on window focus gain. Do not add an in-app light or dark toggle.

## About page and app links

End window navigation with **About** (`about::TITLE`, `Icon::Info`), rendered via `about::page(ui, App::…, env!("CARGO_PKG_VERSION"))` or `about::page_with_updates(ui, &mut updater)`.

- `family::App` supplies app metadata and `vinopilot.ca` links so all apps stay consistent; list other vinoPilot apps only on the About page.
- `update::Updater::new(App::…, env!("CARGO_PKG_VERSION")).with_command([...])` runs the installer with `VINO_UPDATE_TAG` set to the release tag. Without `with_command`, the row links to the GitHub release page.
- Nothing checks for updates in the background unless the user turns on reminders. The **Check for updates** button becomes **Update to vN**, then a prompt to restart.
- Every app offers reminders and automatic updates on its settings page with `about::updates_group`, both off by default. Mark an updater whose command needs a password with `asking_for_password`; it then only reminds. Save the values when it returns true and call `about::remind` with them each frame.
- An update never changes how the app was installed. Pass `dev` as the version of any build from source, even one on a release tag, and give a Flatpak its own update command.
- Keep reminders quiet: one check a day, one notification per release (`update::Daily::first_notice`), a tag on the About nav item (`Updater::available`), and nothing at all when a background check fails. Never open a dialog or a banner for one.
- An automatic update must not interrupt what the app is doing. Install when idle. The update command runs with `VINO_UPDATE_UNATTENDED=1`, which tells an installer to leave a running service alone where restarting it would cut off a call.
- Non-page windows can use `family`, `update::fetch_latest`, and `update::is_newer` directly.

## Tray menus

Tray menus use desktop icon theme names from `tray::MenuIcon` (`-symbolic` names supported by both Breeze and Adwaita):

- Attach icons to top-level actions, submenus, and explicit status rows (`Ok`, `Info`, `Question`, `Warning`, `Error`) or custom meters.
- Omit icons on checkable, radio, and homogeneous list items.
- End every tray menu with `MenuIcon::Quit`. Keep links to other vinoPilot apps on the About page, not in tray menus.

## Overlays

An overlay sits over other apps' windows and lets clicks through: live captions (`overlay::CaptionCard`) and the dictation pill (`overlay::pill`). The app owns the layer-shell surface and `overlay::Surface` draws into its buffer, so a static binary can use it.

![Captions and the dictation pill in both themes, over a light and dark checkerboard](docs/images/overlay.png)

- Follow the desktop's light or dark, and change with it while the overlay is up.
- Keep the backdrop 90 % opaque. The text holds 4.5:1 over black and over white.
- Show words that may still change in muted text.
- Put nothing clickable in an overlay, and say state in words as well as colour.

## Motion

Motion runs on springs with Material 3 Expressive's stiffness and damping. A spring keeps its speed when its target changes, so a control that is clicked twice quickly doesn't jump.

- Use `theme::animate_effect` for colour and opacity. It never passes its target.
- Use `theme::animate_spatial` for position, size, and corners. It passes its target slightly and settles, so clamp it where going past the end would show.
- Use `theme::spring` to follow a value and `theme::spring_from` for something that enters, with `Spring::FAST_SPATIAL` for small controls and `Spring::SPATIAL` for the rest.
- Animate in response to input or a change of state. Avoid pulsing, glowing, blinking, animated dots, cycling ellipses, or shimmer placeholders. Only `spinner` and `loader` move on their own.
- Every spring lands at once under desktop reduced motion. Check `theme::still` in animations that don't use one.
- `progress` redraws only when its value changes, and `spinner` at 10 frames a second. Keep to that: these apps run on battery.

## Accessibility

- Text meets 4.5:1 contrast and control boundaries meet 3:1 against every background (`cargo test contrast`).
- Every interactive control needs an accessible role, label, and keyboard focus path (`tests/a11y.rs`).
- `Slider`, `segmented`, `radio_group`, and `button_group` move with the arrow keys; `MenuItem`s take Down as soon as the menu opens.
- Hide decorative visuals with `a11y::decorative` and disambiguate repeated action buttons with `a11y::for_what`.

## UI copy

- Use sentence case, plain English, and natural contractions; skip "Please", exclamation marks, and filler adverbs ("successfully").
- Omit help text when the row label and control are self-explanatory.
- Hide or disable inapplicable controls rather than explaining when they apply; format `0` as "Never" or "Off" instead of "Set to 0 to disable."
- Keep technical caveats, CLI commands, and privacy notes in docs rather than settings rows.
- Label buttons with specific verbs ("Delete", "Download") instead of "OK" or "Yes".
- Write help text and error messages in user terms, stating what failed and how to fix it.
- Avoid marketing filler and emoji; static ellipses in active statuses ("Checking…") are fine.

## Checklist

- Default size <= `960 x 680`, minimum >= `340 x 320`, window size persisted.
- Uses crate breakpoints (`SIDEBAR_FROM`, `sidebar_width`, `page_inset`) and tokens (`Palette`, `CONTROL_HEIGHT`, spacing scale).
- Tested at narrow widths, wide widths, and 2x text scale.
- Settings in `group`s of `Row`s inside `page_scroll` (`CONTENT_MAX` or `WIDE_MAX` with `columns`).
- At most one `Button::primary` per view; destructive actions confirm inline; every control passes `a11y` checks.
