//! Terminal presentation: the help banner, status markers and spinners.
//!
//! Commands only report steps (`ui::step`); this module decides whether and
//! how to draw them. Decorations go to stderr and appear only when both
//! stdout and stderr are interactive terminals, so redirected, piped and CI
//! output is exactly the plain command output.

pub mod banner;
mod progress;

pub use progress::step;

use std::io::IsTerminal;
use std::sync::OnceLock;

use clap::builder::styling::{Ansi256Color, AnsiColor, Style};

const ACCENT: Style = Style::new().fg_color(Some(clap::builder::styling::Color::Ansi256(
    Ansi256Color(135),
)));
const BOLD: Style = Style::new().bold();
const SUCCESS: Style = AnsiColor::Green.on_default();
const FAILURE: Style = AnsiColor::Red.on_default().bold();

/// How much presentation the terminal and flags allow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Intro, step results and outro on stderr.
    pub decorate: bool,
    /// Animated spinners while a step runs.
    pub animate: bool,
    pub color: bool,
}

/// Facts about the environment that decide [`Settings`].
pub struct Terminal {
    pub stdout_tty: bool,
    pub stderr_tty: bool,
    pub no_color: bool,
    pub dumb: bool,
}

impl Terminal {
    pub fn current() -> Terminal {
        Terminal {
            stdout_tty: std::io::stdout().is_terminal(),
            stderr_tty: std::io::stderr().is_terminal(),
            // https://no-color.org: any non-empty value disables color.
            no_color: std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()),
            dumb: std::env::var_os("TERM").is_some_and(|t| t == "dumb"),
        }
    }
}

impl Settings {
    pub fn resolve(term: &Terminal, quiet: bool, no_animated: bool) -> Settings {
        let decorate = term.stdout_tty && term.stderr_tty && !term.dumb && !quiet;
        Settings {
            decorate,
            animate: decorate && !no_animated,
            color: decorate && !term.no_color,
        }
    }
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();

pub fn init(settings: Settings) {
    let _ = SETTINGS.set(settings);
    // indicatif styles its templates through `console`.
    console::set_colors_enabled(settings.color);
    console::set_colors_enabled_stderr(settings.color);
}

fn settings() -> Settings {
    SETTINGS.get().copied().unwrap_or_default()
}

fn paint(text: &str, style: Style, color: bool) -> String {
    if color {
        format!("{style}{text}{style:#}")
    } else {
        text.to_string()
    }
}

pub fn intro() {
    let s = settings();
    if s.decorate {
        eprintln!(
            "{} {}\n",
            paint("◇", ACCENT, s.color),
            paint("ROY", BOLD, s.color)
        );
    }
}

pub fn outro(dry_run: bool) {
    let s = settings();
    if s.decorate {
        let text = if dry_run {
            "Dry run complete."
        } else {
            "Ready."
        };
        eprintln!("\n{} {text}", paint("◆", ACCENT, s.color));
    }
}

/// Reports a fatal error. Steps still running were already closed as failed
/// when their guards dropped, so no spinner can overwrite this line.
pub fn error(message: &str) {
    eprintln!("{} {message}", paint("error:", FAILURE, settings().color));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(stdout_tty: bool, stderr_tty: bool) -> Terminal {
        Terminal {
            stdout_tty,
            stderr_tty,
            no_color: false,
            dumb: false,
        }
    }

    #[test]
    fn interactive_terminal_gets_animated_color() {
        let s = Settings::resolve(&term(true, true), false, false);
        assert_eq!(
            s,
            Settings {
                decorate: true,
                animate: true,
                color: true
            }
        );
    }

    #[test]
    fn redirected_or_piped_output_is_plain() {
        for (out, err) in [(false, true), (true, false), (false, false)] {
            assert_eq!(
                Settings::resolve(&term(out, err), false, false),
                Settings::default()
            );
        }
    }

    #[test]
    fn no_color_keeps_markers_without_ansi() {
        let t = Terminal {
            no_color: true,
            ..term(true, true)
        };
        let s = Settings::resolve(&t, false, false);
        assert!(s.decorate && s.animate && !s.color);
    }

    #[test]
    fn dumb_terminal_is_plain() {
        let t = Terminal {
            dumb: true,
            ..term(true, true)
        };
        assert_eq!(Settings::resolve(&t, false, false), Settings::default());
    }

    #[test]
    fn quiet_disables_all_decoration() {
        assert_eq!(
            Settings::resolve(&term(true, true), true, false),
            Settings::default()
        );
    }

    #[test]
    fn no_animated_keeps_static_markers() {
        let s = Settings::resolve(&term(true, true), false, true);
        assert!(s.decorate && !s.animate && s.color);
    }

    #[test]
    fn paint_is_plain_without_color() {
        assert_eq!(paint("ROY", BOLD, false), "ROY");
        assert_eq!(paint("ROY", BOLD, true), "\x1b[1mROY\x1b[0m");
    }
}
