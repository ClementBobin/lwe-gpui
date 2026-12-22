//! The user properties of a wallpaper: the options its author made adjustable (colors,
//! sliders, switches...). They are listed in `general.properties` of `project.json`.

use std::{collections::BTreeMap, fs, path::Path};

use serde_json::Value;

use super::conditions;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Bool { default: bool },
    Slider { min: f64, max: f64, step: f64, default: f64 },
    /// `(label, value)` pairs.
    Combo { options: Vec<(String, String)>, default: String },
    /// Channels from 0 to 1. `alpha` is kept only when the author wrote one.
    Color { default: [f64; 3], alpha: Option<f64> },
    /// Free text (also user shortcuts).
    Text { default: String },
    /// A path: a file, a folder (`directory`) or a replacement texture.
    Path { default: String, directory: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    /// The name `--set-property` takes.
    pub key: String,
    pub label: String,
    pub kind: Kind,
    /// The author's section title shown above this property.
    pub heading: Option<String>,
    /// The author's rule for showing this property, such as `bloom.value == true`.
    pub condition: Option<String>,
}

impl Property {
    /// The default, written the way `--set-property` takes it.
    pub fn default_text(&self) -> String {
        match &self.kind {
            Kind::Bool { default } => bool_text(*default),
            Kind::Slider { default, .. } => number_text(*default),
            Kind::Combo { default, .. } | Kind::Text { default } | Kind::Path { default, .. } => default.clone(),
            Kind::Color { default, alpha } => color_text(*default, *alpha),
        }
    }
}

#[derive(Clone, Default)]
pub struct Properties {
    pub items: Vec<Property>,
}

impl Properties {
    /// Whether the author's condition lets `property` show, given the values changed so far.
    /// A rule that cannot be understood never hides anything.
    pub fn visible(&self, property: &Property, changed: &BTreeMap<String, String>) -> bool {
        let value_of = |name: &str| {
            let found = self.items.iter().find(|item| item.key == name)?;
            Some(changed.get(name).cloned().unwrap_or_else(|| found.default_text()))
        };
        property.condition.as_deref().and_then(|rule| conditions::evaluate(rule, &value_of)).unwrap_or(true)
    }
}

/// Reads a color the way the renderer does: `#rgb`, `#rrggbb[aa]`, or three or four numbers
/// split by spaces or commas. Numbers without any decimal point are on the 0-255 scale.
pub fn parse_color(text: &str) -> Option<([f64; 3], Option<f64>)> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let long: String = match hex.len() {
            3 | 4 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 | 8 => hex.to_string(),
            _ => return None,
        };
        let channel = |i: usize| u8::from_str_radix(&long[i * 2..i * 2 + 2], 16).ok().map(|n| f64::from(n) / 255.);
        let alpha = if long.len() == 8 { Some(channel(3)?) } else { None };
        return Some(([channel(0)?, channel(1)?, channel(2)?], alpha));
    }
    let scale = if text.contains('.') { 1. } else { 255. };
    let parts: Vec<f64> = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f64>().ok().map(|n| (n / scale).clamp(0., 1.)))
        .collect::<Option<_>>()?;
    match parts[..] {
        [r, g, b] => Some(([r, g, b], None)),
        [r, g, b, a] => Some(([r, g, b], Some(a))),
        _ => None,
    }
}

/// Always with decimals: without them the renderer would read `1 0 0` as almost black.
pub fn color_text(rgb: [f64; 3], alpha: Option<f64>) -> String {
    let channels: Vec<String> = rgb.into_iter().chain(alpha).map(|c| format!("{:.5}", c.clamp(0., 1.))).collect();
    channels.join(" ")
}

/// `0xrrggbb`, for drawing a swatch.
pub fn color_hex(rgb: [f64; 3]) -> u32 {
    rgb.iter().fold(0, |all, c| (all << 8) | (c.clamp(0., 1.) * 255.).round() as u32)
}

