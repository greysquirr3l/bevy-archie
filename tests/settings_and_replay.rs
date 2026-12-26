//! Controller settings, saved bindings, button swapping, and input recording.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a panic is how a test fails"
)]

use bevy::input::InputPlugin;
use bevy::input::gamepad::{
    GamepadButton as B, GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
    RawGamepadButtonChangedEvent, RawGamepadEvent,
};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy_archie::debug::{InputPlayback, InputRecorder, PlaybackCommand, RecordingCommand};
use bevy_archie::gyro::{AccelData, GyroData, MotionGestureDetected};
use bevy_archie::prelude::*;
use std::time::Duration;

/// Every frame lasts 100 ms.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        StatesPlugin,
        ControllerPlugin::default(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )));
    app.update();
    app
}

fn pad(app: &mut App) -> Entity {
    let pad = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(GamepadConnectionEvent::new(
        pad,
        GamepadConnection::Connected {
            name: "Pad".into(),
            vendor_id: None,
            product_id: None,
        },
    ));
    app.update();
    pad
}

fn button(app: &mut App, pad: Entity, button: B, value: f32) {
    app.world_mut()
        .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
            pad, button, value,
        )));
}

fn stick(app: &mut App, pad: Entity, axis: GamepadAxis, value: f32) {
    app.world_mut()
        .write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
            pad, axis, value,
        )));
}

fn actions(app: &App) -> &ActionState {
    app.world().resource::<ActionState>()
}

fn config(app: &mut App) -> Mut<'_, ControllerConfig> {
    app.world_mut().resource_mut::<ControllerConfig>()
}

#[test]
fn swapped_sticks_drive_the_other_actions() {
    let mut app = app();
    let p = pad(&mut app);
    config(&mut app).swap_sticks = true;
    stick(&mut app, p, GamepadAxis::RightStickX, 1.0);
    app.update();
    assert!(actions(&app).pressed(GameAction::Right));
    assert!(!actions(&app).pressed(GameAction::LookRight));
}

#[test]
fn an_action_counts_as_held_after_the_threshold() {
    let mut app = app();
    let p = pad(&mut app);
    config(&mut app).hold_threshold = 0.25;
    button(&mut app, p, B::South, 1.0);
    let held: Vec<bool> = (0..4)
        .map(|_| {
            app.update();
            actions(&app).held(GameAction::Confirm)
        })
        .collect();
    assert_eq!(held, [false, false, false, true]);
    button(&mut app, p, B::South, 0.0);
    app.update();
    assert!(!actions(&app).held(GameAction::Confirm));
    assert_eq!(actions(&app).pressed_duration(GameAction::Confirm), 0.0);
}

/// The frames, counting from the press, on which a held action fires.
fn firing_frames(delay: f32, rate: f32) -> Vec<usize> {
    let mut app = app();
    let p = pad(&mut app);
    config(&mut app).repeat_delay = delay;
    config(&mut app).repeat_rate = rate;
    button(&mut app, p, B::DPadDown, 1.0);
    (0..10)
        .filter(|_| {
            app.update();
            actions(&app).just_pressed_or_repeated(GameAction::Down)
        })
        .collect()
}

#[test]
fn a_held_action_repeats_after_the_delay_at_the_rate() {
    assert_eq!(firing_frames(0.35, 0.2), [0, 4, 6, 8]);
    assert_eq!(
        firing_frames(0.35, 0.0),
        [0],
        "a rate of zero turns repeats off"
    );
}

/// Gestures reported for one quick turn that peaks at `speed` rad/s.
fn flicks(speed: f32, config: MotionConfig) -> usize {
    #[derive(Resource, Default)]
    struct Count(usize);
    let mut app = app();
    app.insert_resource(config)
        .init_resource::<Count>()
        .add_systems(
            Last,
            |mut events: MessageReader<MotionGestureDetected>, mut count: ResMut<Count>| {
                count.0 += events.read().count();
            },
        );
    let p = pad(&mut app);
    for turning in [0.0, speed, speed, 0.0, 0.0, 0.0, 0.0] {
        app.world_mut().entity_mut(p).insert((
            GyroData::new(0.0, turning, 0.0),
            AccelData::new(0.0, 9.8, 0.0),
        ));
        app.update();
    }
    app.world().resource::<Count>().0
}

#[test]
fn gyro_settings_change_what_counts_as_a_flick() {
    assert_eq!(flicks(5.0, MotionConfig::default()), 0);
    let sensitive = MotionConfig {
        gyro_sensitivity: 2.0,
        ..default()
    };
    assert_eq!(flicks(5.0, sensitive), 1);
    let numb = MotionConfig {
        gyro_deadzone: 10.0,
        ..default()
    };
    assert_eq!(flicks(8.0, numb), 0);
}

#[test]
fn turning_applies_the_deadzone_and_sensitivity() {
    let config = MotionConfig {
        gyro_sensitivity: 2.0,
        gyro_deadzone: 0.1,
        ..default()
    };
    assert_eq!(config.turning(&GyroData::new(0.0, 0.05, 0.0)), Vec3::ZERO);
    assert_eq!(config.turning(&GyroData::new(0.0, 0.5, 0.0)), Vec3::Y);
    assert_eq!(config.turning(&GyroData::default()), Vec3::ZERO);
}

#[test]
fn an_action_map_saves_and_loads_every_binding() {
    let mut map = ActionMap::default();
    map.bind_mouse(GameAction::Primary, MouseButton::Right);
    let json = serde_json::to_string(&map).unwrap();
    let loaded: ActionMap = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, map);
    assert_eq!(
        serde_json::to_string(&loaded).unwrap(),
        json,
        "stable output"
    );
}

