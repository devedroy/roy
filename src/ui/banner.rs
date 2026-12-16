//! Banner shown above `roy` / `roy --help` usage.

use clap::builder::styling::{Ansi256Color, Color, Style};

use super::{paint, ACCENT};

const ART: [&str; 6] = [
    "██████╗  ██████╗ ██╗   ██╗",
    "██╔══██╗██╔═══██╗╚██╗ ██╔╝",
    "██████╔╝██║   ██║ ╚████╔╝",
    "██╔══██╗██║   ██║  ╚██╔╝",
    "██║  ██║╚██████╔╝   ██║",
    "╚═╝  ╚═╝ ╚═════╝    ╚═╝",
];
/// Cyan to purple, one shade per row. 256-color codes are far more widely
/// supported than truecolor, and per-row styling keeps columns aligned.
const GRADIENT: [u8; 6] = [51, 45, 75, 105, 141, 135];
const TAGLINE: &str = "One toolkit. Any repo.";
const INDENT: &str = "  ";

/// Columns the art needs; narrower terminals get a text-only banner.
fn art_width() -> usize {
    INDENT.len() + ART.iter().map(|l| l.chars().count()).max().unwrap_or(0)
}

/// Renders the banner. `width` is the terminal width when known; `color`
/// embeds ANSI styles (clap strips them when the help stream has no color).
pub fn render(width: Option<usize>, color: bool) -> String {
    let mut lines = Vec::new();
    if width.is_some_and(|w| w < art_width()) {
        lines.push(format!("{INDENT}{}", paint("ROY", ACCENT.bold(), color)));
    } else {
        for (row, shade) in ART.iter().zip(GRADIENT) {
            let style = Style::new().fg_color(Some(Color::Ansi256(Ansi256Color(shade))));
            lines.push(format!("{INDENT}{}", paint(row, style, color)));
        }
    }
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    lines.extend([
        String::new(),
        format!("{INDENT}{TAGLINE}"),
        String::new(),
        format!("{INDENT}{}", paint(&version, Style::new().dimmed(), color)),
    ]);
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_banner_has_art_tagline_and_package_version() {
        let banner = render(None, false);
        assert!(!banner.contains('\x1b'));
        let lines: Vec<&str> = banner.lines().collect();
        assert_eq!(lines[0], "  ██████╗  ██████╗ ██╗   ██╗");
        assert_eq!(lines[5], "  ╚═╝  ╚═╝ ╚═════╝    ╚═╝");
        assert_eq!(lines[7], "  One toolkit. Any repo.");
        assert_eq!(lines[9], format!("  v{}", env!("CARGO_PKG_VERSION")));
        assert_eq!(lines.len(), 10);
    }

    #[test]
    fn colored_banner_resets_every_styled_line() {
        let banner = render(Some(80), true);
        for (line, shade) in banner.lines().zip(GRADIENT) {
            assert!(
                line.starts_with(&format!("  \x1b[38;5;{shade}m")),
                "{line:?}"
            );
            assert!(line.ends_with("\x1b[0m"), "{line:?}");
        }
        assert!(banner.lines().last().unwrap().ends_with("\x1b[0m"));
    }

    #[test]
    fn colored_banner_matches_plain_text_once_styles_are_removed() {
        let stripped = render(None, true)
            .split('\x1b')
            .enumerate()
            .map(|(i, part)| {
                if i == 0 {
                    part
                } else {
                    part.split_once('m').map_or(part, |(_, rest)| rest)
                }
            })
            .collect::<String>();
        assert_eq!(stripped, render(None, false));
    }

    #[test]
    fn narrow_terminal_gets_compact_banner() {
        let banner = render(Some(art_width() - 1), false);
        assert!(!banner.contains('█'));
        assert!(banner.starts_with("  ROY\n"));
        assert!(banner.contains(TAGLINE));
        assert!(banner.lines().all(|l| l.chars().count() < art_width()));
        assert!(render(Some(art_width()), false).contains('█'));
    }
}
