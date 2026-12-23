use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

/// What one RGB device shows while following the screen.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Place { #[default] Around, Top, Bottom, Left, Right, Off }

impl Place {
    pub fn next(self) -> Self {
        use Place::*;
        match self { Around => Top, Top => Bottom, Bottom => Left, Left => Right, Right => Off, Off => Around }
    }
    pub fn label(self) -> &'static str {
        use Place::*;
        match self { Around => "Around screen", Top => "Top edge", Bottom => "Bottom edge", Left => "Left edge", Right => "Right edge", Off => "Off" }
    }
}

/// How keyboard keys are colored.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum KeyPattern { #[default] #[serde(alias = "Screen")] Rainbow, Rows }

impl KeyPattern {
    pub fn next(self) -> Self {
        match self { Self::Rainbow => Self::Rows, Self::Rows => Self::Rainbow }
    }
    pub fn label(self) -> &'static str {
        match self { Self::Rainbow => "Rainbow", Self::Rows => "Color rows" }
    }
}

/// Where the colors come from.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode { Single, #[default] Outside, Pattern, Zone, Whole }

impl Mode {
    pub const ALL: [Self; 5] = [Self::Single, Self::Outside, Self::Pattern, Self::Zone, Self::Whole];
    pub fn label(self) -> &'static str {
        match self { Self::Single => "Single color", Self::Outside => "Outside edges", Self::Pattern => "Pattern", Self::Zone => "Zone", Self::Whole => "Whole screen" }
    }
    pub fn needs_screen(self) -> bool {
        matches!(self, Self::Outside | Self::Zone | Self::Whole)
    }
}

#[derive(Clone, Debug, Default)]
pub struct DeviceConfig {
    pub places: BTreeMap<String, Place>,
    pub pattern: KeyPattern,
    pub mode: Mode,
    pub color: String,
    /// Key name ("A", "Space"...) to "#rrggbb"; wins over the pattern.
    pub keys: BTreeMap<String, String>,
}
