# Security

vinoUserInterface is a theme and widget library. It makes network requests only when the user clicks **Check for updates**, or once a day if they turn on update reminders (off by default): `curl` sends an anonymous GET request to `api.github.com/repos/<owner>/<repo>/releases/latest`. The only file it writes is `$XDG_STATE_HOME/vinopilot/<app>-update.json`: the time of the last check, the release it found with its notes, and the releases last announced and tried. If the user installs an update, or has turned on automatic updates, the library runs the host application's update command with `VINO_UPDATE_TAG` set; it does not download or install binaries itself.

To follow desktop light/dark, reduced-motion, and text-scale preferences, the library reads:

- The XDG Desktop Portal `Settings` interface over D-Bus via `busctl --user --timeout=1`, falling back to `gsettings` (both resolved from `PATH`).
- `kdeglobals` and `kcmfontsrc` in `$XDG_CONFIG_HOME` (or `~/.config`) on KDE Plasma.
- Environment variables: `VINO_UI_THEME`, `XDG_CURRENT_DESKTOP`, `XDG_CONFIG_HOME`, and `HOME`.

Because multiple vinoPilot apps compile this crate in, a compromised release affects all of them.

## Reporting

Use [private vulnerability reporting](https://github.com/karanshukla/vinoUserInterface/security/advisories/new) rather than opening a public issue. Mention any affected downstream apps if known.

## Security controls

| Threat | Mitigation |
|---|---|
| Memory-safety bugs | `#![forbid(unsafe_code)]` disallows `unsafe` at compile time. |
| Malformed desktop config | `busctl`, `gsettings`, and KDE config outputs are parsed as data and never executed; unparseable values are ignored and text scaling is clamped. |
| Compromised or yanked dependencies | Runtime dependencies are limited to `egui`, `svgtypes`, and `serde_json`. `cargo-deny` checks advisories, licenses, and crates.io-only sources (`deny.toml`), and CI enforces `Cargo.lock` with `--locked`. |
| New supply-chain releases | Dependabot enforces a cooldown before proposing non-security updates, and PRs never auto-merge. |
| Compromised CI actions | Actions are pinned to commit SHAs; workflows use read-only tokens and do not persist checkout credentials. |
| Release mismatch | Releases publish only from `v*` tags via crates.io trusted publishing with per-run tokens after rerunning checks and verifying tag/version match. |
| Unreviewed changes on `main` | `main` requires pull requests with passing checks and blocks force-pushes. |

## Out of scope

- A compromised maintainer account with push/tag access.
- Upstream bugs in `egui` itself (reported upstream).
