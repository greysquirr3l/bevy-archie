//! End-to-end tests for input reading, driven by the raw events Bevy receives.

use bevy::input::gamepad::{
    GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadEvent,
};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::{ButtonState, InputPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy_archie::prelude::*;

const P1: PlayerId = PlayerId::new(0);
const P2: PlayerId = PlayerId::new(1);
const P3: PlayerId = PlayerId::new(2);

fn plain_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        InputPlugin,
        StatesPlugin,
        ControllerPlugin::default(),
    ));
    app.update();
    app
}

/// P1 has A and P2 has the left arrow bound to `Left`.
fn shared_keyboard_app() -> App {
    let mut app = plain_app();
    let mut maps = app.world_mut().resource_mut::<PlayerActionMap>();
    for (player, key) in [(P1, KeyCode::KeyA), (P2, KeyCode::ArrowLeft)] {
        let map = maps.entry(player);
        map.key_bindings.clear();
        map.bind_key(GameAction::Left, key);
    }
    app.update();
    app
}

fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key: Key::Dead(None),
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

fn connect_as(app: &mut App, pad: Entity, name: &str, ids: Option<(u16, u16)>) {
    app.world_mut().write_message(GamepadConnectionEvent::new(
        pad,
        GamepadConnection::Connected {
            name: name.to_string(),
            vendor_id: ids.map(|(vendor, _)| vendor),
            product_id: ids.map(|(_, product)| product),
        },
    ));
}

fn connect(app: &mut App, pad: Entity) {
    connect_as(app, pad, "Pad", None);
}

fn disconnect(app: &mut App, pad: Entity) {
    app.world_mut().write_message(GamepadConnectionEvent::new(
        pad,
        GamepadConnection::Disconnected,
    ));
}

/// Connect a new gamepad and let it be assigned.
fn pad(app: &mut App) -> Entity {
    let pad = app.world_mut().spawn_empty().id();
    connect(app, pad);
    app.update();
    pad
}

fn stick_x(app: &mut App, pad: Entity, value: f32) {
    app.world_mut()
        .write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
            pad,
            GamepadAxis::LeftStickX,
            value,
        )));
}

fn actions(app: &App) -> &ActionState {
    app.world().resource::<ActionState>()
}

fn players(app: &App) -> &PlayerActionState {
    app.world().resource::<PlayerActionState>()
}

fn owner(app: &App, pad: Entity) -> Option<PlayerId> {
    app.world().resource::<ControllerOwnership>().get_owner(pad)
}

fn detected(app: &App, pad: Entity) -> Option<DetectedController> {
    app.world().get::<DetectedController>(pad).copied()
}

// Ordering

#[test]
fn key_press_is_seen_in_the_same_frame() {
    let mut app = plain_app();

    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    app.update();

    assert!(actions(&app).just_pressed(GameAction::Confirm));
    assert!(app.world().resource::<InputDeviceState>().using_keyboard());
}

#[test]
fn mocked_press_is_seen_in_the_same_frame() {
    let mut app = plain_app();
    app.add_plugins(MockInputPlugin);
    app.update();

    app.world_mut()
        .resource_mut::<MockInput>()
        .press_key(KeyCode::Space);
    app.update();

    assert!(actions(&app).just_pressed(GameAction::Confirm));
}

// Taps shorter than a frame

#[test]
fn tap_within_one_frame_is_reported_once() {
    let mut app = plain_app();

    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    key(&mut app, KeyCode::Space, ButtonState::Released);
    app.update();

    assert!(actions(&app).just_pressed(GameAction::Confirm));
    assert!(actions(&app).just_released(GameAction::Confirm));
    assert!(!actions(&app).pressed(GameAction::Confirm));

    app.update();
    assert!(!actions(&app).just_pressed(GameAction::Confirm));
    assert!(!actions(&app).just_released(GameAction::Confirm));
}

#[test]
fn tap_within_one_frame_reaches_the_player_and_the_global_state() {
    let mut app = shared_keyboard_app();

    key(&mut app, KeyCode::ArrowLeft, ButtonState::Pressed);
    key(&mut app, KeyCode::ArrowLeft, ButtonState::Released);
    app.update();

    assert!(players(&app).just_pressed(P2, GameAction::Left));
    assert!(!players(&app).just_pressed(P1, GameAction::Left));
    assert!(actions(&app).just_pressed(GameAction::Left));
}

#[test]
fn tapping_a_second_key_does_not_interrupt_a_held_one() {
    let mut app = plain_app();
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    app.update();

    key(&mut app, KeyCode::Enter, ButtonState::Pressed);
    key(&mut app, KeyCode::Enter, ButtonState::Released);
    app.update();

    assert!(actions(&app).pressed(GameAction::Confirm));
    assert!(!actions(&app).just_pressed(GameAction::Confirm));
    assert!(!actions(&app).just_released(GameAction::Confirm));
}

