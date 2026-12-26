//! Reads gyroscope, accelerometer and touchpad data through SDL3.
//!
//! Bevy reads gamepads through gilrs, which has no motion sensors or touchpads. This
//! backend opens the same controllers with [SDL3](https://www.libsdl.org) to get only
//! those. Buttons, sticks and rumble stay with Bevy.
//!
//! Add [`Sdl3MotionPlugin`] next to [`ControllerPlugin`](crate::plugin::ControllerPlugin):
//!
//! ```rust,no_run
//! use bevy::prelude::*;
//! use bevy_archie::motion::Sdl3MotionPlugin;
//! use bevy_archie::prelude::*;
//!
//! App::new()
//!     .add_plugins((DefaultPlugins, ControllerPlugin::default()))
//!     .add_plugins(Sdl3MotionPlugin);
//! ```
//!
//! The `sdl3` Cargo feature links an installed SDL3. The `sdl3-static` feature builds it
//! from source instead, which needs `CMake` and a C compiler.
//!
//! # Linux permissions
//!
//! SDL reads the sensors from the controller's `/dev/hidraw*` device, which usually takes
//! a udev rule. Without access, SDL reports no sensors and no error; this backend logs a
//! warning for controllers that should have them.

use std::ffi::CStr;

use bevy::input::InputSystems;
use bevy::prelude::*;
#[allow(
    clippy::wildcard_imports,
    reason = "a list of the C bindings used helps nobody"
)]
use sdl3_sys::everything::*;

use crate::gyro::{AccelData, GyroData};
use crate::touchpad::TouchpadData;

/// Adds the SDL3 backend.
#[derive(Debug, Clone, Default)]
pub struct Sdl3MotionPlugin;

/// Settings for the SDL3 backend.
#[derive(Debug, Clone, Resource)]
pub struct Sdl3MotionConfig {
    /// Measure how far the gyro drifts while the controller lies still, and subtract it.
    ///
    /// A very slow, steady turn can be mistaken for drift.
    pub correct_drift: bool,
}

impl Default for Sdl3MotionConfig {
    fn default() -> Self {
        Self {
            correct_drift: true,
        }
    }
}

impl Plugin for Sdl3MotionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sdl3MotionConfig>();
        match Sdl3::new() {
            Ok(sdl) => {
                app.insert_non_send(sdl)
                    .add_systems(PreUpdate, poll_sdl3.after(InputSystems));
            }
            Err(error) => log::error!("SDL3 did not start, so there is no motion data: {error}"),
        }
    }
}

/// How often to look for new controllers (seconds).
const SCAN_INTERVAL: f32 = 1.0;

/// The last error SDL reported.
fn sdl_error() -> String {
    // SAFETY: SDL_GetError always returns a valid, NUL-terminated string.
    unsafe { CStr::from_ptr(SDL_GetError()) }
        .to_string_lossy()
        .into_owned()
}

/// The open SDL gamepads. SDL is only used from the thread that started it.
struct Sdl3 {
    devices: Vec<Device>,
    until_scan: f32,
}

impl Sdl3 {
    fn new() -> Result<Self, String> {
        // SAFETY: the hints are NUL-terminated strings, and these calls have no other
        // preconditions.
        unsafe {
            // Bevy, not SDL, has the window and handles signals
            SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1".as_ptr());
            SDL_SetHint(SDL_HINT_NO_SIGNAL_HANDLERS, c"1".as_ptr());
            if !SDL_InitSubSystem(SDL_INIT_GAMEPAD) {
                return Err(sdl_error());
            }
            // Nothing reads SDL's event queue, so do not let it fill up
            SDL_SetGamepadEventsEnabled(false);
            SDL_SetJoystickEventsEnabled(false);
        }
        Ok(Self {
            devices: Vec::new(),
            until_scan: 0.0,
        })
    }

