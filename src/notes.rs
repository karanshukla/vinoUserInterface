//! A GitHub release's notes as plain lines for the About page. They arrive as
//! Markdown written for a web page; what changed is kept, and the parts that
//! are no use in the app are not: how to install, folded sections, commands,
//! and each entry's author and link. No egui here.

/// One line of [`changes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// "Added", "Bug Fixes".
    Heading(String),
    /// One change, or a paragraph between lists.
    Text(String),
}

/// The most lines shown; the release page has the rest.
const MAX_LINES: usize = 60;

/// What changed, from a release's `body`. Empty when it has no such part.
pub fn changes(body: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let (mut fenced, mut folded, mut installing) = (false, false, false);
    // A line that carries on the one before it, which wrapped.
    let mut open = false;
    for raw in body.lines() {
        let line = raw.trim();
        if line.starts_with("```") {
            fenced = !fenced;
            open = false;
            continue;
        }
        if line.starts_with("<details") {
            folded = true;
        }
        if fenced || folded {
            folded = folded && !line.contains("</details>");
            open = false;
            continue;
        }
        if line.starts_with('#') {
            let heading = heading(line);
            installing = heading.to_lowercase().starts_with("install");
            open = false;
            if !installing && !heading.is_empty() {
                // A heading with nothing under it goes.
                if let Some(Line::Heading(_)) = lines.last() {
                    lines.pop();
                }
                lines.push(Line::Heading(heading));
            }
            continue;
        }
        if installing || line.is_empty() || line.starts_with("**Full Changelog**") {
            open = false;
            continue;
        }
        let item = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m));
        let text = plain(without_credit(item.unwrap_or(line)));
        if text.is_empty() {
            continue;
        }
        match lines.last_mut() {
            Some(Line::Text(last)) if open && item.is_none() => {
                last.push(' ');
                last.push_str(&text);
            }
            _ => lines.push(Line::Text(text)),
        }
        open = true;
    }
    if let Some(Line::Heading(_)) = lines.last() {
        lines.pop();
    }
    lines.truncate(MAX_LINES);
    lines
}

/// `### 🚀 Features` is "Features": the bundled fonts have no emoji.
fn heading(line: &str) -> String {
    let text = plain(line.trim_start_matches('#'));
    text.trim_start_matches(|c: char| !c.is_alphanumeric())
        .to_owned()
}

/// GitHub ends a generated entry with `by @someone in https://…/pull/1`.
fn without_credit(text: &str) -> &str {
    match text.rfind(" by @") {
        Some(at) if text[at..].contains(" in https://") => &text[..at],
        _ => text,
    }
}

/// Without Markdown's emphasis and code marks, and with a link's words in
/// place of the link. An underscore stays: here it is part of a name.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let link = from.find("](").and_then(|mid| {
            let end = from[mid..].find(')')? + mid;
            Some((&from[1..mid], &from[end + 1..]))
        });
        match link {
            Some((words, after)) => {
                out.push_str(words);
                rest = after;
            }
            None => {
                out.push('[');
                rest = &from[1..];
            }
        }
    }
    out.push_str(rest);
    out.retain(|c| c != '*' && c != '`' && !c.is_control());
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(text: &str) -> Line {
        Line::Heading(text.into())
    }

    fn t(text: &str) -> Line {
        Line::Text(text.into())
    }

    #[test]
    fn a_generated_list_loses_its_authors_and_links() {
        let body = "## What's Changed\n\
            * feat(settings): split `File types` out by @k in https://github.com/k/r/pull/295\n\
            * fix: say what was found by @file\n\n\n\
            **Full Changelog**: https://github.com/k/r/compare/v1...v2\n";
        assert_eq!(
            changes(body),
            [
                h("What's Changed"),
                t("feat(settings): split File types out"),
                t("fix: say what was found by @file"),
            ]
        );
    }

    #[test]
    fn how_to_install_folded_parts_and_commands_are_left_out() {
        let body = "## Install\n\n```\ncurl x | bash\n```\n\nOr the packages:\n\n- one\n\n\
            <details><summary>Other files</summary>\n\n- a file\n\n</details>\n\n\
            ## What's Changed\n* a fix\n\n## Install\n\n```\npip install x\n```\n";
        assert_eq!(changes(body), [h("What's Changed"), t("a fix")]);
    }

    #[test]
    fn a_written_changelog_reads_as_plain_text() {
        let body = "\n### 🚀 Features\n\n- **A page.** Window and `Tray`\n  moved there \
            ([#172](https://github.com/k/r/pull/172)).\n- `voice_a` [beta]\n\n### Empty\n\n### Fixed\n\n- x\n";
        assert_eq!(
            changes(body),
            [
                h("Features"),
                t("A page. Window and Tray moved there (#172)."),
                t("voice_a [beta]"),
                h("Fixed"),
                t("x"),
            ]
        );
    }

    #[test]
    fn notes_that_say_nothing_give_nothing_and_long_ones_are_cut() {
        assert_eq!(changes(""), []);
        assert_eq!(changes("## Install\nrun it\n## Nothing"), []);
        assert_eq!(changes(&"- x\n".repeat(500)).len(), MAX_LINES);
        for odd in ["[", "[a](", "```", "<details>", "é by @", "[é](é"] {
            let _ = changes(odd);
        }
    }
}