#[test]
fn player_bindings_save_and_load() {
    let mut maps = PlayerActionMap::new();
    maps.entry(PlayerId::new(1))
        .bind_key(GameAction::Confirm, KeyCode::KeyP);
    let json = serde_json::to_string(&maps).unwrap();
    assert_eq!(
        serde_json::from_str::<PlayerActionMap>(&json).unwrap(),
        maps
    );
    let twice = r#"{"maps":[[0,{"gamepad_bindings":[],"axis_bindings":[],"key_bindings":[],"mouse_bindings":[]}],[0,{"gamepad_bindings":[],"axis_bindings":[],"key_bindings":[],"mouse_bindings":[]}]]}"#;
    assert!(serde_json::from_str::<PlayerActionMap>(twice).is_err());
}

#[test]
fn damaged_bindings_are_an_error() {
    let json = serde_json::to_string(&ActionMap::default()).unwrap();
    for bad in [
        "{}".to_string(),
        json.replace("0.5]", "7.0]"),
        json.replace("Confirm", "NoSuchAction"),
    ] {
        assert!(serde_json::from_str::<ActionMap>(&bad).is_err(), "{bad}");
    }
}

#[cfg(feature = "remapping")]
mod swapping {
    use super::*;

    #[derive(Resource, Default)]
    struct Events(Vec<RemapEvent>);

    fn remap(settings: RemappingSettings, action: GameAction, to: B) -> App {
        let mut app = app();
        app.insert_resource(settings)
            .init_resource::<Events>()
            .add_systems(
                Last,
                |mut read: MessageReader<RemapEvent>, mut events: ResMut<Events>| {
                    events.0.extend(read.read().cloned());
                },
            );
        let p = pad(&mut app);
        app.world_mut().write_message(StartRemapEvent::new(action));
        app.update();
        app.update();
        button(&mut app, p, to, 1.0);
        app.update();
        app
    }

    fn swap() -> RemappingSettings {
        RemappingSettings {
            on_conflict: ConflictBehavior::Swap,
            ..default()
        }
    }

    fn buttons(app: &App, action: GameAction) -> Vec<B> {
        app.world().resource::<ActionMap>().gamepad_bindings[&action].clone()
    }

    #[test]
    fn a_conflict_is_rejected_by_default() {
        let app = remap(RemappingSettings::default(), GameAction::Confirm, B::West);
        assert_eq!(buttons(&app, GameAction::Confirm), [B::South]);
        assert!(matches!(
            app.world().resource::<Events>().0[..],
            [RemapEvent::Conflict { .. }]
        ));
    }

    #[test]
    fn a_swap_exchanges_the_buttons() {
        let app = remap(swap(), GameAction::Confirm, B::West);
        assert_eq!(buttons(&app, GameAction::Confirm), [B::West]);
        assert_eq!(buttons(&app, GameAction::Primary), [B::South]);
        assert!(matches!(
            app.world().resource::<Events>().0[..],
            [
                RemapEvent::Success { .. },
                RemapEvent::Swapped {
                    other_action: GameAction::Primary,
                    ..
                }
            ]
        ));
    }

    #[test]
    fn a_swap_moves_every_action_on_the_button() {
        let app = remap(swap(), GameAction::Primary, B::LeftTrigger);
        assert_eq!(buttons(&app, GameAction::LeftShoulder), [B::West]);
        assert_eq!(buttons(&app, GameAction::PageLeft), [B::West]);
    }

    #[test]
    fn east_can_be_assigned_when_it_does_not_cancel() {
        let settings = RemappingSettings {
            cancel_button: None,
            ..swap()
        };
        let app = remap(settings, GameAction::Primary, B::East);
        assert_eq!(buttons(&app, GameAction::Primary), [B::East]);
        assert_eq!(buttons(&app, GameAction::Cancel), [B::West]);
    }
}

fn record(app: &mut App, start: bool) {
    app.world_mut().write_message(RecordingCommand { start });
}

/// Note what a frame reports.
fn frames(app: &App, seen: &mut Vec<(bool, bool, bool)>) {
    let state = actions(app);
    seen.push((
        state.pressed(GameAction::Confirm),
        state.just_pressed(GameAction::Confirm),
        state.just_released(GameAction::Confirm),
    ));
}

#[test]
fn playback_repeats_what_was_recorded() {
    let mut app = app();
    let p = pad(&mut app);
    record(&mut app, true);
    app.update();

    let mut original = Vec::new();
    let script: [&[f32]; 6] = [&[1.0], &[], &[0.0], &[], &[1.0, 0.0], &[]];
    for changes in script {
        for value in changes {
            button(&mut app, p, B::South, *value);
        }
        app.update();
        frames(&app, &mut original);
    }
    record(&mut app, false);
    app.update();

    let recorded = app.world().resource::<InputRecorder>().recorded.clone();
    let json = serde_json::to_string(&recorded).unwrap();
    app.world_mut()
        .write_message(PlaybackCommand::<GameAction> {
            inputs: serde_json::from_str(&json).unwrap(),
        });
    app.update();

    let mut replayed = Vec::new();
    for _ in script {
        app.update();
        frames(&app, &mut replayed);
    }
    assert_eq!(replayed, original);
    assert!(!app.world().resource::<InputPlayback>().playing);
}

#[test]
fn real_input_is_ignored_during_playback() {
    let mut app = app();
    let p = pad(&mut app);
    app.world_mut()
        .write_message(PlaybackCommand::<GameAction> {
            inputs: vec![bevy_archie::debug::RecordedInput {
                action: GameAction::Primary,
                timestamp: 1.0,
                pressed: true,
                analog_value: None,
                dual_axis: None,
            }],
        });
    app.update();
    button(&mut app, p, B::South, 1.0);
    app.update();
    assert!(!actions(&app).pressed(GameAction::Confirm));
}
