//! Listing order and time window.

use serde::{Deserialize, Serialize};

/// Listing sort order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Hot,
    New,
    Top,
    Rising,
    Controversial,
}

impl Sort {
    const ALL: [Self; 5] = [
        Self::Hot,
        Self::New,
        Self::Top,
        Self::Rising,
        Self::Controversial,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hot => "hot",
            Self::New => "new",
            Self::Top => "top",
            Self::Rising => "rising",
            Self::Controversial => "controversial",
        }
    }

    /// Case-insensitive lookup by name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|sort| sort.as_str().eq_ignore_ascii_case(name))
    }

    /// Only `top` and `controversial` accept a time window.
    pub fn uses_time(self) -> bool {
        matches!(self, Self::Top | Self::Controversial)
    }
}

/// Time window for [`Sort::Top`] and [`Sort::Controversial`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum TimeFilter {
    Hour,
    Day,
    Week,
    Month,
    Year,
    #[default]
    All,
}

impl TimeFilter {
    const ALL: [Self; 6] = [
        Self::Hour,
        Self::Day,
        Self::Week,
        Self::Month,
        Self::Year,
        Self::All,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
            Self::All => "all",
        }
    }

    /// Case-insensitive lookup by name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|time| time.as_str().eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_and_time_names_round_trip() {
        assert_eq!(Sort::from_name("TOP"), Some(Sort::Top));
        assert_eq!(Sort::from_name("best"), None);
        assert_eq!(TimeFilter::from_name("week"), Some(TimeFilter::Week));
        assert!(Sort::Controversial.uses_time() && !Sort::Hot.uses_time());
    }
}
