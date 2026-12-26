//! Motion gestures, checked against movements recorded with a `DualSense`.
//!
//! Each line of a recording is a time in seconds, then pitch, yaw and roll in rad/s, then
//! acceleration along X, Y and Z in m/s².

#![expect(clippy::unwrap_used, reason = "a panic is how a test fails")]
#![expect(
    clippy::cast_possible_truncation,
    reason = "the recording is parsed into the application's f32 sensor values"
)]

use bevy::input::InputPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy_archie::gyro::{MotionGestureDetected, detect_motion_gestures};
use bevy_archie::prelude::*;
use std::time::Duration;

const SHAKE: &str = include_str!("motion/shake.txt");
const SHAKE_UP_DOWN: &str = include_str!("motion/shake_up_down.txt");
const FLICK: &str = include_str!("motion/flick.txt");
const GENTLE_FLICK: &str = include_str!("motion/gentle_flick.txt");
const TURN: &str = include_str!("motion/turn.txt");

#[derive(Resource, Default)]
struct Gestures(Vec<MotionGesture>);

fn collect(mut events: MessageReader<MotionGestureDetected>, mut gestures: ResMut<Gestures>) {
    gestures.0.extend(events.read().map(|event| event.gesture));
}

/// An app with only the gesture system, which runs much faster than the whole plugin.
fn gestures_only() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<MotionConfig>()
        .add_message::<MotionGestureDetected>()
        .add_systems(Update, detect_motion_gestures);
    app
}

fn whole_plugin() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        StatesPlugin,
        ControllerPlugin::default(),
    ));
    app
}

fn start(app: &mut App, frames_per_second: f64) -> Entity {
    app.init_resource::<Gestures>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / frames_per_second,
        )))
        .add_systems(Last, collect);
    let pad = app
        .world_mut()
        .spawn((GyroData::default(), AccelData::default()))
        .id();
    app.update();
    pad
}

/// Play the recordings one after another, and return what was reported.
fn play(mut app: App, recordings: &[&str], frames_per_second: f64) -> Vec<MotionGesture> {
    let pad = start(&mut app, frames_per_second);
    for recording in recordings {
        let samples: Vec<Vec<f64>> = recording
            .lines()
            .map(|line| line.split(' ').map(|n| n.parse().unwrap()).collect())
            .collect();
        let start = app.world().resource::<Time>().elapsed_secs_f64();
        let mut next = samples.iter().peekable();
        while next.peek().is_some() {
            let now = app.world().resource::<Time>().elapsed_secs_f64() - start;
            // Only the newest sample of a frame is seen
            while let Some(sample) = next.next_if(|sample| sample.first().unwrap() <= &now) {
                let [_, pitch, yaw, roll, x, y, z] = sample
                    .iter()
                    .map(|n| *n as f32)
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap();
                let mut entity = app.world_mut().entity_mut(pad);
                entity.insert((GyroData::new(pitch, yaw, roll), AccelData::new(x, y, z)));
            }
            app.update();
        }
    }
    app.world().resource::<Gestures>().0.clone()
}

#[test]
fn each_movement_is_reported_once_at_any_frame_rate() {
    for fps in [30.0, 60.0, 144.0] {
        for (name, recording, expected) in [
            ("shake", SHAKE, vec![MotionGesture::Shake]),
            (
                "shake up and down",
                SHAKE_UP_DOWN,
                vec![MotionGesture::Shake],
            ),
            ("flick", FLICK, vec![MotionGesture::Flick]),
            ("gentle flick", GENTLE_FLICK, vec![MotionGesture::Flick]),
            ("turn", TURN, vec![]),
        ] {
            assert_eq!(
                play(gestures_only(), &[recording], fps),
                expected,
                "{name} at {fps} fps"
            );
        }
    }
}

#[test]
fn movements_are_told_apart_in_a_row() {
    assert_eq!(
        play(
            whole_plugin(),
            &[FLICK, TURN, SHAKE_UP_DOWN, GENTLE_FLICK],
            60.0
        ),
        [
            MotionGesture::Flick,
            MotionGesture::Shake,
            MotionGesture::Flick
        ]
    );
}

#[test]
fn nothing_is_reported_while_disabled() {
    let mut app = gestures_only();
    let pad = start(&mut app, 60.0);
    app.world_mut().resource_mut::<MotionConfig>().enabled = false;
    for turn in [20.0, 0.0] {
        app.world_mut()
            .entity_mut(pad)
            .insert((GyroData::new(turn, 0.0, 0.0), AccelData::new(0.0, 9.8, 0.0)));
        for _ in 0..20 {
            app.update();
        }
    }
    assert_eq!(app.world().resource::<Gestures>().0, []);
}
