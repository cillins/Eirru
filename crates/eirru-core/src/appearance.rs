//! A presentation choice, independent of scene validation, layout and sampling.
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    Pose,
    Minimal,
    Structure,
    #[default]
    Clay,
    /// A rigid, two-part blocking figure driven only by the actor transform.
    Director,
    /// Colour-coded articulated capsules and fists for physical interactions.
    Action,
}

impl Appearance {
    /// New projects, standalone references and the comparison viewer.
    pub const PRIMARY: Self = Self::Director;

    pub const ARTICULATED: [Self; 5] = [
        Self::Pose,
        Self::Minimal,
        Self::Structure,
        Self::Clay,
        Self::Action,
    ];
    /// Keep the original switcher shortcuts 1–5 stable.
    pub const ALL: [Self; 6] = [
        Self::Pose,
        Self::Minimal,
        Self::Structure,
        Self::Clay,
        Self::Director,
        Self::Action,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Pose => "pose",
            Self::Minimal => "minimal",
            Self::Structure => "structure",
            Self::Clay => "clay",
            Self::Director => "director",
            Self::Action => "action",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pose => "骨架",
            Self::Minimal => "极简剪影",
            Self::Structure => "简化体块",
            Self::Clay => "白模",
            Self::Director => "导演白模",
            Self::Action => "动作白模",
        }
    }
}

impl fmt::Display for Appearance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

impl FromStr for Appearance {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "pose" | "骨架" => Ok(Self::Pose),
            "minimal" | "极简" | "极简剪影" | "剪影" => Ok(Self::Minimal),
            "structure" | "简化体块" | "体块" => Ok(Self::Structure),
            "clay" | "原白模" | "白模" => Ok(Self::Clay),
            "director" | "导演白模" | "导演白模模式" => Ok(Self::Director),
            "action" | "动作白模" | "动作白模模式" => Ok(Self::Action),
            _ => Err("appearance must be pose, minimal, structure, clay, director or action"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_round_trips_without_changing_the_legacy_default() {
        assert_eq!(Appearance::default(), Appearance::Clay);
        for level in Appearance::ALL {
            assert_eq!(level.label().parse(), Ok(level));
            assert_eq!(level.key().parse(), Ok(level));
            assert_eq!(serde_json::to_value(level).unwrap(), level.key());
        }
        assert!("auto".parse::<Appearance>().is_err());
    }
}