#[test]
fn letting_go_and_pressing_again_within_one_frame_is_a_new_press() {
    let mut app = plain_app();
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    app.update();

    key(&mut app, KeyCode::Space, ButtonState::Released);
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    app.update();

    assert!(actions(&app).pressed(GameAction::Confirm));
    assert!(actions(&app).just_pressed(GameAction::Confirm));
}

#[test]
fn mocked_tap_does_not_repeat_without_clearing() {
    let mut app = plain_app();
    app.add_plugins(MockInputPlugin);
    app.update();

    let mut mock = app.world_mut().resource_mut::<MockInput>();
    mock.press_key(KeyCode::Space);
    mock.release_key(KeyCode::Space);
    app.update();
    assert!(actions(&app).just_pressed(GameAction::Confirm));

    app.update();
    assert!(!actions(&app).just_pressed(GameAction::Confirm));
}

// Which devices a player is read from

#[test]
fn two_players_share_a_keyboard_without_gamepads() {
    let mut app = shared_keyboard_app();

    key(&mut app, KeyCode::ArrowLeft, ButtonState::Pressed);
    app.update();

    assert!(players(&app).pressed(P2, GameAction::Left));
    assert!(!players(&app).pressed(P1, GameAction::Left));
}

#[test]
fn global_bindings_keep_working_with_a_shared_keyboard() {
    let mut app = shared_keyboard_app();

    // Bound globally, but by neither player.
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    app.update();
    assert!(actions(&app).just_pressed(GameAction::Confirm));

    app.update();
    assert!(actions(&app).pressed(GameAction::Confirm));
    assert!(!actions(&app).just_pressed(GameAction::Confirm));
}

#[test]
fn a_key_only_a_player_has_bound_is_one_global_press() {
    let mut app = shared_keyboard_app();
    app.world_mut()
        .resource_mut::<PlayerActionMap>()
        .entry(P2)
        .bind_key(GameAction::Custom1, KeyCode::KeyP);

    key(&mut app, KeyCode::KeyP, ButtonState::Pressed);
    app.update();
    assert!(actions(&app).just_pressed(GameAction::Custom1));

    app.update();
    assert!(actions(&app).pressed(GameAction::Custom1));
    assert!(!actions(&app).just_pressed(GameAction::Custom1));
    assert!(!actions(&app).just_released(GameAction::Custom1));
}

#[test]
fn unplugging_the_last_gamepad_leaves_the_keyboard_player_working() {
    let mut app = shared_keyboard_app();
    let one = pad(&mut app);
    disconnect(&mut app, one);
    app.update();

    key(&mut app, KeyCode::ArrowLeft, ButtonState::Pressed);
    app.update();
    assert!(players(&app).pressed(P2, GameAction::Left));
}

#[test]
fn unplugging_a_gamepad_does_not_leave_its_player_pressing() {
    let mut app = plain_app();
    let one = pad(&mut app);
    let _two = pad(&mut app);
    stick_x(&mut app, one, -1.0);
    app.update();
    assert!(players(&app).pressed(P1, GameAction::Left));

    disconnect(&mut app, one);
    app.update();
    assert!(!players(&app).pressed(P1, GameAction::Left));
    assert!(!actions(&app).pressed(GameAction::Left));
}

#[test]
fn gamepad_owner_ignores_their_keyboard_by_default() {
    let mut app = shared_keyboard_app();
    pad(&mut app);

    key(&mut app, KeyCode::KeyA, ButtonState::Pressed);
    app.update();

    assert!(!players(&app).pressed(P1, GameAction::Left));
}

#[test]
fn player_set_to_both_is_read_from_gamepad_and_keyboard() {
    let mut app = shared_keyboard_app();
    let one = pad(&mut app);
    app.world_mut()
        .resource_mut::<PlayerDeviceSettings>()
        .set(P1, PlayerDevices::Both);

    key(&mut app, KeyCode::KeyA, ButtonState::Pressed);
    app.update();
    assert!(players(&app).pressed(P1, GameAction::Left));
    assert!(!players(&app).pressed(P2, GameAction::Left));

    key(&mut app, KeyCode::KeyA, ButtonState::Released);
    app.update();
    assert!(!players(&app).pressed(P1, GameAction::Left));

    stick_x(&mut app, one, -1.0);
    app.update();
    assert!(players(&app).pressed(P1, GameAction::Left));
}

