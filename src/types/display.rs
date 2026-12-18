/// A monitor, in desktop coordinates.
#[derive(Clone)]
pub struct Display {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
}
