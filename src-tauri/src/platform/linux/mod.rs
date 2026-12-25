use super::PlatformServices;

pub mod battery;
pub mod mouse;
pub mod power;
pub mod shortcuts;

pub fn environment_info() -> (String, String, String) {
    let session_type = std::env::var("XDG_SESSION_TYPE")
        .ok()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| {
            if std::env::var("WAYLAND_DISPLAY").is_ok() {
                "wayland".to_string()
            } else if std::env::var("DISPLAY").is_ok() {
                "x11".to_string()
            } else {
                "unknown".to_string()
            }
        });

    let desktop = std::env::var("XDG_CURRENT_DESKTOP")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown Desktop".to_string());

    ("linux".to_string(), session_type, desktop)
}

pub fn is_wayland_session() -> bool {
    let (_, display_server, _) = environment_info();
    display_server == "wayland"
}

pub fn is_x11_session() -> bool {
    let (_, display_server, _) = environment_info();
    display_server == "x11" && std::env::var("DISPLAY").is_ok()
}

pub fn create_services() -> PlatformServices {
    PlatformServices {
        power: Box::new(power::LinuxPowerManager::new()),
        mouse: Box::new(mouse::LinuxMouseManager::new()),
        battery: Box::new(battery::LinuxBatteryProvider),
    }
}
