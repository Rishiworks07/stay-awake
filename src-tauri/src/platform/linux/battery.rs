use std::fs;
use std::path::Path;

use crate::platform::BatteryProvider;
use crate::types::BatteryStatus;

pub struct LinuxBatteryProvider;

impl BatteryProvider for LinuxBatteryProvider {
    fn read_status(&self) -> BatteryStatus {
        read_power_supply_dir(Path::new("/sys/class/power_supply"))
    }
}

pub fn read_power_supply_dir(base: &Path) -> BatteryStatus {
    let entries = match fs::read_dir(base) {
        Ok(e) => e,
        Err(_) => return BatteryStatus::default(),
    };

    let mut ac_online = false;
    let mut saw_ac = false;
    let mut total_energy_now: f64 = 0.0;
    let mut total_energy_full: f64 = 0.0;
    let mut total_power_now: f64 = 0.0;
    let mut capacities: Vec<u8> = Vec::new();
    let mut charging = false;
    let mut discharging = false;
    let mut full = false;
    let mut has_battery = false;

    for entry in entries.flatten() {
        let path = entry.path();
        let supply_type = read_trimmed(&path.join("type")).unwrap_or_default();
        match supply_type.as_str() {
            "Mains" => {
                saw_ac = true;
                if read_trimmed(&path.join("online")).as_deref() == Some("1") {
                    ac_online = true;
                }
            }
            "Battery" => {
                // Skip peripheral device batteries (mice/keyboards) when scope is Device
                let scope = read_trimmed(&path.join("scope")).unwrap_or_default();
                if scope.eq_ignore_ascii_case("device") {
                    continue;
                }
                has_battery = true;
                if let Some(cap) = read_trimmed(&path.join("capacity"))
                    .and_then(|s| s.parse::<u8>().ok())
                {
                    capacities.push(cap.min(100));
                }
                match read_trimmed(&path.join("status")).as_deref() {
                    Some("Charging") => charging = true,
                    Some("Discharging") => discharging = true,
                    Some("Full") => full = true,
                    _ => {}
                }
                let energy_now = read_f64(&path.join("energy_now"))
                    .or_else(|| read_f64(&path.join("charge_now")));
                let energy_full = read_f64(&path.join("energy_full"))
                    .or_else(|| read_f64(&path.join("charge_full")));
                let power_now = read_f64(&path.join("power_now"))
                    .or_else(|| read_f64(&path.join("current_now")));
                if let (Some(n), Some(f)) = (energy_now, energy_full) {
                    if f > 0.0 {
                        total_energy_now += n;
                        total_energy_full += f;
                    }
                }
                if let Some(p) = power_now {
                    total_power_now += p.abs();
                }
            }
            _ => {}
        }
    }

    if !has_battery {
        return BatteryStatus {
            has_battery: false,
            percentage: None,
            charging: false,
            ac_connected: true,
            state_label: "AC Power".into(),
            time_remaining_minutes: None,
        };
    }

    let percentage = if total_energy_full > 0.0 {
        Some(((total_energy_now / total_energy_full) * 100.0).round().clamp(0.0, 100.0) as u8)
    } else if !capacities.is_empty() {
        let sum: u32 = capacities.iter().map(|&c| c as u32).sum();
        Some((sum / capacities.len() as u32) as u8)
    } else {
        None
    };

    let ac_connected = if saw_ac {
        ac_online
    } else {
        charging || full
    };

    let state_label = if charging {
        "Charging".to_string()
    } else if full && ac_connected {
        "Full · AC".to_string()
    } else if discharging {
        "On Battery".to_string()
    } else if ac_connected {
        "Plugged In".to_string()
    } else {
        "Battery".to_string()
    };

    let time_remaining_minutes = if total_power_now > 100.0 && total_energy_full > 0.0 {
        let hours = if discharging {
            total_energy_now / total_power_now
        } else if charging && total_energy_full > total_energy_now {
            (total_energy_full - total_energy_now) / total_power_now
        } else {
            0.0
        };
        if hours > 0.01 && hours < 48.0 {
            Some((hours * 60.0).round() as u32)
        } else {
            None
        }
    } else {
        None
    };

    BatteryStatus {
        has_battery,
        percentage,
        charging,
        ac_connected,
        state_label,
        time_remaining_minutes,
    }
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_f64(path: &Path) -> Option<f64> {
    read_trimmed(path)?.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_battery_and_ac_sysfs_layout() {
        let dir = std::env::temp_dir().join(format!("stay-awake-bat-{}", uuid::Uuid::new_v4()));
        let ac = dir.join("AC");
        let bat = dir.join("BAT0");
        fs::create_dir_all(&ac).unwrap();
        fs::create_dir_all(&bat).unwrap();
        fs::write(ac.join("type"), "Mains\n").unwrap();
        fs::write(ac.join("online"), "0\n").unwrap();
        fs::write(bat.join("type"), "Battery\n").unwrap();
        fs::write(bat.join("status"), "Discharging\n").unwrap();
        fs::write(bat.join("capacity"), "42\n").unwrap();
        fs::write(bat.join("energy_now"), "20000000\n").unwrap();
        fs::write(bat.join("energy_full"), "50000000\n").unwrap();
        fs::write(bat.join("power_now"), "10000000\n").unwrap();

        let status = read_power_supply_dir(&dir);
        assert!(status.has_battery);
        assert_eq!(status.percentage, Some(40));
        assert!(!status.charging);
        assert!(!status.ac_connected);
        assert_eq!(status.state_label, "On Battery");
        assert_eq!(status.time_remaining_minutes, Some(120));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn handles_desktop_without_battery() {
        let dir = std::env::temp_dir().join(format!("stay-awake-nobat-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let status = read_power_supply_dir(&dir);
        assert!(!status.has_battery);
        assert!(status.ac_connected);
        assert_eq!(status.state_label, "AC Power");
        let _ = fs::remove_dir_all(&dir);
    }
}
