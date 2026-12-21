use serde::{Deserialize, Serialize};

/// Where a game comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Steam,
    Epic,
    Gog,
    Xbox,
    /// Added by the user.
    Custom,
}

impl Source {
    /// The stores Atelier looks through. Xbox comes in Phase 5.
    pub const SCANNED: [Source; 3] = [Source::Steam, Source::Epic, Source::Gog];

    pub fn as_str(self) -> &'static str {
        match self {
            Source::Steam => "steam",
            Source::Epic => "epic",
            Source::Gog => "gog",
            Source::Xbox => "xbox",
            Source::Custom => "custom",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Source::Steam,
            Source::Epic,
            Source::Gog,
            Source::Xbox,
            Source::Custom,
        ]
        .into_iter()
        .find(|source| source.as_str() == value)
    }

    pub fn name(self) -> &'static str {
        match self {
            Source::Steam => "Steam",
            Source::Epic => "Epic Games",
            Source::Gog => "GOG",
            Source::Xbox => "Xbox",
            Source::Custom => "Added by you",
        }
    }
}
