use crate::{
    RenderError,
    modules::{Content, Section, View, percent},
    theme::Palette,
};

use super::{Canvas, WIDTH, short};

pub fn banner(view: &View<'_>, colors: &Palette<'_>) -> Result<Vec<u8>, RenderError> {
    let title = format!("{} — synthetic DevSignal portfolio", view.name);
    let desc = format!(
        "A static Command Centre banner for {}. {}. Synthetic example, not a live profile.",
        view.login, view.headline
    );
    let mut svg = Canvas::new(250, &title, &desc)?;
    svg.rect([0, 0, WIDTH, 250], colors.background, "none", 16)?;
    svg.rect([1, 1, WIDTH - 2, 248], "none", colors.border, 16)?;
    svg.rect([33, 33, 3, 184], colors.accent, "none", 1)?;
    svg.text(
        [53, 55],
        "DEV SIGNAL  /  COMMAND CENTRE",
        15,
        colors.accent,
        true,
    )?;
    svg.text([53, 117], &short(view.name, 28), 48, colors.primary, true)?;
    svg.text(
        [55, 154],
        &short(view.headline, 55),
        20,
        colors.secondary,
        false,
    )?;
    svg.text(
        [55, 207],
        &format!("@{}  /  SYNTHETIC DEMO", view.login),
        15,
        colors.accent,
        true,
    )?;
    for line in [
        [725, 47, 852, 47],
        [852, 47, 852, 95],
        [852, 95, 911, 95],
        [748, 90, 818, 90],
        [818, 90, 818, 188],
        [818, 188, 904, 188],
        [717, 159, 778, 159],
        [778, 159, 778, 208],
    ] {
        svg.line(line, colors.border)?;
    }
    for [x, y, r] in [
        [725, 47, 4],
        [852, 47, 3],
        [911, 95, 6],
        [748, 90, 3],
        [818, 188, 4],
        [904, 188, 4],
        [717, 159, 3],
        [778, 208, 4],
    ] {
        svg.circle([x, y, r], if r > 3 { colors.accent } else { colors.border })?;
    }
    svg.finish()
}

