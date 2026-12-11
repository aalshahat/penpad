//! Windows pen input.
//!
//! Upstream Weylus simulates a mouse on Windows, so drawing applications only ever see a mouse:
//! no pressure, no tilt, no eraser. This module injects *pen* pointer input through
//! `InjectSyntheticPointerInput` (user32.dll, Windows 10 1809 and later) instead, so applications
//! that read Windows Ink receive a real stylus.
//!
//! Pointer events the browser reports as `pen` take this path. Touch and mouse pointers keep using
//! the original autopilot mouse code, and everything falls back to the mouse path when the
//! synthetic pointer device cannot be created.
//!
//! This code has not yet been verified on real hardware.

use std::ffi::c_void;

use autopilot::geometry::Size;
use autopilot::screen::size as screen_size;
use tracing::warn;

use crate::capturable::Capturable;
use crate::input::autopilot_device::AutoPilotDevice;
use crate::input::device::{InputDevice, InputDeviceType};
use crate::protocol::{
    Button, KeyboardEvent, PointerEvent, PointerEventType, PointerType, WheelEvent,
};

/// POINTER_INPUT_TYPE for a pen.
const PT_PEN: u32 = 3;

const POINTER_FLAG_INRANGE: u32 = 0x0000_0002;
const POINTER_FLAG_INCONTACT: u32 = 0x0000_0004;
const POINTER_FLAG_FIRSTBUTTON: u32 = 0x0000_0010;
const POINTER_FLAG_SECONDBUTTON: u32 = 0x0000_0020;
const POINTER_FLAG_PRIMARY: u32 = 0x0000_2000;
const POINTER_FLAG_CONFIDENCE: u32 = 0x0000_4000;
const POINTER_FLAG_CANCELED: u32 = 0x0000_8000;
const POINTER_FLAG_DOWN: u32 = 0x0001_0000;
const POINTER_FLAG_UPDATE: u32 = 0x0002_0000;
const POINTER_FLAG_UP: u32 = 0x0004_0000;

const PEN_FLAG_ERASER: u32 = 0x0000_0001;
const PEN_FLAG_INVERTED: u32 = 0x0000_0002;

const PEN_MASK_PRESSURE: u32 = 0x0000_0001;
const PEN_MASK_TILT_X: u32 = 0x0000_0004;
const PEN_MASK_TILT_Y: u32 = 0x0000_0008;

/// POINTER_FEEDBACK_DEFAULT: show the default pen feedback, if any.
const POINTER_FEEDBACK_DEFAULT: u32 = 1;

/// Highest pressure value the pen pointer API accepts.
const PRESSURE_MAX: f64 = 1024.0;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct PointerInfo {
    pointer_type: u32,
    pointer_id: u32,
    frame_id: u32,
    pointer_flags: u32,
    source_device: *mut c_void,
    hwnd_target: *mut c_void,
    pt_pixel_location: Point,
    pt_himetric_location: Point,
    pt_pixel_location_raw: Point,
    pt_himetric_location_raw: Point,
    dw_time: u32,
    history_count: u32,
    input_state: i32,
    dw_key_states: u32,
    performance_count: u64,
    button_change_type: u32,
}

#[repr(C)]
struct PenInfo {
    pointer_info: PointerInfo,
    pen_flags: u32,
    pen_mask: u32,
    pressure: u32,
    rotation: u32,
    tilt_x: i32,
    tilt_y: i32,
}

#[repr(C)]
struct PointerTypeInfo {
    pointer_type: u32,
    pen_info: PenInfo,
}

#[link(name = "user32")]
extern "system" {
    fn CreateSyntheticPointerDevice(pointer_type: u32, max_count: u32, mode: u32) -> *mut c_void;
    fn InjectSyntheticPointerInput(
        device: *mut c_void,
        pointer_info: *const PointerTypeInfo,
        count: u32,
    ) -> i32;
    fn DestroySyntheticPointerDevice(device: *mut c_void);
}

struct PenInjector {
    device: *mut c_void,
    pointer_id: u32,
    frame_id: u32,
}

