// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Reads the EC mode, GPU/CPU telemetry and switches the platform profile.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::modes::Mode;

pub const PROFILE_FILE: &str = "/sys/firmware/acpi/platform_profile";
pub const HELPER_PACKAGE: &str = "/usr/libexec/redmi-g-2021/redmi-profile-helper";
pub const HELPER_LOCAL: &str = "/usr/local/libexec/redmi-profile-helper";
pub const MODPROBE: &str = "/usr/sbin/modprobe";

/// Return the raw string in `/sys/firmware/acpi/platform_profile`.
pub fn read_profile() -> Option<String> {
    fs::read_to_string(PROFILE_FILE)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// Return the known mode for the current platform profile.
pub fn read_mode() -> Option<Mode> {
    read_profile().as_deref().and_then(Mode::from_profile)
}

/// Numeric value from strings such as `"16.35 W"`, `"42"` or `"[N/A]"`.
fn num(value: &str) -> Option<f64> {
    value.split_whitespace().next()?.parse().ok()
}

fn value_after_colon(line: &str) -> Option<&str> {
    line.split_once(':').map(|(_, value)| value.trim())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerDetail {
    pub draw_w: Option<f64>,
    pub limit_w: Option<f64>,
    pub max_w: Option<f64>,
}

/// Parse the first GPU power block from `nvidia-smi -q -d POWER`.
fn parse_power_detail(text: &str) -> PowerDetail {
    let mut detail = PowerDetail::default();
    for line in text.lines() {
        let value = value_after_colon(line).and_then(num);
        if line.contains("Instantaneous Power Draw") && detail.draw_w.is_none() {
            detail.draw_w = value;
        } else if line.contains("Current Power Limit") && detail.limit_w.is_none() {
            detail.limit_w = value;
        } else if line.contains("Max Power Limit") && detail.max_w.is_none() {
            detail.max_w = value;
        }
    }
    detail
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GpuInfo {
    pub power_draw_w: Option<f64>,
    pub power_limit_w: Option<f64>,
    pub power_max_w: Option<f64>,
    pub temp_c: Option<f64>,
    pub sm_clock_mhz: Option<f64>,
    pub util_pct: Option<f64>,
    pub pstate: Option<String>,
    pub mem_used_mib: Option<f64>,
    pub mem_total_mib: Option<f64>,
}

/// Query the first GPU with `nvidia-smi`.
pub fn read_gpu() -> Option<GpuInfo> {
    let basic = Command::new("nvidia-smi")
        .args([
            "--query-gpu=power.draw,power.max_limit,temperature.gpu,clocks.sm,utilization.gpu,pstate,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;

    let detail = Command::new("nvidia-smi")
        .args(["-q", "-d", "POWER"])
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default();
    let detail = parse_power_detail(&detail);

    let basic = String::from_utf8_lossy(&basic.stdout);
    let first = basic.lines().find(|line| !line.trim().is_empty())?;
    let parts: Vec<&str> = first.split(',').map(str::trim).collect();
    if parts.len() < 8 {
        return None;
    }

    let info = GpuInfo {
        power_draw_w: detail.draw_w.or_else(|| num(parts[0])),
        power_limit_w: detail.limit_w,
        power_max_w: detail.max_w.or_else(|| num(parts[1])),
        temp_c: num(parts[2]),
        sm_clock_mhz: num(parts[3]),
        util_pct: num(parts[4]),
        pstate: Some(parts[5].to_owned()).filter(|value| !value.is_empty()),
        mem_used_mib: num(parts[6]),
        mem_total_mib: num(parts[7]),
    };
    Some(info)
}

/// Average CPU frequency in MHz from the cpufreq sysfs files.
pub fn read_cpu_freq_mhz() -> Option<f64> {
    let entries = fs::read_dir("/sys/devices/system/cpu").ok()?;
    let mut values = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("cpu") {
            continue;
        }
        let rest = &name[3..];
        if rest.is_empty() || !rest.chars().all(|ch| ch.is_ascii_digit()) {
            continue;
        }
        let path = entry.path().join("cpufreq").join("scaling_cur_freq");
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(khz) = text.trim().parse::<f64>() {
                values.push(khz / 1000.0);
            }
        }
    }
    if values.is_empty() {
        None
    } else {
        Some(values.iter().sum::<f64>() / values.len() as f64)
    }
}

fn hwmon_dirs() -> Vec<(String, std::path::PathBuf)> {
    let mut result = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = fs::read_to_string(path.join("name"))
                .map(|value| value.trim().to_owned())
                .unwrap_or_default();
            result.push((name, path));
        }
    }
    result
}

/// Package CPU temperature in Celsius from the k10temp/coretemp hwmon.
pub fn read_cpu_temp_c() -> Option<f64> {
    for (name, path) in hwmon_dirs() {
        if !matches!(name.as_str(), "k10temp" | "coretemp" | "zenpower") {
            continue;
        }
        if let Ok(text) = fs::read_to_string(path.join("temp1_input")) {
            if let Ok(milli) = text.trim().parse::<f64>() {
                return Some(milli / 1000.0);
            }
        }
    }
    None
}

/// First non-zero fan speed (RPM) exposed by any hwmon.
pub fn read_fan_rpm() -> Option<f64> {
    for (_name, path) in hwmon_dirs() {
        let Ok(entries) = fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let file_name = file_name.to_string_lossy();
            if !file_name.starts_with("fan") || !file_name.ends_with("_input") {
                continue;
            }
            if let Ok(text) = fs::read_to_string(entry.path()) {
                if let Ok(value) = text.trim().parse::<f64>() {
                    if value > 0.0 {
                        return Some(value);
                    }
                }
            }
        }
    }
    None
}

