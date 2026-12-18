//! Finds the connected monitors by asking `wlr-randr` (Wayland), then `xrandr`.

use std::process::Command;

use serde_json::Value;

use crate::types::Display;

/// Returns the monitors and whether they were really detected.
/// When detection fails, one placeholder monitor is returned (never an empty list).
pub fn detect() -> (Vec<Display>, bool) {
    match wlr_randr().or_else(xrandr).filter(|found| !found.is_empty()) {
        Some(found) => (found, true),
        None => (
            vec![Display { name: "DP-1".into(), width: 1920, height: 1080, x: 0, y: 0, primary: true }],
            false,
        ),
    }
}

fn run(command: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(command).args(args).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn wlr_randr() -> Option<Vec<Display>> {
    let json: Value = serde_json::from_str(&run("wlr-randr", &["--json"])?).ok()?;
    let found: Vec<Display> = json
        .as_array()?
        .iter()
        .filter(|output| output["enabled"].as_bool().unwrap_or(true))
        .enumerate()
        .filter_map(|(i, output)| {
            let mode = output["modes"]
                .as_array()?
                .iter()
                .find(|mode| mode["current"].as_bool() == Some(true))?;
            Some(Display {
                name: output["name"].as_str()?.to_string(),
                width: mode["width"].as_u64()? as u32,
                height: mode["height"].as_u64()? as u32,
                x: output["position"]["x"].as_i64().unwrap_or(0) as i32,
                y: output["position"]["y"].as_i64().unwrap_or(0) as i32,
                primary: i == 0,
            })
        })
        .collect();
    Some(found)
}

fn xrandr() -> Option<Vec<Display>> {
    let text = run("xrandr", &["--query"])?;
    let found: Vec<Display> = text
        .lines()
        .filter(|line| line.contains(" connected"))
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?.to_string();
            let rest: Vec<&str> = words.skip(1).collect();
            // Geometry looks like 1920x1080+0+0
            let geometry = rest.iter().find(|w| w.contains('x') && w.contains('+'))?;
            let (size, position) = geometry.split_once('+')?;
            let (width, height) = size.split_once('x')?;
            let (x, y) = position.split_once('+')?;
            Some(Display {
                name,
                width: width.parse().ok()?,
                height: height.parse().ok()?,
                x: x.parse().ok()?,
                y: y.parse().ok()?,
                primary: rest.first() == Some(&"primary"),
            })
        })
        .collect();
    Some(found)
}
