//! The theme files in `~/.config/lwe-gpui/themes/`.

use std::{fs, path::PathBuf};

use crate::{config, types::CustomTheme};

/// The theme the app ships as a starting point.
const EXAMPLE: &str = include_str!("../themes/nord.json");

pub fn folder() -> PathBuf {
    config::path("themes")
}

/// Names of the theme files (without ".json"), A to Z.
pub fn list() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder())
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_string()))
        .collect();
    names.sort();
    names
}

pub fn load(name: &str) -> Result<CustomTheme, String> {
    let text = fs::read_to_string(folder().join(format!("{name}.json"))).map_err(|error| error.to_string())?;
    CustomTheme::parse(&text)
}

/// Writes the example theme, unless a file of that name is already there.
pub fn add_example() -> Result<(), String> {
    let path = folder().join("nord.json");
    if path.exists() {
        return Ok(());
    }
    fs::create_dir_all(folder()).and_then(|()| fs::write(path, EXAMPLE)).map_err(|error| error.to_string())
}
