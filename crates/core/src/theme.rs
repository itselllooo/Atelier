use serde::{Deserialize, Serialize};

/// The theme the user picked. `System` follows the Windows setting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
            Theme::System => "system",
        }
    }

    /// Reads a stored value. Anything unknown falls back to the default theme.
    pub fn from_stored(value: &str) -> Self {
        match value {
            "light" => Theme::Light,
            "system" => Theme::System,
            _ => Theme::Dark,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Theme;

    #[test]
    fn stored_values_round_trip() {
        for theme in [Theme::Dark, Theme::Light, Theme::System] {
            assert_eq!(Theme::from_stored(theme.as_str()), theme);
        }
    }

    #[test]
    fn unknown_values_fall_back_to_dark() {
        assert_eq!(Theme::from_stored("sepia"), Theme::Dark);
        assert_eq!(Theme::from_stored(""), Theme::Dark);
    }
}