    /// Open every gamepad that is not open yet.
    fn scan(&mut self) {
        let mut count = 0;
        // SAFETY: SDL returns null or an array of `count` IDs, which is freed below.
        unsafe {
            let ids = SDL_GetGamepads(&raw mut count);
            if ids.is_null() {
                return;
            }
            let length = usize::try_from(count).unwrap_or(0);
            for &id in std::slice::from_raw_parts(ids, length) {
                if self.devices.iter().any(|device| device.id == id) {
                    continue;
                }
                match Device::open(id) {
                    Ok(device) => self.devices.push(device),
                    Err(error) => log::warn!("SDL3 could not open a gamepad: {error}"),
                }
            }
            SDL_free(ids.cast());
        }
    }
}

impl Drop for Sdl3 {
    fn drop(&mut self) {
        self.devices.clear();
        // SAFETY: undoes the SDL_InitSubSystem call in `new`, after the gamepads closed.
        unsafe { SDL_QuitSubSystem(SDL_INIT_GAMEPAD) };
    }
}

/// An open SDL gamepad and the Bevy gamepad it was matched to.
struct Device {
    handle: *mut SDL_Gamepad,
    id: SDL_JoystickID,
    identity: Identity,
    entity: Option<Entity>,
    drift: Drift,
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: `handle` came from SDL_OpenGamepad and is closed only here.
        unsafe { SDL_CloseGamepad(self.handle) };
    }
}

impl Device {
    fn open(id: SDL_JoystickID) -> Result<Self, String> {
        // SAFETY: `handle` is checked for null before it is used.
        unsafe {
            let handle = SDL_OpenGamepad(id);
            if handle.is_null() {
                return Err(sdl_error());
            }
            let gyro = SDL_SetGamepadSensorEnabled(handle, SDL_SENSOR_GYRO, true);
            SDL_SetGamepadSensorEnabled(handle, SDL_SENSOR_ACCEL, true);
            let kind = SDL_GetGamepadType(handle);
            if !gyro
                && [
                    SDL_GAMEPAD_TYPE_PS4,
                    SDL_GAMEPAD_TYPE_PS5,
                    SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_PRO,
                ]
                .contains(&kind)
            {
                log::warn!(
                    "SDL3 finds no motion sensors on a controller that should have them. On \
                     Linux, allow access to its /dev/hidraw device with a udev rule."
                );
            }
            Ok(Self {
                handle,
                id,
                identity: Identity {
                    vendor: SDL_GetGamepadVendor(handle),
                    product: SDL_GetGamepadProduct(handle),
                },
                entity: None,
                drift: Drift::default(),
            })
        }
    }

    fn connected(&self) -> bool {
        // SAFETY: `handle` stays open for as long as `self` lives.
        unsafe { SDL_GamepadConnected(self.handle) }
    }

    /// The buttons held, with one bit for each entry of [`MATCH_BUTTONS`].
    fn buttons(&self) -> u32 {
        MATCH_BUTTONS
            .iter()
            .enumerate()
            // SAFETY: `handle` stays open for as long as `self` lives.
            .filter(|(_, (button, _))| unsafe { SDL_GetGamepadButton(self.handle, *button) })
            .fold(0, |mask, (bit, _)| mask | (1 << bit))
    }

    fn sensor(&self, sensor: SDL_SensorType) -> Option<Vec3> {
        let mut values = [0.0f32; 3];
        // SAFETY: `handle` is open and `values` has room for the three values asked for.
        let read = unsafe {
            SDL_GamepadSensorEnabled(self.handle, sensor)
                && SDL_GetGamepadSensorData(self.handle, sensor, values.as_mut_ptr(), 3)
        };
        read.then(|| Vec3::from_array(values))
    }

