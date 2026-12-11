pub mod device;
pub mod autopilot_device;

#[cfg(target_os = "windows")]
pub mod windows_pen;

#[cfg(target_os = "linux")]
#[allow(dead_code)]
pub mod uinput_keys;
#[cfg(target_os = "linux")]
pub mod uinput_device;

/// Create the input device used on platforms without uinput support.
#[cfg(not(target_os = "linux"))]
pub fn default_device(
    capturable: Box<dyn crate::capturable::Capturable>,
) -> Box<dyn device::InputDevice> {
    #[cfg(target_os = "windows")]
    {
        Box::new(windows_pen::WindowsPenDevice::new(capturable))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Box::new(autopilot_device::AutoPilotDevice::new(capturable))
    }
}
