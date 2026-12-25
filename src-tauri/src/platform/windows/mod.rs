use super::PlatformServices;

pub mod battery;
pub mod mouse;
pub mod power;
pub mod shortcuts;

pub fn environment_info() -> (String, String, String) {
    ("windows".to_string(), "win32".to_string(), "Windows Desktop".to_string())
}

pub fn create_services() -> PlatformServices {
    PlatformServices {
        power: Box::new(power::WindowsPowerManager::new()),
        mouse: Box::new(mouse::WindowsMouseManager),
        battery: Box::new(battery::WindowsBatteryProvider),
    }
}