    fn update_touchpad(&self, touchpad: &mut TouchpadData) {
        // SAFETY: `handle` is open, the touchpad and finger indices are checked against
        // the counts SDL reports, and the out pointers are valid.
        unsafe {
            if SDL_GetNumGamepadTouchpads(self.handle) < 1 {
                return;
            }
            let fingers = SDL_GetNumGamepadTouchpadFingers(self.handle, 0).clamp(0, 2);
            for (index, finger) in (0..fingers).enumerate() {
                let (mut down, mut x, mut y, mut pressure) = (false, 0.0, 0.0, 0.0);
                if SDL_GetGamepadTouchpadFinger(
                    self.handle,
                    0,
                    finger,
                    &raw mut down,
                    &raw mut x,
                    &raw mut y,
                    &raw mut pressure,
                ) {
                    touchpad.set_finger(index, x, y, down);
                }
            }
            touchpad.button_pressed =
                SDL_GetGamepadButton(self.handle, SDL_GAMEPAD_BUTTON_TOUCHPAD);
        }
    }
}

/// Buttons compared to tell identical controllers apart.
const MATCH_BUTTONS: [(SDL_GamepadButton, GamepadButton); 15] = [
    (SDL_GAMEPAD_BUTTON_SOUTH, GamepadButton::South),
    (SDL_GAMEPAD_BUTTON_EAST, GamepadButton::East),
    (SDL_GAMEPAD_BUTTON_WEST, GamepadButton::West),
    (SDL_GAMEPAD_BUTTON_NORTH, GamepadButton::North),
    (SDL_GAMEPAD_BUTTON_BACK, GamepadButton::Select),
    (SDL_GAMEPAD_BUTTON_GUIDE, GamepadButton::Mode),
    (SDL_GAMEPAD_BUTTON_START, GamepadButton::Start),
    (SDL_GAMEPAD_BUTTON_LEFT_STICK, GamepadButton::LeftThumb),
    (SDL_GAMEPAD_BUTTON_RIGHT_STICK, GamepadButton::RightThumb),
    (SDL_GAMEPAD_BUTTON_LEFT_SHOULDER, GamepadButton::LeftTrigger),
    (
        SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER,
        GamepadButton::RightTrigger,
    ),
    (SDL_GAMEPAD_BUTTON_DPAD_UP, GamepadButton::DPadUp),
    (SDL_GAMEPAD_BUTTON_DPAD_DOWN, GamepadButton::DPadDown),
    (SDL_GAMEPAD_BUTTON_DPAD_LEFT, GamepadButton::DPadLeft),
    (SDL_GAMEPAD_BUTTON_DPAD_RIGHT, GamepadButton::DPadRight),
];

/// The USB IDs of a controller. Zero when unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity {
    vendor: u16,
    product: u16,
}

/// What matching needs to know about a controller, on either side.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    identity: Identity,
    buttons: u32,
}

/// Choose a Bevy gamepad for an SDL device.
///
/// `others` are the other SDL devices without one, and `pads` the Bevy gamepads without a
/// device. A device is matched when it and a gamepad are the only ones of their model, or
/// when they alone have the same buttons held.
fn choose<K: Copy>(device: Candidate, others: &[Candidate], pads: &[(K, Candidate)]) -> Option<K> {
    let same = |other: &Candidate| other.identity == device.identity;
    let models: Vec<_> = pads.iter().filter(|(_, pad)| same(pad)).collect();
    let rivals: Vec<_> = others.iter().filter(|other| same(other)).collect();

    if let ([(only, _)], []) = (models.as_slice(), rivals.as_slice()) {
        return Some(*only);
    }
    if device.buttons == 0 || rivals.iter().any(|other| other.buttons == device.buttons) {
        return None;
    }
    let mut alike = models
        .iter()
        .filter(|(_, pad)| pad.buttons == device.buttons);
    match (alike.next(), alike.next()) {
        (Some((pad, _)), None) => Some(*pad),
        _ => None,
    }
}

/// Fastest a controller that lies still can seem to turn (rad/s).
const STILL_SPEED: f32 = 0.08;

/// Largest change of acceleration between frames for a controller that lies still (m/s²).
const STILL_JITTER: f32 = 0.3;

/// How long a controller must lie still before drift is measured (seconds).
const STILL_TIME: f32 = 0.5;

/// How quickly the measured drift follows the gyro while still (seconds).
const DRIFT_TIME: f32 = 1.0;