pub fn panel(section: &Section<'_>, colors: &Palette<'_>) -> Result<Option<Vec<u8>>, RenderError> {
    let mut svg = match &section.content {
        Content::Projects(rows) if !rows.is_empty() => {
            let count = rows.len().min(8);
            let mut svg = frame(
                section,
                85 + count.div_ceil(2) * 103,
                &format!("{}  /  FIXTURE REPOSITORIES", count),
                colors,
            )?;
            for (i, row) in rows.iter().take(count).enumerate() {
                let (x, y) = (28 + (i % 2) * 461, 69 + (i / 2) * 103);
                svg.rect([x, y, 444, 90], colors.panel, colors.border, 9)?;
                svg.circle([x + 19, y + 26, 3], colors.accent)?;
                svg.text(
                    [x + 32, y + 31],
                    &short(&row.title, 30),
                    20,
                    colors.primary,
                    true,
                )?;
                if !row.note.is_empty() {
                    svg.text(
                        [x + 18, y + 55],
                        &short(&row.note, 40),
                        13,
                        colors.accent,
                        false,
                    )?;
                }
                svg.text(
                    [x + 18, y + 74],
                    &short(&row.detail, 55),
                    13,
                    colors.secondary,
                    false,
                )?;
            }
            svg
        }
        Content::Organizations(rows) if !rows.is_empty() => {
            let mut svg = frame(
                section,
                96 + rows.len().div_ceil(3) * 86,
                "CURATED ASSOCIATIONS",
                colors,
            )?;
            for (i, row) in rows.iter().enumerate() {
                let (x, y) = (28 + (i % 3) * 305, 68 + (i / 3) * 86);
                let label = row
                    .title
                    .strip_prefix("devsignal-fixture-")
                    .unwrap_or(&row.title);
                svg.rect([x, y, 292, 73], colors.panel, colors.border, 9)?;
                svg.circle([x + 17, y + 24, 4], colors.accent)?;
                svg.text(
                    [x + 31, y + 29],
                    &short(label, 22),
                    18,
                    colors.primary,
                    true,
                )?;
                svg.text([x + 31, y + 53], &row.detail, 14, colors.secondary, false)?;
            }
            svg
        }
        Content::Technology { mix: Some(mix), .. } if !mix.rows.is_empty() => {
            let mut svg = frame(
                section,
                97 + mix.rows.len() * 36,
                &format!("{} OF {} REPOSITORIES MEASURED", mix.measured, mix.selected),
                colors,
            )?;
            for (index, row) in mix.rows.iter().enumerate() {
                let y = 77 + index * 36;
                svg.text(
                    [34, y + 16],
                    &short(&row.label, 24),
                    15,
                    colors.primary,
                    true,
                )?;
                svg.rect([275, y, 540, 18], colors.panel, colors.border, 4)?;
                let width = (540 * usize::from(row.tenths)).div_ceil(1000);
                if width > 0 {
                    svg.rect([275, y, width, 18], colors.accent, "none", 4)?;
                }
                svg.text(
                    [843, y + 16],
                    &percent(row.tenths),
                    16,
                    colors.secondary,
                    true,
                )?;
            }
            svg
        }
        Content::Telemetry(metrics) if !metrics.is_empty() => {
            let mut svg = frame(section, 171, "SELECTED FIXTURE REPOSITORIES", colors)?;
            let width = (904 - (metrics.len() - 1) * 10) / metrics.len();
            for (index, metric) in metrics.iter().enumerate() {
                let x = 28 + index * (width + 10);
                svg.rect([x, 66, width, 79], colors.panel, colors.border, 9)?;
                svg.text([x + 12, 87], metric.label, 13, colors.secondary, true)?;
                svg.text(
                    [x + 12, 116],
                    &metric.value,
                    if metric.value.len() > 9 { 17 } else { 25 },
                    colors.primary,
                    true,
                )?;
                if !metric.state.is_empty() {
                    svg.text([x + 12, 136], metric.state, 12, colors.accent, false)?;
                }
            }
            svg
        }
        Content::Calendar(calendar) => {
            let weeks = calendar.cells.last().map_or(1, |cell| cell.week + 1);
            let step = (812 / weeks).clamp(8, 23);
            let mut svg = frame(
                section,
                112 + step * 7,
                &format!("{} → {} UTC", calendar.from, calendar.to),
                colors,
            )?;
            for (day, label) in ["S", "M", "T", "W", "T", "F", "S"].into_iter().enumerate() {
                svg.text(
                    [39, 70 + day * step + step - 6],
                    label,
                    step.min(12),
                    colors.secondary,
                    false,
                )?;
            }
            for cell in &calendar.cells {
                let color = match cell.count {
                    None => "none",
                    Some(0) => colors.activity[0],
                    Some(1..=2) => colors.activity[1],
                    Some(3..=5) => colors.activity[2],
                    Some(_) => colors.activity[3],
                };
                svg.rect(
                    [
                        65 + cell.week * step,
                        70 + cell.weekday * step,
                        step - 4,
                        step - 4,
                    ],
                    color,
                    colors.border,
                    3,
                )?;
            }
            let y = 83 + 7 * step;
            for (i, (label, fill)) in [
                ("Missing", "none"),
                ("0", colors.activity[0]),
                ("1–2", colors.activity[1]),
                ("3–5", colors.activity[2]),
                ("6+", colors.activity[3]),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 65 + i * 100;
                svg.rect([x, y, 13, 13], fill, colors.border, 3)?;
                svg.text([x + 20, y + 11], label, 12, colors.secondary, false)?;
            }
            svg
        }
        _ => return Ok(None),
    };
    svg.line([28, 55, 932, 55], colors.border)?;
    svg.finish().map(Some)
}

fn frame(
    section: &Section<'_>,
    height: usize,
    detail: &str,
    colors: &Palette<'_>,
) -> Result<Canvas, RenderError> {
    let mut svg = Canvas::new(height, section.title, &section.note)?;
    svg.rect([0, 0, WIDTH, height], colors.background, "none", 13)?;
    svg.rect([1, 1, WIDTH - 2, height - 2], "none", colors.border, 13)?;
    svg.text([29, 38], section.title, 25, colors.primary, true)?;
    svg.text([620, 36], &short(detail, 34), 12, colors.accent, true)?;
    Ok(svg)
}