/// System memory usage as a percentage from `/proc/meminfo`.
pub fn read_mem_usage_pct() -> Option<f64> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = None;
    let mut available = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let Some(amount) = value
            .split_whitespace()
            .next()
            .and_then(|value| value.parse::<f64>().ok())
        else {
            continue;
        };
        match key {
            "MemTotal" => total = Some(amount),
            "MemAvailable" => available = Some(amount),
            _ => {}
        }
    }
    let total = total?;
    let available = available?;
    if total <= 0.0 {
        None
    } else {
        Some((total - available) / total * 100.0)
    }
}

#[derive(Debug, Default)]
pub struct CpuUsage {
    previous: Option<(u64, u64)>,
}

impl CpuUsage {
    pub fn new() -> Self {
        Self {
            previous: Self::read_stat(),
        }
    }

    fn read_stat() -> Option<(u64, u64)> {
        let text = fs::read_to_string("/proc/stat").ok()?;
        let line = text.lines().next()?;
        let mut parts = line.split_whitespace();
        if parts.next()? != "cpu" {
            return None;
        }
        let values: Vec<u64> = parts
            .filter_map(|value| value.parse::<u64>().ok())
            .collect();
        if values.len() < 4 {
            return None;
        }
        let idle = values[3] + values.get(4).copied().unwrap_or(0);
        Some((values.iter().sum(), idle))
    }

    pub fn sample(&mut self) -> Option<f64> {
        let current = Self::read_stat()?;
        let previous = self.previous.replace(current)?;
        let total_delta = current.0.checked_sub(previous.0)?;
        if total_delta == 0 {
            return None;
        }
        let idle_delta = current.1.saturating_sub(previous.1);
        let busy_delta = total_delta.saturating_sub(idle_delta);
        Some((busy_delta as f64 / total_delta as f64 * 100.0).clamp(0.0, 100.0))
    }
}

/// Set the EC mode through PPD, falling back to the narrow root helper.
pub fn set_profile(mode: Mode) -> Result<(), String> {
    let output = Command::new("powerprofilesctl")
        .args(["set", mode.ppd_profile()])
        .output()
        .map_err(|error| format!("无法执行 powerprofilesctl: {error}"))?;

    if !output.status.success() {
        return Err(output_error(&output));
    }

    for _ in 0..10 {
        if read_profile().as_deref() == Some(mode.profile()) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    let helper = if Path::new(HELPER_PACKAGE).exists() {
        HELPER_PACKAGE
    } else {
        HELPER_LOCAL
    };
    let output = Command::new("pkexec")
        .args([helper, "set", mode.profile()])
        .output()
        .map_err(|error| format!("无法执行 pkexec: {error}"))?;

    if !output.status.success() {
        return Err(output_error(&output));
    }
    if read_profile().as_deref() == Some(mode.profile()) {
        Ok(())
    } else {
        Err("平台模式没有切换到目标值".to_owned())
    }
}

fn output_error(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let message = if !stderr.trim().is_empty() {
        stderr.trim()
    } else if !stdout.trim().is_empty() {
        stdout.trim()
    } else {
        "未知错误"
    };
    message.lines().last().unwrap_or(message).to_owned()
}

/// Load the custom module (asks for administrator auth through pkexec).
pub fn load_driver() -> Result<(), String> {
    let output = Command::new("pkexec")
        .args([MODPROBE, "bitland_mifs_wmi"])
        .output()
        .map_err(|error| format!("无法执行 pkexec: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(output_error(&output))
    }
}

/// True if the required sysfs profile file exists.
pub fn profile_available() -> bool {
    Path::new(PROFILE_FILE).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_power_detail() {
        let text = r#"
    Power Readings
        Power Management                  : Supported
        Instantaneous Power Draw          : 16.35 W
        Average Power Draw                : N/A
        Current Power Limit               : 115.00 W
        Max Power Limit                   : 130.00 W
    Module Power Readings
        Instantaneous Power Draw          : N/A
"#;
        let detail = parse_power_detail(text);
        assert_eq!(detail.draw_w, Some(16.35));
        assert_eq!(detail.limit_w, Some(115.0));
        assert_eq!(detail.max_w, Some(130.0));
    }

    #[test]
    fn rejects_na() {
        assert_eq!(num("[N/A]"), None);
        assert_eq!(num("42 %"), Some(42.0));
    }
}
