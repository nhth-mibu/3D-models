//! Built-in example scripts, like the playground's preset menu.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub name: &'static str,
    pub file_stem: &'static str,
    pub source: &'static str,
}

impl std::fmt::Display for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

macro_rules! preset {
    ($name:literal, $stem:literal) => {
        Preset {
            name: $name,
            file_stem: $stem,
            source: include_str!(concat!("../presets/", $stem, ".sculta")),
        }
    };
}

pub static ALL: [Preset; 7] = [
    preset!("Hinge", "hinge"),
    preset!("Bracket", "bracket"),
    preset!("Two-colour enclosure", "enclosure"),
    preset!("Milled plate", "milled-plate"),
    preset!("Flange", "flange"),
    preset!("Ledge spacer (Duo stand)", "ledge-spacer"),
    preset!("Adjustable stop (Duo stand)", "adjustable-stop"),
];
