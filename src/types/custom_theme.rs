//! A theme file: colors, panel widths and how the animations feel. Every part is optional.
//! Which layout is used is not part of it: that stays the "Layout" setting.

use serde::Deserialize;

/// The colors a theme may replace. A missing one keeps the built-in color.
#[derive(Clone, Copy, Default, Deserialize, PartialEq, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    pub background: Option<Hex>,
    pub card: Option<Hex>,
    pub raised: Option<Hex>,
    pub line: Option<Hex>,
    pub text: Option<Hex>,
    pub muted: Option<Hex>,
    pub accent: Option<Hex>,
    pub accent_hover: Option<Hex>,
    pub accent_text: Option<Hex>,
    pub accent_soft: Option<Hex>,
    pub green: Option<Hex>,
    pub amber: Option<Hex>,
    pub red: Option<Hex>,
    pub red_border: Option<Hex>,
    pub red_bg: Option<Hex>,
    pub red_bg_hover: Option<Hex>,
    pub red_text: Option<Hex>,
    pub glow: Option<Hex>,
}

/// A color written as "#rrggbb".
#[derive(Clone, Copy, Deserialize, PartialEq, Debug)]
#[serde(try_from = "String")]
pub struct Hex(pub u32);

impl TryFrom<String> for Hex {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(Hex)
            .ok_or_else(|| format!("\"{text}\" is not a color like #88c0d0"))
    }
}

/// `share` of the way from `a` to `b`.
fn mix(a: u32, b: u32, share: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |out, &shift| {
        let (from, to) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
        out | (((from + (to - from) * share).round() as u32) << shift)
    })
}

impl Colors {
    /// Fills the tints that follow from the accent, so a theme that only sets the accent does
    /// not keep blue hovers and highlights. `background` is the built-in one of this mode.
    fn with_tints(mut self, background: u32) -> Self {
        let background = self.background.map_or(background, |color| color.0);
        if let Some(Hex(accent)) = self.accent {
            self.accent_hover.get_or_insert(Hex(mix(accent, 0xffffff, 0.18)));
            self.accent_soft.get_or_insert(Hex(mix(accent, background, 0.8)));
            self.glow.get_or_insert(Hex(mix(accent, background, 0.85)));
        } else if self.background.is_some() {
            self.glow.get_or_insert(Hex(background));
        }
        self
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Sizes {
    pub sidebar_width: f32,
    pub rail_width: f32,
    pub details_width: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Self { sidebar_width: 208., rail_width: 68., details_width: 344. }
    }
}

/// How the animations feel. The "Animations" setting still decides whether they play at all.
#[derive(Clone, Copy, Deserialize, PartialEq, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    pub duration_ms: u64,
    pub card_rise_px: f32,
    pub hover_lift_px: f32,
    pub equalizer: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self { duration_ms: 200, card_rise_px: 8., hover_lift_px: 3., equalizer: true }
    }
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct CustomTheme {
    /// Used with the dark theme.
    pub colors: Colors,
    /// Used with the light theme. Without it, light keeps the built-in colors.
    pub light: Colors,
    pub sizes: Sizes,
    pub animation: Motion,
}

impl CustomTheme {
    /// Reads a theme file and keeps its numbers within what the window can show.
    pub fn parse(json: &str) -> Result<Self, String> {
        let mut theme: CustomTheme = serde_json::from_str(json).map_err(|error| error.to_string())?;
        theme.colors = theme.colors.with_tints(0x0b1016);
        theme.light = theme.light.with_tints(0xf3f5f8);
        let sizes = &mut theme.sizes;
        sizes.sidebar_width = sizes.sidebar_width.clamp(170., 300.);
        sizes.rail_width = sizes.rail_width.clamp(56., 96.);
        sizes.details_width = sizes.details_width.clamp(320., 480.);
        let motion = &mut theme.animation;
        motion.duration_ms = motion.duration_ms.min(600);
        motion.card_rise_px = motion.card_rise_px.clamp(0., 32.);
        motion.hover_lift_px = motion.hover_lift_px.clamp(0., 4.);
        Ok(theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_theme_loads() {
        let theme = CustomTheme::parse(include_str!("../themes/nord.json")).unwrap();
        assert_eq!(theme.colors.background, Some(Hex(0x2e3440)));
        assert_eq!(theme.light, Colors::default());
    }

    #[test]
    fn an_empty_theme_changes_nothing() {
        assert_eq!(CustomTheme::parse("{}").unwrap(), CustomTheme::default());
    }

    #[test]
    fn an_accent_brings_its_tints() {
        let theme = CustomTheme::parse(r##"{"colors":{"accent":"#000000","background":"#ffffff"}}"##).unwrap();
        assert_eq!(theme.colors.accent_soft, Some(Hex(0xcccccc)));
        assert!(theme.colors.accent_hover.is_some() && theme.colors.glow.is_some());
    }

    #[test]
    fn mistakes_are_reported_and_numbers_clamped() {
        assert!(CustomTheme::parse(r##"{"colors":{"acent":"#000000"}}"##).unwrap_err().contains("acent"));
        assert!(CustomTheme::parse(r#"{"colors":{"card":"blue"}}"#).unwrap_err().contains("blue"));
        assert!(CustomTheme::parse(r#"{"layout":"rail"}"#).is_err());
        let theme = CustomTheme::parse(r#"{"sizes":{"details_width":9000}}"#).unwrap();
        assert_eq!(theme.sizes.details_width, 480.);
    }
}
