use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::platform::BatteryProvider;
use crate::types::BatteryStatus;

const BATTERY_FLAG_CHARGING: u8 = 8;
const BATTERY_FLAG_NO_BATTERY: u8 = 128;

pub struct WindowsBatteryProvider;

impl BatteryProvider for WindowsBatteryProvider {
    fn read_status(&self) -> BatteryStatus {
        let mut status = SYSTEM_POWER_STATUS {
            ACLineStatus: 255,
            BatteryFlag: 255,
            BatteryLifePercent: 255,
            SystemStatusFlag: 0,
            BatteryLifeTime: u32::MAX,
            BatteryFullLifeTime: u32::MAX,
        };

        let ok = unsafe { GetSystemPowerStatus(&mut status) };
        if ok == 0 {
            return BatteryStatus::default();
        }

        parse_windows_power_status(&status)
    }
}

fn parse_windows_power_status(status: &SYSTEM_POWER_STATUS) -> BatteryStatus {
    let has_battery = status.BatteryFlag != 255 && (status.BatteryFlag & BATTERY_FLAG_NO_BATTERY) == 0;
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

    let ac_connected = status.ACLineStatus == 1;
    let charging = (status.BatteryFlag & BATTERY_FLAG_CHARGING) != 0;
    let percentage = if status.BatteryLifePercent <= 100 {
        Some(status.BatteryLifePercent)
    } else {
        None
    };

    let state_label = if charging {
        "Charging".to_string()
    } else if ac_connected && percentage == Some(100) {
        "Full · AC".to_string()
    } else if ac_connected {
        "Plugged In".to_string()
    } else {
        "On Battery".to_string()
    };

    let time_remaining_minutes = if !ac_connected && status.BatteryLifeTime != u32::MAX {
        Some((status.BatteryLifeTime + 59) / 60)
    } else {
        None
    };

    BatteryStatus {
        has_battery: true,
        percentage,
        charging,
        ac_connected,
        state_label,
        time_remaining_minutes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_discharging_charging_and_no_battery() {
        let discharging = SYSTEM_POWER_STATUS {
            ACLineStatus: 0,
            BatteryFlag: 1,
            BatteryLifePercent: 48,
            SystemStatusFlag: 0,
            BatteryLifeTime: 5400,
            BatteryFullLifeTime: u32::MAX,
        };
        let b = parse_windows_power_status(&discharging);
        assert!(b.has_battery);
        assert!(!b.ac_connected);
        assert!(!b.charging);
        assert_eq!(b.percentage, Some(48));
        assert_eq!(b.state_label, "On Battery");
        assert_eq!(b.time_remaining_minutes, Some(90));

        let desktop = SYSTEM_POWER_STATUS {
            ACLineStatus: 1,
            BatteryFlag: BATTERY_FLAG_NO_BATTERY,
            BatteryLifePercent: 255,
            SystemStatusFlag: 0,
            BatteryLifeTime: u32::MAX,
            BatteryFullLifeTime: u32::MAX,
        };
        let d = parse_windows_power_status(&desktop);
        assert!(!d.has_battery);
        assert!(d.ac_connected);
        assert_eq!(d.state_label, "AC Power");
    }
}
