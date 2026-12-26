//! Shows the gyroscope, accelerometer and touchpad of a real controller, read with SDL3.
//!
//! ```bash
//! cargo run --example sdl3_motion --features sdl3         # with SDL3 installed
//! cargo run --example sdl3_motion --features sdl3-static  # builds SDL3 (needs CMake)
//! ```
//!
//! On Linux, SDL needs access to the controller's `/dev/hidraw*` device to read them.

#![allow(clippy::needless_pass_by_value)] // Bevy systems take parameters by value

use bevy::prelude::*;
use bevy_archie::gyro::{AccelData, GyroData, MotionGestureDetected};
use bevy_archie::motion::Sdl3MotionPlugin;
use bevy_archie::prelude::*;
use bevy_archie::touchpad::{TouchpadData, TouchpadGestureEvent};

/// The latest gestures, newest first.
#[derive(Resource, Default)]
struct Gestures(Vec<String>);

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, ControllerPlugin::default()))
        .add_plugins(Sdl3MotionPlugin)
        .init_resource::<Gestures>()
        .add_systems(Startup, setup)
        .add_systems(PostUpdate, show)
        .run();
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        Text::default(),
        Node {
            margin: UiRect::all(px(16)),
            ..default()
        },
    ));
}

fn show(
    // Unplugged gamepads keep their entity and sensor data, but not `Gamepad`
    pads: Query<(&GyroData, &AccelData, &TouchpadData), With<Gamepad>>,
    motion: Res<MotionConfig>,
    mut moves: MessageReader<MotionGestureDetected>,
    mut touches: MessageReader<TouchpadGestureEvent>,
    mut gestures: ResMut<Gestures>,
    mut text: Single<&mut Text>,
) {
    for event in moves.read() {
        gestures.0.insert(0, format!("{:?}", event.gesture));
    }
    for event in touches.read() {
        gestures
            .0
            .insert(0, format!("Touchpad {:?}", event.gesture));
    }
    gestures.0.truncate(10);

    let mut lines = Vec::new();
    for (gyro, accel, touchpad) in &pads {
        if !gyro.valid {
            lines.push("No motion data. On Linux, check access to /dev/hidraw*.".to_string());
            continue;
        }
        let turning = motion.turning(gyro);
        lines.push(format!(
            "Turning (rad/s): pitch {:6.2}  yaw {:6.2}  roll {:6.2}",
            turning.x, turning.y, turning.z
        ));
        lines.push(format!(
            "Acceleration (m/s²): x {:6.2}  y {:6.2}  z {:6.2}",
            accel.x, accel.y, accel.z
        ));
        for finger in [touchpad.finger1, touchpad.finger2] {
            if finger.active {
                lines.push(format!("Finger at {:.2}, {:.2}", finger.x, finger.y));
            }
        }
    }
    if lines.is_empty() {
        lines.push("Connect a controller with motion sensors.".to_string());
    }
    lines.push(String::new());
    lines.extend(gestures.0.iter().cloned());
    text.0 = lines.join("\n");
}
