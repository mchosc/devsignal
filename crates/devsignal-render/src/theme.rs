use devsignal_core::config::ThemeVariant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Light,
    Dark,
}

impl Variant {
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

pub fn variants(variant: ThemeVariant) -> &'static [Variant] {
    match variant {
        ThemeVariant::Light => &[Variant::Light],
        ThemeVariant::Dark => &[Variant::Dark],
        ThemeVariant::Both => &[Variant::Light, Variant::Dark],
    }
}

pub struct Palette<'a> {
    pub background: &'static str,
    pub panel: &'static str,
    pub border: &'static str,
    pub primary: &'static str,
    pub secondary: &'static str,
    pub accent: &'a str,
    pub activity: [&'static str; 4],
}

impl<'a> Palette<'a> {
    pub fn new(variant: Variant, override_accent: Option<&'a str>) -> Self {
        let mut palette = match variant {
            Variant::Dark => Self {
                background: "#080E19",
                panel: "#101D2E",
                border: "#28435C",
                primary: "#EDF5FF",
                secondary: "#B0C1D5",
                accent: "#63CFFF",
                activity: ["#1C3148", "#264F6E", "#2B82A7", "#63CFFF"],
            },
            Variant::Light => Self {
                background: "#F5F8FC",
                panel: "#FFFFFF",
                border: "#CBD5E1",
                primary: "#132238",
                secondary: "#475569",
                accent: "#075985",
                activity: ["#E4EEF5", "#B1D4E5", "#468EAE", "#075985"],
            },
        };
        if let Some(accent) = override_accent.filter(|accent| {
            contrast(accent, palette.background).is_some_and(|ratio| ratio >= 4.5)
                && contrast(accent, palette.panel).is_some_and(|ratio| ratio >= 4.5)
        }) {
            palette.accent = accent;
        }
        palette
    }
}

fn contrast(a: &str, b: &str) -> Option<f64> {
    let (a, b) = (luminance(a)?, luminance(b)?);
    Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
}

fn luminance(hex: &str) -> Option<f64> {
    let hex = hex.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let linear = |part| {
        u8::from_str_radix(part, 16).ok().map(|value| {
            let s = f64::from(value) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        })
    };
    Some(0.2126 * linear(&hex[..2])? + 0.7152 * linear(&hex[2..4])? + 0.0722 * linear(&hex[4..])?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_tokens_meet_aa_against_both_surfaces() {
        for variant in [Variant::Dark, Variant::Light] {
            let palette = Palette::new(variant, None);
            for color in [palette.primary, palette.secondary, palette.accent] {
                for surface in [palette.background, palette.panel] {
                    assert!(
                        contrast(color, surface).unwrap() >= 4.5,
                        "{color} on {surface}"
                    );
                }
            }
        }
        assert_eq!(
            Palette::new(Variant::Light, Some("#FFFFFF")).accent,
            "#075985"
        );
    }
}