/// Removes HTML tags (authors style their labels with them) and extra spaces.
fn strip_html(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        // A lone `<` (as in "speed < 1") is not a tag.
        let tag = rest[start + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        match rest[start..].find('>') {
            Some(end) if tag => {
                out.push_str(&rest[..start]);
                out.push(' ');
                rest = &rest[start + end + 1..];
            }
            _ => {
                out.push_str(&rest[..=start]);
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    out.replace("&nbsp;", " ").replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `scheme_color` and `schemecolor` become readable titles.
fn humanize(key: &str) -> String {
    let key = key.strip_prefix("ui_browse_properties_").unwrap_or(key);
    if key == "schemecolor" {
        return "Scheme color".to_string();
    }
    let spaced = key.replace(['_', '-'], " ");
    let mut chars = spaced.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// The shown form of an author's text: translated from the wallpaper's own English table
/// when it is a `ui_` key, without HTML. `None` when nothing is left.
fn label_of(project: &Value, text: Option<&str>) -> Option<String> {
    let text = text?;
    let translated = project["general"]["localization"]["en-us"][text].as_str();
    let shown = match translated {
        Some(found) => strip_html(found),
        None if text.starts_with("ui_") => humanize(text),
        None => strip_html(text),
    };
    (!shown.is_empty()).then_some(shown)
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

/// A combo value as the renderer keys it: it cuts numbers down to whole ones.
fn option_value(value: &Value) -> String {
    match value.as_f64() {
        Some(number) => format!("{}", number.trunc() as i64),
        None => text_of(value),
    }
}

pub fn parse(project: &Value) -> Properties {
    let Some(properties) = project["general"]["properties"].as_object() else { return Properties::default() };
    let mut ordered: Vec<(&String, &Value)> = properties.iter().collect();
    let order = |definition: &Value| definition["order"].as_f64().unwrap_or(f64::MAX);
    ordered.sort_by(|(x, a), (y, b)| order(a).total_cmp(&order(b)).then_with(|| x.cmp(y)));

    let mut items = Vec::new();
    // Waits for the next property, so a section with nothing to edit shows no title.
    let mut heading = None;
    for (key, definition) in ordered {
        let text = label_of(project, definition["text"].as_str());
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
                            .map(|option| {
                                let value = option_value(&option["value"]);
                                let label = label_of(project, option["label"].as_str()).unwrap_or_else(|| value.clone());
                                (label, value)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if options.is_empty() {
                    continue;
                }
                Kind::Combo { default: option_value(value), options }
            }
            "color" => {
                let (default, alpha) = value.as_str().and_then(parse_color).unwrap_or(([1.; 3], None));
                Kind::Color { default, alpha }
            }
            "textinput" | "usershortcut" => Kind::Text { default: text_of(value) },
            "file" | "scenetexture" => Kind::Path { default: text_of(value), directory: false },
            "directory" => Kind::Path { default: text_of(value), directory: true },
            // Titles, dividers and groups lay the list out.
            "text" | "group" | "" => {
                heading = text.or(heading);
                continue;
            }
            _ => continue,
        };
        items.push(Property {
            key: key.clone(),
            label: text.unwrap_or_else(|| humanize(key)),
            kind,
            heading: heading.take(),
            condition: definition["condition"].as_str().filter(|rule| !rule.trim().is_empty()).map(str::to_string),
        });
    }
    Properties { items }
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
    fn reads_properties_in_order() {
        let found = parse(&project());
        let keys: Vec<&str> = found.items.iter().map(|p| p.key.as_str()).collect();
        assert_eq!(keys, ["schemecolor", "style", "bloom", "speed"]);
        assert_eq!(found.items[1].label, "Scheme color");
        assert_eq!(found.items[2].kind, Kind::Bool { default: true });
        assert_eq!(found.items[1].default_text(), "2");
        assert_eq!(found.items[3].kind, Kind::Slider { min: 0., max: 2., step: 0.25, default: 1. });
    }

    #[test]
    fn missing_properties_give_an_empty_list() {
        let found = parse(&serde_json::json!({ "title": "x" }));
        assert!(found.items.is_empty());
    }

    #[test]
    fn numbers_are_written_for_the_command_line() {
        assert_eq!(number_text(3.0), "3");
        assert_eq!(number_text(0.25), "0.25");
        assert_eq!(number_text(0.1 + 0.2), "0.3");
        assert_eq!(bool_text(true), "1");
    }

    #[test]
    fn colors_follow_the_renderer_scales() {
        assert_eq!(parse_color("1 0 0").unwrap().0, [1. / 255., 0., 0.]);
        assert_eq!(parse_color("255, 0, 0").unwrap().0, [1., 0., 0.]);
        assert_eq!(parse_color("#f00").unwrap().0, [1., 0., 0.]);
        assert_eq!(parse_color("0.5 0.5 0.5 1.0").unwrap().1, Some(1.));
        assert!(parse_color("#éé").is_none() && parse_color("red").is_none());
        assert_eq!(color_text([1., 0., 0.], None), "1.00000 0.00000 0.00000");
        assert_eq!(color_hex([1., 0., 0.]), 0xff0000);
    }

    #[test]
    fn layout_entries_labels_and_conditions() {
        let found = parse(&serde_json::json!({ "general": {
            "localization": { "en-us": { "ui_glow": "Glow <b>amount</b>" } },
            "properties": {
                "title": { "order": 0, "type": "text", "text": "<h4>Effects</h4>" },
                "bloom": { "order": 1, "type": "bool", "value": false },
                "glow":  { "order": 2, "type": "slider", "value": 1, "text": "ui_glow", "condition": "bloom.value == true" },
                "name":  { "order": 3, "type": "textinput", "value": "a < b" },
                "mode":  { "order": 4, "type": "combo", "value": 1.5, "options": [ { "label": "A", "value": 1.5 } ] }
            }
        } }));
        assert_eq!(found.items[0].heading.as_deref(), Some("Effects"));
        assert_eq!(found.items[1].label, "Glow amount");
        assert_eq!(found.items[3].default_text(), "1");
        assert!(!found.visible(&found.items[1], &BTreeMap::new()));
        assert!(found.visible(&found.items[1], &BTreeMap::from([("bloom".to_string(), "1".to_string())])));
        assert_eq!(strip_html("a < b"), "a < b");
    }
}
