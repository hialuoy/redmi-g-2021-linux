// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! The three EC/platform-profile modes used by this Redmi G 2021 board.

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Performance,
    Balanced,
    LowPower,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Performance, Mode::Balanced, Mode::LowPower];

    /// Value stored in `/sys/firmware/acpi/platform_profile`.
    pub const fn profile(self) -> &'static str {
        match self {
            Mode::Performance => "performance",
            Mode::Balanced => "balanced",
            Mode::LowPower => "low-power",
        }
    }

    pub fn from_profile(profile: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|mode| mode.profile() == profile)
    }

    pub fn from_slug(slug: &str) -> Option<Mode> {
        Mode::from_profile(slug)
    }

    pub const fn title(self) -> &'static str {
        match self {
            Mode::Performance => "极速模式",
            Mode::Balanced => "均衡模式",
            Mode::LowPower => "节能模式",
        }
    }

    pub const fn short(self) -> &'static str {
        match self {
            Mode::Performance => "极速",
            Mode::Balanced => "均衡",
            Mode::LowPower => "节能",
        }
    }

    pub const fn icon_name(self) -> &'static str {
        match self {
            Mode::Performance => "power-profile-performance-symbolic",
            Mode::Balanced => "power-profile-balanced-symbolic",
            Mode::LowPower => "power-profile-power-saver-symbolic",
        }
    }

    pub const fn hero_class(self) -> &'static str {
        match self {
            Mode::Performance => "hero-performance",
            Mode::Balanced => "hero-balanced",
            Mode::LowPower => "hero-low-power",
        }
    }

    pub const fn root_class(self) -> &'static str {
        match self {
            Mode::Performance => "root-performance",
            Mode::Balanced => "root-balanced",
            Mode::LowPower => "root-low-power",
        }
    }

    pub const fn button_class(self) -> &'static str {
        match self {
            Mode::Performance => "mode-performance",
            Mode::Balanced => "mode-balanced",
            Mode::LowPower => "mode-low-power",
        }
    }

    /// PPD profile name, used by `powerprofilesctl set`.
    pub const fn ppd_profile(self) -> &'static str {
        match self {
            Mode::Performance => "performance",
            Mode::Balanced => "balanced",
            Mode::LowPower => "power-saver",
        }
    }

    /// RGB color used by the charts and the animated background.
    pub const fn color(self) -> (f64, f64, f64) {
        match self {
            Mode::Performance => (1.0, 0.416, 0.239),
            Mode::Balanced => (0.094, 0.878, 1.0),
            Mode::LowPower => (0.184, 0.902, 0.659),
        }
    }

    /// Dark base color of the animated background.
    pub const fn base_color(self) -> (f64, f64, f64) {
        match self {
            Mode::Performance => (0.102, 0.051, 0.035),
            Mode::Balanced => (0.024, 0.075, 0.110),
            Mode::LowPower => (0.027, 0.082, 0.059),
        }
    }

    /// Underlying mode name used by the embedded PNG icons.
    pub const fn asset_name(self) -> &'static str {
        match self {
            Mode::Performance => "performance",
            Mode::Balanced => "balanced",
            Mode::LowPower => "low-power",
        }
    }
}

pub const DEFAULT_COLOR: (f64, f64, f64) = (0.094, 0.878, 1.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_round_trip() {
        for mode in Mode::ALL {
            assert_eq!(Mode::from_profile(mode.profile()), Some(mode));
        }
        assert_eq!(Mode::from_profile("balanced-performance"), None);
    }

    #[test]
    fn ppd_names_are_stable() {
        assert_eq!(Mode::Performance.ppd_profile(), "performance");
        assert_eq!(Mode::Balanced.ppd_profile(), "balanced");
        assert_eq!(Mode::LowPower.ppd_profile(), "power-saver");
    }
}
