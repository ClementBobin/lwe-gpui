//! Where a key sits, from the name OpenRGB gives its LED ("Key: A"). ANSI layout.

pub const ROWS: [&str; 6] = [
    "Escape,F1,F2,F3,F4,F5,F6,F7,F8,F9,F10,F11,F12,Print Screen,Scroll Lock,Pause/Break",
    "`,1,2,3,4,5,6,7,8,9,0,-,=,Backspace,Insert,Home,Page Up,Num Lock,Number Pad /,Number Pad *,Number Pad -",
    "Tab,Q,W,E,R,T,Y,U,I,O,P,[,],\\ (ANSI),Delete,End,Page Down,Number Pad 7,Number Pad 8,Number Pad 9,Number Pad +",
    "Caps Lock,A,S,D,F,G,H,J,K,L,;,',Enter,Number Pad 4,Number Pad 5,Number Pad 6",
    "Left Shift,Z,X,C,V,B,N,M,,,.,/,Right Shift,Up Arrow,Number Pad 1,Number Pad 2,Number Pad 3,Number Pad Enter",
    "Left Control,Left Windows,Left Alt,Space,Right Alt,Right Fn,Menu,Right Control,Left Arrow,Down Arrow,Right Arrow,Number Pad 0,Number Pad .",
];

pub fn short_name(led: &str) -> &str {
    led.strip_prefix("Key: ").unwrap_or(led)
}

/// Position from 0 to 1 (left to right, top to bottom).
pub fn position(led: &str) -> Option<(f32, f32)> {
    let name = short_name(led);
    ROWS.iter().enumerate().find_map(|(y, row)| {
        // The comma key would be lost by splitting.
        let keys: Vec<&str> = row.split(',').collect();
        let at = if name == "," { (y == 4).then_some(8)? } else { keys.iter().position(|k| !k.is_empty() && *k == name)? };
        Some(((at as f32 + 0.5) / keys.len() as f32, (y as f32 + 0.5) / ROWS.len() as f32))
    })
}
