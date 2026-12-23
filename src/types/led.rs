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
pub enum KeyPattern { #[default] Screen, Rainbow, Rows }

impl KeyPattern {
    pub fn next(self) -> Self {
        match self { Self::Screen => Self::Rainbow, Self::Rainbow => Self::Rows, Self::Rows => Self::Screen }
    }
    pub fn label(self) -> &'static str {
        match self { Self::Screen => "Mirror screen", Self::Rainbow => "Rainbow", Self::Rows => "Color rows" }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DeviceConfig {
    pub places: BTreeMap<String, Place>,
    pub pattern: KeyPattern,
    /// Key name ("A", "Space"...) to "#rrggbb"; wins over the pattern.
    pub keys: BTreeMap<String, String>,
}
