//! Segoe Fluent Icons, drawn in the same foreground color as each action.
use muelle_shell::icons::IconImage;

pub enum MenuIcon {
    Image(IconImage),
    Symbol(char),
}

pub(crate) mod glyph {
    pub const ADD: char = '\u{E710}';
    pub const CLOSE: char = '\u{E711}';
    pub const SETTINGS: char = '\u{E713}';
    pub const PIN: char = '\u{E718}';
    pub const INFO: char = '\u{E946}';
    pub const DELETE: char = '\u{E74D}';
    pub const NEW_WINDOW: char = '\u{E78B}';
    pub const COLOR: char = '\u{E790}';
    pub const POWER: char = '\u{E7E8}';
    pub const SLEEP: char = '\u{F4BD}';
    pub const FOLDER: char = '\u{E838}';
    pub const ADMIN: char = '\u{E7EF}';
    pub const NEW_FOLDER: char = '\u{E8F4}';
    pub const UNPIN: char = '\u{E77A}';
    pub const OPEN: char = '\u{E8A7}';
    pub const STOP: char = '\u{E71A}';
    pub const TASKS: char = '\u{E7C4}';
    pub const DOCK: char = '\u{E90E}';
    pub const REFRESH: char = '\u{E72C}';
}