#[test]
fn player_set_to_one_device_ignores_the_other() {
    let mut app = shared_keyboard_app();
    let one = pad(&mut app);
    app.world_mut()
        .resource_mut::<PlayerDeviceSettings>()
        .set(P1, PlayerDevices::Keyboard)
        .set(P2, PlayerDevices::Gamepad);

    stick_x(&mut app, one, -1.0);
    key(&mut app, KeyCode::ArrowLeft, ButtonState::Pressed);
    app.update();
    assert!(!players(&app).pressed(P1, GameAction::Left));
    assert!(!players(&app).pressed(P2, GameAction::Left));

    key(&mut app, KeyCode::KeyA, ButtonState::Pressed);
    app.update();
    assert!(players(&app).pressed(P1, GameAction::Left));
}

#[test]
fn idle_virtual_axis_leaves_a_raw_binding_pressed() {
    let mut app = plain_app();
    app.world_mut()
        .resource_mut::<VirtualAxisBindings>()
        .bind(GameAction::Left, VirtualAxis::horizontal_dpad());

    key(&mut app, KeyCode::KeyA, ButtonState::Pressed);
    app.update();

    assert!(actions(&app).pressed(GameAction::Left));
}

#[test]
fn held_chord_is_one_press() {
    let mut app = plain_app();
    let chord = ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::KeyP]);
    app.world_mut()
        .resource_mut::<ChordBindings>()
        .bind(ChordBinding::with_priority(chord, GameAction::Custom1, 1));

    key(&mut app, KeyCode::ControlLeft, ButtonState::Pressed);
    key(&mut app, KeyCode::KeyP, ButtonState::Pressed);
    app.update();
    assert!(actions(&app).just_pressed(GameAction::Custom1));

    app.update();
    assert!(actions(&app).pressed(GameAction::Custom1));
    assert!(!actions(&app).just_pressed(GameAction::Custom1));
}

// Reconnection

#[test]
fn reconnected_gamepad_returns_to_its_player() {
    let mut app = plain_app();
    let one = pad(&mut app);
    let two = pad(&mut app);
    assert_eq!((owner(&app, one), owner(&app, two)), (Some(P1), Some(P2)));

    disconnect(&mut app, one);
    disconnect(&mut app, two);
    app.update();
    assert_eq!((owner(&app, one), owner(&app, two)), (None, None));

    connect(&mut app, two);
    app.update();
    assert_eq!(owner(&app, two), Some(P2));

    connect(&mut app, one);
    app.update();
    assert_eq!(owner(&app, one), Some(P1));
}

#[test]
fn new_gamepad_takes_the_slot_that_lost_one() {
    let mut app = plain_app();
    let one = pad(&mut app);
    let two = pad(&mut app);
    // P1 gives up their gamepad on purpose, so that slot did not lose one.
    app.world_mut()
        .resource_mut::<ControllerOwnership>()
        .unassign_gamepad(one);
    disconnect(&mut app, two);
    app.update();

    let new = pad(&mut app);
    assert_eq!(owner(&app, new), Some(P2));

    // `two` finds its slot taken and gets a free one instead.
    connect(&mut app, two);
    app.update();
    assert_eq!(owner(&app, two), Some(P1));
}

#[test]
fn returning_gamepad_beats_a_new_one_connected_with_it() {
    let mut app = plain_app();
    let new = app.world_mut().spawn_empty().id();
    let one = pad(&mut app);
    let two = pad(&mut app);
    disconnect(&mut app, two);
    app.update();

    connect(&mut app, new);
    connect(&mut app, two);
    app.update();

    assert_eq!(owner(&app, one), Some(P1));
    assert_eq!(owner(&app, two), Some(P2));
    assert_eq!(owner(&app, new), Some(P3));
}

#[test]
fn gamepad_that_drops_and_returns_within_one_frame_keeps_its_player() {
    let mut app = plain_app();
    pad(&mut app);
    let two = pad(&mut app);

    disconnect(&mut app, two);
    connect(&mut app, two);
    app.update();

    assert_eq!(owner(&app, two), Some(P2));
}

// Axis hysteresis

/// Rock the stick around the 0.5 threshold and count presses of `Left`.
fn presses_near_threshold(app: &mut App) -> usize {
    let pad = pad(app);
    let mut presses = 0;
    for frame in 0..10 {
        stick_x(app, pad, if frame % 2 == 0 { -0.53 } else { -0.47 });
        app.update();
        presses += usize::from(actions(app).just_pressed(GameAction::Left));
    }
    presses
}

#[test]
fn stick_near_the_threshold_presses_once() {
    assert_eq!(presses_near_threshold(&mut plain_app()), 1);
}

#[test]
fn zero_margin_turns_hysteresis_off() {
    let mut app = plain_app();
    app.world_mut()
        .resource_mut::<ControllerConfig>()
        .axis_release_margin = 0.0;
    assert_eq!(presses_near_threshold(&mut app), 5);
}

