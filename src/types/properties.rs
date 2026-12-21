//! The user properties of a wallpaper: the options its author made adjustable (colors,
//! sliders, switches...). They are listed in `general.properties` of `project.json`.

use std::{fs, path::Path};

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Bool { default: bool },
    Slider { min: f64, max: f64, step: f64, default: f64 },
    /// `(label, value)` pairs.
    Combo { options: Vec<(String, String)>, default: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    /// The name `--set-property` takes.
    pub key: String,
    pub label: String,
    pub kind: Kind,
}

impl Property {
    /// The default, written the way `--set-property` takes it.
    pub fn default_text(&self) -> String {
        match &self.kind {
            Kind::Bool { default } => bool_text(*default),
            Kind::Slider { default, .. } => number_text(*default),
            Kind::Combo { default, .. } => default.clone(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Properties {
    pub items: Vec<Property>,
    /// Properties of a kind that cannot be edited here yet (colors, text, textures).
    pub unsupported: usize,
}

pub fn bool_text(on: bool) -> String {
    if on { "1" } else { "0" }.to_string()
}

/// `3` for whole numbers, `0.25` otherwise.
pub fn number_text(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        let text = format!("{value:.4}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// A JSON string or number as text.
fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_f64().map_or_else(|| number.to_string(), number_text),
        Value::Bool(on) => bool_text(*on),
        _ => String::new(),
    }
}

pub fn parse(project: &Value) -> Properties {
    let mut found: Vec<(f64, Property)> = Vec::new();
    let mut unsupported = 0;
    let Some(properties) = project["general"]["properties"].as_object() else { return Properties::default() };
    for (key, definition) in properties {
        let order = definition["order"].as_f64().unwrap_or(f64::MAX);
        let label = definition["text"].as_str().filter(|text| !text.is_empty() && !text.starts_with("ui_"));
        let label = label.unwrap_or(key).to_string();
        let value = &definition["value"];
        let kind = match definition["type"].as_str().unwrap_or_default().to_lowercase().as_str() {
            "bool" => Kind::Bool { default: value.as_bool().unwrap_or_else(|| value.as_f64().is_some_and(|n| n != 0.)) },
            "slider" => {
                let min = definition["min"].as_f64().unwrap_or(0.);
                let max = definition["max"].as_f64().unwrap_or(100.).max(min);
                let step = definition["step"].as_f64().filter(|step| *step > 0.).unwrap_or(1.);
                Kind::Slider { min, max, step, default: value.as_f64().unwrap_or(min).clamp(min, max) }
            }
            "combo" => {
                let options: Vec<(String, String)> = definition["options"]
                    .as_array()
                    .map(|options| {
                        options
                            .iter()
                            .map(|option| (option["label"].as_str().unwrap_or_default().to_string(), text_of(&option["value"])))
                            .collect()
                    })
                    .unwrap_or_default();
                if options.is_empty() {
                    continue;
                }
                Kind::Combo { default: text_of(value), options }
            }
            "color" | "textinput" | "scenetexture" | "file" | "directory" | "usershortcut" => {
                unsupported += 1;
                continue;
            }
            // Titles, descriptions, dividers and groups only lay the list out.
            _ => continue,
        };
        found.push((order, Property { key: key.clone(), label, kind }));
    }
    found.sort_by(|(a, x), (b, y)| a.total_cmp(b).then_with(|| x.key.cmp(&y.key)));
    Properties { items: found.into_iter().map(|(_, property)| property).collect(), unsupported }
}

/// Reads the properties of the wallpaper in `dir`. Empty when it has none or the file is unreadable.
pub fn read(dir: &Path) -> Properties {
    fs::read_to_string(dir.join("project.json"))
        .ok()
        .and_then(|json| serde_json::from_str::<Value>(&json).ok())
        .map(|project| parse(&project))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Value {
        serde_json::from_str(
            r#"{ "general": { "properties": {
                "schemecolor": { "order": 0, "text": "ui_browse_properties_scheme_color", "type": "color", "value": "0.1 0.2 0.3" },
                "speed":   { "order": 3, "text": "Speed", "type": "slider", "min": 0, "max": 2, "step": 0.25, "value": 1 },
                "bloom":   { "order": 2, "text": "Bloom", "type": "bool", "value": true },
                "style":   { "order": 1, "text": "Style", "type": "combo", "value": 2,
                             "options": [ { "label": "Soft", "value": 1 }, { "label": "Hard", "value": 2 } ] },
                "heading": { "order": 4, "text": "Section", "type": "text" }
            } } }"#,
        )
        .unwrap()
    }

    #[test]
    fn reads_editable_properties_in_order_and_counts_the_rest() {
        let found = parse(&project());
        let keys: Vec<&str> = found.items.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["style", "bloom", "speed"]);
        assert_eq!(found.unsupported, 1, "the color; the heading is only layout");
        assert_eq!(found.items[1].kind, Kind::Bool { default: true });
        assert_eq!(found.items[0].default_text(), "2");
        assert_eq!(found.items[2].kind, Kind::Slider { min: 0., max: 2., step: 0.25, default: 1. });
    }

    #[test]
    fn missing_properties_give_an_empty_list() {
        let found = parse(&serde_json::json!({ "title": "x" }));
        assert!(found.items.is_empty() && found.unsupported == 0);
    }

    #[test]
    fn numbers_are_written_for_the_command_line() {
        assert_eq!(number_text(3.0), "3");
        assert_eq!(number_text(0.25), "0.25");
        assert_eq!(number_text(0.1 + 0.2), "0.3");
        assert_eq!(bool_text(true), "1");
    }
}