impl PenInjector {
    fn new() -> Option<Self> {
        let device = unsafe { CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_DEFAULT) };
        if device.is_null() {
            None
        } else {
            Some(Self {
                device,
                pointer_id: 1,
                frame_id: 0,
            })
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn inject(
        &mut self,
        flags: u32,
        pen_flags: u32,
        x: i32,
        y: i32,
        pressure: u32,
        tilt_x: i32,
        tilt_y: i32,
    ) -> bool {
        self.frame_id = self.frame_id.wrapping_add(1);
        let info = PointerTypeInfo {
            pointer_type: PT_PEN,
            pen_info: PenInfo {
                pointer_info: PointerInfo {
                    pointer_type: PT_PEN,
                    pointer_id: self.pointer_id,
                    frame_id: self.frame_id,
                    pointer_flags: flags,
                    source_device: std::ptr::null_mut(),
                    hwnd_target: std::ptr::null_mut(),
                    pt_pixel_location: Point { x, y },
                    pt_himetric_location: Point { x: 0, y: 0 },
                    pt_pixel_location_raw: Point { x, y },
                    pt_himetric_location_raw: Point { x: 0, y: 0 },
                    dw_time: 0,
                    history_count: 0,
                    input_state: 0,
                    dw_key_states: 0,
                    performance_count: 0,
                    button_change_type: 0,
                },
                pen_flags,
                pen_mask: PEN_MASK_PRESSURE | PEN_MASK_TILT_X | PEN_MASK_TILT_Y,
                pressure,
                rotation: 0,
                tilt_x,
                tilt_y,
            },
        };
        unsafe { InjectSyntheticPointerInput(self.device, &info, 1) != 0 }
    }
}

impl Drop for PenInjector {
    fn drop(&mut self) {
        unsafe { DestroySyntheticPointerDevice(self.device) }
    }
}

/// Input device that sends pen pointers through the Windows pointer injection API and keeps the
/// upstream mouse behaviour for everything else.
pub struct WindowsPenDevice {
    capturable: Box<dyn Capturable>,
    mouse: AutoPilotDevice,
    pen: Option<PenInjector>,
    pen_down: bool,
}

impl WindowsPenDevice {
    pub fn new(capturable: Box<dyn Capturable>) -> Self {
        let pen = PenInjector::new();
        if pen.is_none() {
            warn!(
                "Could not create a synthetic pen device, pressure and tilt are unavailable and \
                 pen input falls back to the mouse."
            );
        }
        Self {
            mouse: AutoPilotDevice::new(capturable.clone()),
            capturable,
            pen,
            pen_down: false,
        }
    }

    /// Map the normalized client coordinates of the captured area to absolute screen pixels.
    fn screen_coords(&self, event: &PointerEvent) -> Option<(i32, i32)> {
        let geometry = match self.capturable.geometry_relative() {
            Ok(geometry) => geometry,
            Err(err) => {
                warn!("Failed to get window geometry, sending no input ({})", err);
                return None;
            }
        };
        let (x_rel, y_rel, width_rel, height_rel) = geometry;
        let Size { width, height } = screen_size();
        let x = (event.x * width_rel + x_rel) * width;
        let y = (event.y * height_rel + y_rel) * height;
        Some((x.round() as i32, y.round() as i32))
    }

    fn send_pen_event(&mut self, event: &PointerEvent) {
        if let Err(err) = self.capturable.before_input() {
            warn!("Failed to activate window, sending no input ({})", err);
            return;
        }
        let (x, y) = match self.screen_coords(event) {
            Some(coords) => coords,
            None => return,
        };

        let mut pen_flags = 0u32;
        if event.buttons.contains(Button::ERASER) {
            pen_flags |= PEN_FLAG_ERASER | PEN_FLAG_INVERTED;
        }

        let flags = match event.event_type {
            PointerEventType::DOWN => {
                self.pen_down = true;
                POINTER_FLAG_DOWN
                    | POINTER_FLAG_INRANGE
                    | POINTER_FLAG_INCONTACT
                    | POINTER_FLAG_FIRSTBUTTON
                    | POINTER_FLAG_PRIMARY
                    | POINTER_FLAG_CONFIDENCE
            }
            PointerEventType::MOVE => {
                if self.pen_down {
                    POINTER_FLAG_UPDATE
                        | POINTER_FLAG_INRANGE
                        | POINTER_FLAG_INCONTACT
                        | POINTER_FLAG_FIRSTBUTTON
                        | POINTER_FLAG_PRIMARY
                } else {
                    // hovering above the surface
                    POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE
                }
            }
            PointerEventType::UP => {
                self.pen_down = false;
                POINTER_FLAG_UP | POINTER_FLAG_INRANGE
            }
            PointerEventType::CANCEL => {
                self.pen_down = false;
                POINTER_FLAG_UP | POINTER_FLAG_INRANGE | POINTER_FLAG_CANCELED
            }
        };
        let flags = if event.buttons.contains(Button::SECONDARY) {
            flags | POINTER_FLAG_SECONDBUTTON
        } else {
            flags
        };

        let pressure = (event.pressure.clamp(0.0, 1.0) * PRESSURE_MAX).round() as u32;
        let tilt_x = event.tilt_x.clamp(-90, 90);
        let tilt_y = event.tilt_y.clamp(-90, 90);

        let injected = match self.pen.as_mut() {
            Some(pen) => pen.inject(flags, pen_flags, x, y, pressure, tilt_x, tilt_y),
            None => false,
        };
        if !injected {
            warn!("Injecting synthetic pen input failed");
        }
    }
}

impl InputDevice for WindowsPenDevice {
    fn send_wheel_event(&mut self, event: &WheelEvent) {
        self.mouse.send_wheel_event(event)
    }

    fn send_pointer_event(&mut self, event: &PointerEvent) {
        if !event.is_primary {
            return;
        }
        let is_pen = match event.pointer_type {
            PointerType::Pen => true,
            _ => false,
        };
        if is_pen && self.pen.is_some() {
            self.send_pen_event(event);
        } else {
            self.mouse.send_pointer_event(event);
        }
    }

    fn send_keyboard_event(&mut self, event: &KeyboardEvent) {
        self.mouse.send_keyboard_event(event)
    }

    fn set_capturable(&mut self, capturable: Box<dyn Capturable>) {
        self.mouse.set_capturable(capturable.clone());
        self.capturable = capturable;
    }

    fn device_type(&self) -> InputDeviceType {
        InputDeviceType::WindowsPenDevice
    }
}