/// The measured drift of one gyro.
#[derive(Debug, Clone, Copy, Default)]
struct Drift {
    bias: Vec3,
    last_accel: Vec3,
    still_for: f32,
}

impl Drift {
    /// Follow one frame and return the gyro reading without drift.
    fn correct(&mut self, gyro: Vec3, accel: Vec3, delta: f32) -> Vec3 {
        let still = gyro.length() < STILL_SPEED && accel.distance(self.last_accel) < STILL_JITTER;
        self.last_accel = accel;
        self.still_for = if still { self.still_for + delta } else { 0.0 };
        if self.still_for > STILL_TIME {
            self.bias += (gyro - self.bias) * (1.0 - (-delta / DRIFT_TIME).exp());
        }
        gyro - self.bias
    }
}

/// The buttons a Bevy gamepad holds, in the bit order of [`MATCH_BUTTONS`].
fn bevy_buttons(gamepad: &Gamepad) -> u32 {
    MATCH_BUTTONS
        .iter()
        .enumerate()
        .filter(|(_, (_, button))| gamepad.pressed(*button))
        .fold(0, |mask, (bit, _)| mask | (1 << bit))
}

/// Forget the sensor data of a gamepad whose device is gone.
fn clear_data(gyro: &mut GyroData, accel: &mut AccelData, touchpad: &mut TouchpadData) {
    *gyro = GyroData::default();
    *accel = AccelData::default();
    touchpad.set_finger(0, 0.0, 0.0, false);
    touchpad.set_finger(1, 0.0, 0.0, false);
    touchpad.button_pressed = false;
}

/// A Bevy gamepad and the sensor data it has so far.
type SensorPad = (
    Entity,
    &'static Gamepad,
    Option<&'static mut GyroData>,
    Option<&'static mut AccelData>,
    Option<&'static mut TouchpadData>,
);

