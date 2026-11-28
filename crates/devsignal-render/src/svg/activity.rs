use std::fmt::Write as _;

use devsignal_core::activity_summary::ActivitySummary;

use crate::{
    RenderError,
    theme::{Palette, Variant},
};

use super::{Canvas, WIDTH};

pub fn activity_chart(summary: &ActivitySummary) -> Result<Vec<u8>, RenderError> {
    let title = "Coding languages · All time";
    let scope = "Share of added and deleted lines within recognized languages.";
    let coverage = match summary.recognized_percent() {
        0 => "Recognized languages accounted for less than 1% of measured changes.".into(),
        coverage => {
            format!("Recognized languages accounted for about {coverage}% of measured changes.")
        }
    };
    let mut description = format!("{scope} {coverage}");
    for (label, percent) in summary.languages() {
        write!(description, " {label}: {percent}%.").map_err(|_| RenderError::Svg)?;
    }
    let height = 166 + 44 * summary.languages().len();
    let colors = Palette::new(Variant::Light, None);
    let mut canvas = Canvas::new(height, title, &description)?;
    canvas.rect(
        [1, 1, WIDTH - 2, height - 2],
        colors.background,
        colors.border,
        16,
    )?;
    canvas.text([36, 48], title, 32, colors.primary, true)?;
    canvas.text([36, 83], scope, 22, colors.secondary, false)?;
    for (index, (label, percent)) in summary.languages().enumerate() {
        let y = 111 + 44 * index;
        canvas.text([36, y + 23], label, 24, colors.primary, true)?;
        canvas.rect([224, y + 2, 600, 25], colors.panel, colors.border, 6)?;
        canvas.rect(
            [224, y + 2, 6 * usize::from(percent), 25],
            colors.accent,
            colors.accent,
            6,
        )?;
        canvas.text(
            [852, y + 23],
            &format!("{percent}%"),
            24,
            colors.primary,
            true,
        )?;
    }
    canvas.text([36, height - 23], &coverage, 20, colors.secondary, false)?;
    canvas.finish()
}
