// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Shared helpers for the Redmi G 2021 Linux control panel and indicator.

pub mod modes;
pub mod telemetry;

pub use modes::{Mode, DEFAULT_COLOR};
pub use telemetry::{
    load_driver, read_cpu_freq_mhz, read_cpu_temp_c, read_fan_rpm, read_gpu, read_mem_usage_pct,
    read_mode, read_profile, set_profile,
};
