//! Step indicators: a spinner while an operation runs, replaced by a result
//! marker when it finishes.

use std::time::Duration;

use indicatif::{ProgressBar, ProgressStyle};

use super::{paint, settings, Settings, FAILURE, SUCCESS};

/// Spinner frames; indicatif shows the last one only after finishing, and
/// finished spinners are cleared, so it is never drawn.
const FRAMES: &[&str] = &["◜", "◠", "◝", "◞", "◡", "◟", " "];

/// A running operation. Close it with [`Step::done`] or [`Step::finish`];
/// dropping it unfinished (e.g. returning early with `?`) reports failure.
#[must_use]
pub struct Step {
    label: String,
    settings: Settings,
    spinner: Option<ProgressBar>,
    finished: bool,
}

pub fn step(label: &str) -> Step {
    let settings = settings();
    let spinner = settings.animate.then(|| {
        let bar = ProgressBar::new_spinner();
        bar.set_style(
            ProgressStyle::with_template("{spinner:.cyan} {msg}")
                .expect("valid spinner template")
                .tick_strings(FRAMES),
        );
        bar.set_message(format!("{label}..."));
        bar.enable_steady_tick(Duration::from_millis(80));
        bar
    });
    Step {
        label: label.to_string(),
        settings,
        spinner,
        finished: false,
    }
}

impl Step {
    pub fn done(self) {
        self.finish(true);
    }

    pub fn finish(mut self, ok: bool) {
        self.close(ok);
    }

    fn close(&mut self, ok: bool) {
        if std::mem::replace(&mut self.finished, true) {
            return;
        }
        if let Some(bar) = self.spinner.take() {
            bar.finish_and_clear();
        }
        if self.settings.decorate {
            eprintln!("{}", result_line(ok, &self.label, self.settings.color));
        }
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        self.close(false);
    }
}

fn result_line(ok: bool, label: &str, color: bool) -> String {
    let (mark, style) = if ok {
        ("✓", SUCCESS)
    } else {
        ("✗", FAILURE)
    };
    format!("{} {label}", paint(mark, style, color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_lines_use_success_and_failure_markers() {
        assert_eq!(
            result_line(true, "Detecting AI tools", false),
            "✓ Detecting AI tools"
        );
        assert_eq!(
            result_line(false, "Installing content", false),
            "✗ Installing content"
        );
        let colored = result_line(false, "Installing content", true);
        assert!(colored.starts_with("\x1b[") && colored.contains("✗\x1b[0m"));
    }

    #[test]
    fn undecorated_steps_never_spin() {
        // Unit tests run without `ui::init`, i.e. with plain settings.
        let s = step("Detecting AI tools");
        assert!(s.spinner.is_none());
        s.done();
    }
}
