//! Keyboard settings the official driver offers for this model. See PROTOCOL.md.

/// A setting, numbered by its offset in the settings region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Setting {
    Sleep = 3,
    Response = 4,
}

impl Setting {
    pub fn offset(self) -> usize {
        self as usize
    }

    pub fn parse_value(self, text: &str) -> Result<u8, String> {
        match (self, text, text.parse()) {
            (Self::Sleep, "off", _) => Ok(0),
            (Self::Sleep, _, Ok(minutes @ 1..=30)) => Ok(minutes),
            (Self::Response, _, Ok(level @ 1..=5)) => Ok(level),
            (Self::Sleep, ..) => Err(format!("sleep must be 1 to 30 minutes, or off, not {text}")),
            (Self::Response, ..) => Err(format!("response must be 1 to 5, not {text}")),
        }
    }

    pub fn describe(self, value: u8) -> String {
        match (self, value) {
            (Self::Sleep, 0) => "off".into(),
            (Self::Sleep, 1) => "1 minute".into(),
            (Self::Sleep, minutes) => format!("{minutes} minutes"),
            (Self::Response, level) => format!("level {level}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_the_values_the_driver_offers() {
        let accepted = |setting: Setting| {
            (0..=255)
                .filter(|n: &u8| setting.parse_value(&n.to_string()).is_ok())
                .collect::<Vec<_>>()
        };
        assert_eq!(accepted(Setting::Sleep), (1..=30).collect::<Vec<_>>());
        assert_eq!(accepted(Setting::Response), (1..=5).collect::<Vec<_>>());
        assert_eq!(Setting::Sleep.parse_value("off"), Ok(0));
        for bad in ["", "-1", "256", "1.5", "5min", "OFF"] {
            assert!(Setting::Sleep.parse_value(bad).is_err(), "{bad}");
        }
        assert!(Setting::Response.parse_value("off").is_err());
    }
}