/// Copy the sensor data of every SDL device to its Bevy gamepad.
fn poll_sdl3(
    mut sdl: NonSendMut<Sdl3>,
    config: Res<Sdl3MotionConfig>,
    time: Res<Time>,
    mut commands: Commands,
    mut gamepads: Query<SensorPad>,
    // Disconnected gamepads keep their entity, so their data has to be cleared
    mut disconnected: Query<(&mut GyroData, &mut AccelData, &mut TouchpadData), Without<Gamepad>>,
) {
    for (mut gyro, mut accel, mut touchpad) in &mut disconnected {
        if gyro.valid {
            clear_data(&mut gyro, &mut accel, &mut touchpad);
        }
    }

    let delta = time.delta_secs();
    // SAFETY: called on the thread that started SDL.
    unsafe { SDL_UpdateGamepads() };

    sdl.until_scan -= delta;
    if sdl.until_scan <= 0.0 {
        sdl.until_scan = SCAN_INTERVAL;
        sdl.scan();
    }

    sdl.devices.retain_mut(|device| {
        let connected = device.connected();
        if !connected
            && let Some(entity) = device.entity
            && let Ok((_, _, Some(mut gyro), Some(mut accel), Some(mut touchpad))) =
                gamepads.get_mut(entity)
        {
            clear_data(&mut gyro, &mut accel, &mut touchpad);
        }
        connected
    });

    // Match devices that have no gamepad yet
    for device in &mut sdl.devices {
        if device
            .entity
            .is_some_and(|entity| !gamepads.contains(entity))
        {
            device.entity = None;
        }
    }
    let candidates: Vec<_> = sdl
        .devices
        .iter()
        .map(|device| Candidate {
            identity: device.identity,
            buttons: device.buttons(),
        })
        .collect();
    for index in 0..sdl.devices.len() {
        let claimed: Vec<_> = sdl.devices.iter().filter_map(|d| d.entity).collect();
        let others: Vec<_> = sdl
            .devices
            .iter()
            .zip(&candidates)
            .enumerate()
            .filter(|(other, (d, _))| *other != index && d.entity.is_none())
            .map(|(_, (_, candidate))| *candidate)
            .collect();
        let pads: Vec<_> = gamepads
            .iter()
            .filter(|(entity, ..)| !claimed.contains(entity))
            .map(|(entity, gamepad, ..)| {
                let identity = Identity {
                    vendor: gamepad.vendor_id().unwrap_or(0),
                    product: gamepad.product_id().unwrap_or(0),
                };
                let buttons = bevy_buttons(gamepad);
                (entity, Candidate { identity, buttons })
            })
            .collect();
        if let (Some(device), Some(candidate)) = (sdl.devices.get_mut(index), candidates.get(index))
            && device.entity.is_none()
        {
            device.entity = choose(*candidate, &others, &pads);
        }
    }

    for device in &mut sdl.devices {
        let Some(entity) = device.entity else {
            continue;
        };
        let Ok((_, _, gyro, accel, touchpad)) = gamepads.get_mut(entity) else {
            continue;
        };
        let (Some(mut gyro), Some(mut accel), Some(mut touchpad)) = (gyro, accel, touchpad) else {
            // Filled from the next frame on
            commands.entity(entity).insert_if_new((
                GyroData::default(),
                AccelData::default(),
                TouchpadData::default(),
            ));
            continue;
        };

        if let (Some(turning), Some(acceleration)) = (
            device.sensor(SDL_SENSOR_GYRO),
            device.sensor(SDL_SENSOR_ACCEL),
        ) {
            let turning = if config.correct_drift {
                device.drift.correct(turning, acceleration, delta)
            } else {
                turning
            };
            gyro.set_raw(turning.x, turning.y, turning.z);
            accel.set_raw(acceleration.x, acceleration.y, acceleration.z);
        }
        device.update_touchpad(&mut touchpad);
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a panic is how a test fails")]
mod tests {
    use super::*;
    use bevy::input::InputPlugin;
    use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const PAD: Identity = Identity {
        vendor: 1,
        product: 2,
    };
    const OTHER: Identity = Identity {
        vendor: 1,
        product: 3,
    };

    fn holding(identity: Identity, buttons: u32) -> Candidate {
        Candidate { identity, buttons }
    }

    #[test]
    fn the_only_controller_of_a_model_is_matched_at_once() {
        let pads = [(1, holding(OTHER, 0)), (2, holding(PAD, 0))];
        assert_eq!(choose(holding(PAD, 0), &[], &pads), Some(2));
        assert_eq!(
            choose(holding(PAD, 0), &[holding(OTHER, 0)], &pads),
            Some(2)
        );
    }

    #[test]
    fn identical_controllers_are_told_apart_by_a_button() {
        let pads = [(1, holding(PAD, 0)), (2, holding(PAD, 0b10))];
        let others = [holding(PAD, 0)];
        assert_eq!(choose(holding(PAD, 0), &others, &pads), None);
        assert_eq!(choose(holding(PAD, 0b10), &others, &pads), Some(2));
    }

    #[test]
    fn identical_buttons_on_both_controllers_match_neither() {
        let pads = [(1, holding(PAD, 1)), (2, holding(PAD, 1))];
        assert_eq!(choose(holding(PAD, 1), &[holding(PAD, 1)], &pads), None);
    }

    #[test]
    fn a_second_device_waits_for_its_gamepad() {
        let pads = [(1, holding(PAD, 0))];
        assert_eq!(choose(holding(PAD, 0), &[holding(PAD, 0)], &pads), None);
    }

    #[test]
    fn drift_is_measured_while_still_and_kept_while_moving() {
        let mut drift = Drift::default();
        let gravity = Vec3::new(0.0, 9.81, 0.0);
        let bias = Vec3::new(0.0, 0.026, 0.0);
        let mut corrected = bias;
        for _ in 0..600 {
            corrected = drift.correct(bias, gravity, 1.0 / 60.0);
        }
        assert!(corrected.length() < 0.001, "{corrected}");

        let turning = drift.correct(Vec3::new(0.0, 2.0, 0.0), gravity, 1.0 / 60.0);
        assert!((turning.y - 1.974).abs() < 0.001, "{turning}");
    }

    /// Drives the whole backend with SDL's virtual controller, which needs no hardware.
    #[test]
    fn a_virtual_controller_fills_the_sensor_components() {
        const VENDOR: u16 = 0x1234;
        const PRODUCT: u16 = 0x5678;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin, Sdl3MotionPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )));
        let pad = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Connected {
                name: "Virtual".into(),
                vendor_id: Some(VENDOR),
                product_id: Some(PRODUCT),
            },
        ));

        let touchpads = [SDL_VirtualJoystickTouchpadDesc {
            nfingers: 2,
            ..Default::default()
        }];
        let sensors =
            [SDL_SENSOR_GYRO, SDL_SENSOR_ACCEL].map(|kind| SDL_VirtualJoystickSensorDesc {
                r#type: kind,
                rate: 250.0,
            });
        let mut desc = SDL_VirtualJoystickDesc::new();
        desc.r#type = u16::try_from(SDL_JOYSTICK_TYPE_GAMEPAD.value()).unwrap();
        desc.vendor_id = VENDOR;
        desc.product_id = PRODUCT;
        desc.naxes = 6;
        desc.nbuttons = 26;
        desc.ntouchpads = 1;
        desc.touchpads = touchpads.as_ptr();
        desc.nsensors = 2;
        desc.sensors = sensors.as_ptr();

        // SAFETY: the plugin started SDL on this thread, and `desc` and what it points to
        // outlive the call.
        let (id, joystick) = unsafe {
            let id = SDL_AttachVirtualJoystick(&raw const desc);
            (id, SDL_OpenJoystick(id))
        };
        assert!(!joystick.is_null(), "{}", sdl_error());

        let send = |sensor: SDL_SensorType, values: [f32; 3]| {
            // SAFETY: `joystick` is open and `values` holds three numbers.
            unsafe {
                SDL_SendJoystickVirtualSensorData(joystick, sensor, 1, values.as_ptr(), 3);
            }
        };
        // The first frames find the device, and enable its sensors
        for _ in 0..3 {
            app.update();
        }
        send(SDL_SENSOR_GYRO, [1.0, 2.0, 3.0]);
        send(SDL_SENSOR_ACCEL, [0.0, 9.8, 0.5]);
        // SAFETY: `joystick` is open and has one touchpad.
        unsafe { SDL_SetJoystickVirtualTouchpad(joystick, 0, 0, true, 0.25, 0.75, 1.0) };
        app.update();

        let gyro = *app.world().get::<GyroData>(pad).unwrap();
        assert!(gyro.valid);
        assert_eq!((gyro.pitch, gyro.yaw, gyro.roll), (1.0, 2.0, 3.0));
        let accel = *app.world().get::<AccelData>(pad).unwrap();
        assert_eq!((accel.x, accel.y, accel.z), (0.0, 9.8, 0.5));
        let finger = app.world().get::<TouchpadData>(pad).unwrap().finger1;
        assert!(finger.active);
        assert!((finger.x - 0.25).abs() < 0.01 && (finger.y - 0.75).abs() < 0.01);

        // Bevy can notice a disconnect before SDL does
        app.world_mut().write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Disconnected,
        ));
        app.update();
        app.update();
        assert!(!app.world().get::<GyroData>(pad).unwrap().valid);
        app.world_mut().write_message(GamepadConnectionEvent::new(
            pad,
            GamepadConnection::Connected {
                name: "Virtual".into(),
                vendor_id: Some(VENDOR),
                product_id: Some(PRODUCT),
            },
        ));
        for _ in 0..3 {
            app.update();
        }
        assert!(app.world().get::<GyroData>(pad).unwrap().valid);

        // SAFETY: the joystick is closed once, then detached.
        unsafe {
            SDL_CloseJoystick(joystick);
            SDL_DetachVirtualJoystick(id);
        }
        app.update();
        app.update();
        assert!(!app.world().get::<GyroData>(pad).unwrap().valid);
        assert!(!app.world().get::<TouchpadData>(pad).unwrap().finger1.active);
    }
}