#[test]
fn stick_releases_below_the_margin() {
    let mut app = plain_app();
    let pad = pad(&mut app);

    for (value, pressed) in [(-0.4, false), (-0.6, true), (-0.4, true), (-0.3, false)] {
        stick_x(&mut app, pad, value);
        app.update();
        assert_eq!(actions(&app).pressed(GameAction::Left), pressed, "{value}");
        assert_eq!(players(&app).pressed(P1, GameAction::Left), pressed);
    }
}

#[test]
fn half_tilted_stick_is_not_held_by_another_binding() {
    let mut app = plain_app();
    let pad = pad(&mut app);
    app.world_mut()
        .resource_mut::<PlayerDeviceSettings>()
        .set(P1, PlayerDevices::Both);

    // Within the release margin, but the stick itself never pressed.
    stick_x(&mut app, pad, -0.4);
    key(&mut app, KeyCode::KeyA, ButtonState::Pressed);
    app.update();
    assert!(actions(&app).pressed(GameAction::Left));

    key(&mut app, KeyCode::KeyA, ButtonState::Released);
    app.update();
    assert!(!actions(&app).pressed(GameAction::Left));
}

// Custom action types

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
enum Attack {
    Light,
    Heavy,
}

impl Actionlike for Attack {
    fn all() -> Vec<Self> {
        vec![Self::Light, Self::Heavy]
    }

    fn display_name(&self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Heavy => "Heavy",
        }
    }

    fn default_bindings() -> ActionMap<Self> {
        let mut map = ActionMap::empty();
        map.bind_key(Self::Light, KeyCode::KeyU);
        map.bind_axis(
            Self::Heavy,
            GamepadAxis::LeftStickX,
            bevy_archie::actions::AxisDirection::Positive,
            0.5,
        );
        map
    }
}

#[test]
fn custom_actions_are_read_from_their_bindings() {
    let mut app = plain_app();
    app.add_plugins(ActionlikePlugin::<Attack>::default());
    app.world_mut()
        .resource_mut::<PlayerActionMap<Attack>>()
        .entry(P2)
        .bind_key(Attack::Heavy, KeyCode::KeyO);
    let one = pad(&mut app);

    key(&mut app, KeyCode::KeyO, ButtonState::Pressed);
    app.update();
    let attacks = app.world().resource::<PlayerActionState<Attack>>();
    assert!(attacks.just_pressed(P2, Attack::Heavy));
    assert!(!attacks.pressed(P1, Attack::Heavy));

    key(&mut app, KeyCode::KeyO, ButtonState::Released);
    stick_x(&mut app, one, 1.0);
    app.update();
    let attacks = app.world().resource::<PlayerActionState<Attack>>();
    assert!(attacks.pressed(P1, Attack::Heavy));
    assert!(!attacks.pressed(P2, Attack::Heavy));
}

#[test]
fn custom_actions_work_without_players() {
    let mut app = plain_app();
    app.add_plugins(ActionlikePlugin::<Attack>::default());

    key(&mut app, KeyCode::KeyU, ButtonState::Pressed);
    app.update();

    let attacks = app.world().resource::<ActionState<Attack>>();
    assert!(attacks.just_pressed(Attack::Light));
    assert!(!attacks.pressed(Attack::Heavy));
}

#[test]
fn default_maps_still_infer_game_action() {
    let mut app = plain_app();
    app.insert_resource(ActionMap::default())
        .insert_resource(PlayerActionMap::default())
        .insert_resource(PlayerActionMap::new());
    app.update();
    assert!(app.world().contains_resource::<ActionMap>());
}

// Model detection

#[test]
fn model_comes_from_usb_ids_before_the_name() {
    let mut app = plain_app();
    let pad = app.world_mut().spawn_empty().id();
    connect_as(
        &mut app,
        pad,
        "Sony Interactive Entertainment Wireless Controller",
        Some((0x054c, 0x09cc)),
    );
    app.update();

    let found = detected(&app, pad);
    assert_eq!(found.map(|d| d.model), Some(ControllerModel::PS4));
    assert_eq!(
        found.map(|d| (d.vendor_id, d.product_id)),
        Some((0x054c, 0x09cc))
    );
}

#[test]
fn model_falls_back_to_the_name() {
    let mut app = plain_app();
    let no_ids = app.world_mut().spawn_empty().id();
    let unknown_ids = app.world_mut().spawn_empty().id();
    connect_as(&mut app, no_ids, "DualSense Controller", None);
    connect_as(
        &mut app,
        unknown_ids,
        "Xbox Series Pad",
        Some((0x1234, 0x5678)),
    );
    app.update();

    assert_eq!(
        detected(&app, no_ids).map(|d| d.model),
        Some(ControllerModel::PS5)
    );
    let found = detected(&app, unknown_ids);
    assert_eq!(found.map(|d| d.model), Some(ControllerModel::XboxSeriesXS));
    assert_eq!(found.map(|d| d.vendor_id), Some(0x1234));
}
