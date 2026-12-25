//! Regression tests for bugs found by the 0.7.0 audit, driven by the raw events Bevy
//! receives.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a panic is how a test fails"
)]

use bevy::input::gamepad::{
    GamepadButton as B, GamepadConnection, GamepadConnectionEvent, GamepadRumbleRequest,
    RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent,
};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseMotion};
use bevy::input::{ButtonState, InputPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use bevy_archie::action_modifiers::*;
use bevy_archie::haptics::*;
use bevy_archie::input_buffer::*;
use bevy_archie::prelude::*;
use bevy_archie::state_machine::StateTransitionEvent;
use bevy_archie::touchpad::*;
use std::time::Duration;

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

/// Connect a new gamepad and let it be assigned.
fn pad(app: &mut App) -> Entity {
    let pad = app.world_mut().spawn_empty().id();
    connect(app, pad);
    app.update();
    pad
}

fn actions(app: &App) -> &ActionState {
    app.world().resource::<ActionState>()
}

fn timed(ms: u64) -> App {
    let mut app = plain_app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        ms,
    )));
    app
}

fn btn(app: &mut App, pad: Entity, b: B, v: f32) {
    app.world_mut()
        .write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(
            pad, b, v,
        )));
}

fn axis(app: &mut App, pad: Entity, a: GamepadAxis, v: f32) {
    app.world_mut()
        .write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(
            pad, a, v,
        )));
}

#[derive(Resource)]
struct Log<T>(Vec<T>);
fn log<T: Message + Clone>(app: &mut App) {
    app.insert_resource(Log::<T>(vec![]));
    app.add_systems(Last, |mut r: MessageReader<T>, mut l: ResMut<Log<T>>| {
        for m in r.read() {
            l.0.push(m.clone());
        }
    });
}

fn got<T: Message + Clone>(app: &App) -> &Vec<T> {
    &app.world().resource::<Log<T>>().0
}

#[test]
fn combo_matches_in_order_pressed() {
    let mut b = InputBuffer::default();
    b.push(GameAction::Down, true);
    b.current_time = 0.1;
    b.push(GameAction::Primary, true);
    let w = Duration::from_millis(500);
    assert_eq!(
        (
            b.check_sequence(&[GameAction::Down, GameAction::Primary], w),
            b.check_sequence(&[GameAction::Primary, GameAction::Down], w)
        ),
        (true, false),
        "(forward, reversed)"
    );
}

#[test]
fn combo_window_is_enforced() {
    let mut b = InputBuffer::new(Duration::from_secs(10));
    b.current_time = 0.0;
    b.push(GameAction::Primary, true);
    b.current_time = 5.0;
    b.push(GameAction::Primary, true);
    assert!(
        !b.check_sequence(
            &[GameAction::Primary, GameAction::Primary],
            Duration::from_millis(100)
        ),
        "5s apart passes a 100ms window"
    );
}

#[test]
fn combo_fires_once() {
    let mut app = timed(16);
    log::<ComboDetected>(&mut app);
    app.world_mut()
        .resource_mut::<ComboRegistry>()
        .register(Combo::new("c", vec![GameAction::Confirm]));
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    for _ in 0..120 {
        app.update();
    }
    assert_eq!(got::<ComboDetected>(&app).len(), 1, "one press, 120 frames");
}

#[test]
fn release_reports_duration() {
    let mut app = timed(100);
    log::<ModifiedActionEvent>(&mut app);
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    for _ in 0..4 {
        app.update();
    }
    key(&mut app, KeyCode::Space, ButtonState::Released);
    app.update();
    let d = got::<ModifiedActionEvent>(&app)
        .iter()
        .find(|e| e.modifier == ActionModifier::Released)
        .map(|e| e.duration);
    assert!(d.unwrap() > 0.2, "{d:?}");
}

#[test]
fn vibration_can_be_disabled() {
    let mut app = timed(16);
    let p = pad(&mut app);
    app.add_message::<GamepadRumbleRequest>();
    log::<GamepadRumbleRequest>(&mut app);
    app.world_mut()
        .resource_mut::<ControllerConfig>()
        .vibration_enabled = false;
    app.world_mut()
        .write_message(RumbleRequest::new(p, 1.0, Duration::from_millis(500)));
    app.update();
    app.update();
    app.update();
    assert_eq!(got::<GamepadRumbleRequest>(&app).len(), 0);
}

#[test]
fn virtual_axis_mouse() {
    let mut app = plain_app();
    app.world_mut().resource_mut::<VirtualAxisBindings>().bind(
        GameAction::Custom1,
        VirtualAxis::new(
            VirtualButton::Key(KeyCode::KeyZ),
            VirtualButton::Mouse(MouseButton::Left),
        ),
    );
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Left,
        state: ButtonState::Pressed,
        window: Entity::PLACEHOLDER,
    });
    app.update();
    assert!(actions(&app).pressed(GameAction::Custom1));
}

#[test]
fn layout_is_auto_detected() {
    let mut app = plain_app();
    let p = app.world_mut().spawn_empty().id();
    connect_as(
        &mut app,
        p,
        "DualSense Wireless Controller",
        Some((0x054c, 0x0ce6)),
    );
    app.update();
    app.update();
    btn(&mut app, p, B::South, 1.0);
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<ControllerConfig>().layout(),
        ControllerLayout::PlayStation
    );
}

#[test]
fn tiny_mouse_motion_is_ignored() {
    let mut app = plain_app();
    key(&mut app, KeyCode::KeyA, ButtonState::Pressed);
    app.update();
    app.world_mut().write_message(MouseMotion {
        delta: Vec2::new(0.01, 0.0),
    });
    app.update();
    assert!(
        app.world().resource::<InputDeviceState>().using_keyboard(),
        "threshold is 1.0"
    );
}

#[test]
fn stick_zero_deadzone_not_nan() {
    let c = ControllerConfig {
        deadzone: 0.0,
        min_deadzone: 0.0,
        ..Default::default()
    };
    assert!(!c.apply_deadzone_2d(0.0, 0.0, true).is_nan());
}

#[test]
fn touch_joystick_down_is_down() {
    use bevy::input::touch::{TouchInput, TouchPhase};
    let mut app = plain_app();
    app.world_mut().spawn(Window::default());
    let j = app.world_mut().spawn(TouchJoystick::left()).id();
    let t = |app: &mut App, phase, y| {
        app.world_mut().write_message(TouchInput {
            phase,
            position: Vec2::new(100., y),
            window: Entity::PLACEHOLDER,
            force: None,
            id: 1,
        });
        app.update();
    };
    t(&mut app, TouchPhase::Started, 100.);
    t(&mut app, TouchPhase::Moved, 190.);
    let d = app
        .world()
        .get::<TouchJoystick>(j)
        .unwrap()
        .direction_4way();
    assert_eq!(format!("{d:?}"), "Down");
}

#[test]
fn profile_layout_applies() {
    let mut app = plain_app();
    {
        let mut r = app.world_mut().resource_mut::<ProfileRegistry>();
        r.auto_load = true;
        r.register(
            ControllerProfile::new("x", ControllerModel::PS5)
                .with_layout(ControllerLayout::PlayStation),
        );
    }
    let p = app.world_mut().spawn_empty().id();
    connect_as(&mut app, p, "x", Some((0x054c, 0x0ce6)));
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<ControllerConfig>().layout(),
        ControllerLayout::PlayStation
    );
}

#[test]
fn cursor_same_frame_click() {
    let mut app = plain_app();
    let p = pad(&mut app);
    log::<VirtualCursorClick>(&mut app);
    btn(&mut app, p, B::South, 1.0);
    btn(&mut app, p, B::South, 0.0);
    app.update();
    app.update();
    assert_eq!(got::<VirtualCursorClick>(&app).len(), 1);
}

#[test]
fn long_press_is_reported_once_even_after_release() {
    let mut app = timed(100);
    log::<ModifiedActionEvent>(&mut app);
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    for _ in 0..30 {
        app.update();
    }
    key(&mut app, KeyCode::Space, ButtonState::Released);
    app.update();
    let count = got::<ModifiedActionEvent>(&app)
        .iter()
        .filter(|e| e.modifier == ActionModifier::LongPress && e.action == GameAction::Confirm)
        .count();
    assert_eq!(count, 1);
}

#[test]
fn combo_can_be_repeated() {
    let mut app = timed(16);
    log::<ComboDetected>(&mut app);
    app.world_mut()
        .resource_mut::<ComboRegistry>()
        .register(Combo::new("c", vec![GameAction::Up, GameAction::Confirm]));
    for _ in 0..2 {
        for code in [KeyCode::KeyW, KeyCode::Space] {
            key(&mut app, code, ButtonState::Pressed);
            app.update();
            key(&mut app, code, ButtonState::Released);
            app.update();
        }
    }
    assert_eq!(got::<ComboDetected>(&app).len(), 2);
}

#[test]
fn combo_is_not_repeated_by_an_unrelated_press() {
    let mut app = timed(16);
    log::<ComboDetected>(&mut app);
    app.world_mut()
        .resource_mut::<ComboRegistry>()
        .register(Combo::new("c", vec![GameAction::Confirm]));
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    app.update();
    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    app.update();
    assert_eq!(got::<ComboDetected>(&app).len(), 1);
}

/// The strongest total Bevy would play, and when the last rumble ends, in frames.
fn play(app: &mut App, frames: u32, frame: Duration) -> (Vec<f32>, usize) {
    let mut cursor = bevy::ecs::message::MessageCursor::<GamepadRumbleRequest>::default();
    let mut live: Vec<(Duration, f32)> = vec![];
    let mut totals = vec![];
    let mut sent = 0;
    for i in 0..frames {
        app.update();
        let now = frame * i;
        live.retain(|(end, _)| *end > now);
        for m in cursor.read(app.world().resource::<Messages<GamepadRumbleRequest>>()) {
            sent += 1;
            match m {
                GamepadRumbleRequest::Add {
                    duration,
                    intensity,
                    ..
                } => live.push((now + *duration, intensity.strong_motor)),
                GamepadRumbleRequest::Stop { .. } => live.clear(),
            }
        }
        totals.push(live.iter().map(|(_, strength)| strength).sum());
    }
    (totals, sent)
}

#[test]
fn rumble_plays_at_the_requested_strength_and_length() {
    let mut app = timed(10);
    let p = pad(&mut app);
    app.world_mut()
        .write_message(RumbleRequest::new(p, 0.2, Duration::from_millis(500)));
    let (totals, sent) = play(&mut app, 80, Duration::from_millis(10));
    assert!(totals.iter().all(|t| *t <= 0.201), "{totals:?}");
    let active = totals.iter().filter(|t| **t > 0.19).count();
    assert!((49..=51).contains(&active), "{active}");
    assert!(
        sent <= 2,
        "a constant rumble is sent once, not every frame: {sent}"
    );
}

#[test]
fn explosion_fades_over_its_whole_duration() {
    let mut app = timed(10);
    let p = pad(&mut app);
    app.world_mut().write_message(RumbleRequest::with_pattern(
        p,
        RumblePattern::Explosion,
        1.0,
        Duration::from_secs(1),
    ));
    let (totals, _) = play(&mut app, 110, Duration::from_millis(10));
    assert!((totals[50] - 0.5).abs() < 0.05, "{}", totals[50]);
    assert!(totals[80] > 0.1);
    assert!(totals[105] < 0.001);
}

#[test]
fn vibration_intensity_scales_rumble() {
    let mut app = timed(10);
    let p = pad(&mut app);
    app.world_mut()
        .resource_mut::<ControllerConfig>()
        .vibration_intensity = 0.5;
    app.world_mut()
        .write_message(RumbleRequest::new(p, 0.8, Duration::from_millis(500)));
    let (totals, _) = play(&mut app, 5, Duration::from_millis(10));
    assert!((totals[3] - 0.4).abs() < 0.01);
}

#[test]
fn stopping_a_rumble_controller_stops_the_gamepad() {
    let mut app = timed(10);
    let p = pad(&mut app);
    app.world_mut()
        .write_message(RumbleRequest::new(p, 0.8, Duration::from_secs(5)));
    app.update();
    app.update();
    app.world_mut()
        .get_mut::<RumbleController>(p)
        .unwrap()
        .stop();
    log::<GamepadRumbleRequest>(&mut app);
    app.update();
    assert!(
        got::<GamepadRumbleRequest>(&app)
            .iter()
            .any(|r| matches!(r, GamepadRumbleRequest::Stop { .. }))
    );
}

#[cfg(feature = "virtual_keyboard")]
#[test]
fn virtual_keyboard_types_one_char() {
    use bevy_archie::virtual_keyboard::*;
    let mut app = plain_app();
    let p = pad(&mut app);
    app.world_mut().write_message(ShowVirtualKeyboard {
        keyboard: VirtualKeyboard::new("x"),
    });
    app.update();
    app.update();
    btn(&mut app, p, B::South, 1.0);
    app.update();
    assert_eq!(app.world().resource::<VirtualKeyboard>().value(), "1");
}

#[cfg(feature = "remapping")]
#[test]
fn remapping_a_button_keeps_the_stick_binding() {
    use bevy_archie::remapping::*;
    let mut app = plain_app();
    let p = pad(&mut app);
    app.world_mut()
        .write_message(StartRemapEvent::new(GameAction::Up));
    app.update();
    app.update();
    btn(&mut app, p, B::LeftThumb, 1.0);
    app.update();
    let map = app.world().resource::<ActionMap>();
    assert_eq!(
        map.primary_gamepad_button(GameAction::Up),
        Some(B::LeftThumb)
    );
    assert!(map.axis_bindings.contains_key(&GameAction::Up));
}

#[cfg(feature = "remapping")]
#[test]
fn saved_bindings_survive_serialization() {
    use bevy_archie::remapping::*;
    let mut map = ActionMap::default();
    map.gamepad_bindings
        .insert(GameAction::Confirm, vec![B::North]);
    let mut saved = SavedBindings::default();
    saved.save_from(&map);
    let json = serde_json::to_string(&saved).unwrap();
    let loaded: SavedBindings = serde_json::from_str(&json).unwrap();
    let mut restored = ActionMap::default();
    loaded.apply_to(&mut restored);
    assert_eq!(
        restored.primary_gamepad_button(GameAction::Confirm),
        Some(B::North)
    );
    assert!(restored.axis_bindings.contains_key(&GameAction::Up));
    assert!(
        serde_json::from_str::<SavedBindings>("{}")
            .unwrap()
            .gamepad
            .is_empty(),
        "files saved by 0.7.0"
    );
}

#[test]
fn pushing_a_stick_switches_device_but_holding_it_does_not() {
    let mut app = plain_app();
    let p = pad(&mut app);
    axis(&mut app, p, GamepadAxis::LeftStickX, 1.0);
    app.update();
    assert!(app.world().resource::<InputDeviceState>().using_gamepad());
    key(&mut app, KeyCode::KeyA, ButtonState::Pressed);
    app.update();
    app.update();
    assert!(app.world().resource::<InputDeviceState>().using_keyboard());
}

#[test]
fn an_idle_gamepad_does_not_freeze_the_cursor() {
    let mut app = timed(16);
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    app.world_mut().spawn((
        VirtualCursor::default(),
        Transform::default(),
        Visibility::Hidden,
    ));
    let (first, second) = (pad(&mut app), pad(&mut app));
    for idle in GamepadAxis::all() {
        app.world_mut()
            .get_mut::<Gamepad>(second)
            .unwrap()
            .analog_mut()
            .set(idle, 0.0);
    }
    axis(&mut app, first, GamepadAxis::RightStickX, 0.8);
    axis(&mut app, first, GamepadAxis::RightStickY, 0.8);
    for _ in 0..10 {
        app.update();
    }
    assert!(app.world().resource::<VirtualCursorState>().position.x > 0.0);
}

#[test]
fn app_layout_is_kept_until_the_gamepad_changes() {
    let mut app = plain_app();
    let p = app.world_mut().spawn_empty().id();
    connect_as(&mut app, p, "DualSense", Some((0x054c, 0x0ce6)));
    app.update();
    app.update();
    app.world_mut()
        .resource_mut::<ControllerConfig>()
        .current_layout = ControllerLayout::Nintendo;
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<ControllerConfig>().layout(),
        ControllerLayout::Nintendo
    );
}

#[test]
fn layout_detection_can_be_turned_off() {
    let mut app = plain_app();
    app.world_mut()
        .resource_mut::<ControllerConfig>()
        .auto_detect_layout = false;
    let p = app.world_mut().spawn_empty().id();
    connect_as(&mut app, p, "DualSense", Some((0x054c, 0x0ce6)));
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<ControllerConfig>().layout(),
        ControllerLayout::Xbox
    );
}

struct Pad {
    app: App,
    pad: Entity,
}
impl Pad {
    fn new() -> Self {
        let mut app = timed(16);
        let pad = pad(&mut app);
        log::<TouchpadGestureEvent>(&mut app);
        app.update();
        Self { app, pad }
    }
    fn at(&mut self, finger: usize, x: f32, on: bool) {
        self.app
            .world_mut()
            .get_mut::<TouchpadData>(self.pad)
            .unwrap()
            .set_finger(finger, x, 0.5, on);
    }
    fn frame(&mut self) {
        self.app.update();
    }
    fn gestures(&self) -> Vec<TouchpadGesture> {
        got::<TouchpadGestureEvent>(&self.app)
            .iter()
            .map(|e| e.gesture)
            .collect()
    }
}

#[test]
fn swipe_is_reported_once() {
    let mut t = Pad::new();
    for i in 0u8..12 {
        t.at(0, 0.06f32.mul_add(-f32::from(i), 0.9), true);
        t.frame();
    }
    t.at(0, 0.24, false);
    t.frame();
    t.frame();
    assert_eq!(t.gestures(), [TouchpadGesture::SwipeLeft]);
}

#[test]
fn slow_drag_is_not_a_swipe_or_tap() {
    let mut t = Pad::new();
    for i in 0u8..200 {
        t.at(0, 0.002f32.mul_add(f32::from(i), 0.1), true);
        t.frame();
    }
    t.at(0, 0.5, false);
    t.frame();
    assert_eq!(t.gestures(), []);
}

#[test]
fn taps_are_reported_on_release() {
    let mut t = Pad::new();
    t.at(0, 0.9, true);
    t.frame();
    t.frame();
    assert_eq!(t.gestures(), []);
    t.at(0, 0.9, false);
    t.frame();
    assert_eq!(t.gestures(), [TouchpadGesture::Tap]);
    t.at(0, 0.2, true);
    t.at(1, 0.8, true);
    t.frame();
    t.at(0, 0.2, false);
    t.frame();
    t.at(1, 0.8, false);
    t.frame();
    assert_eq!(
        t.gestures(),
        [TouchpadGesture::Tap, TouchpadGesture::TwoFingerTap]
    );
}

#[test]
fn holding_a_finger_still_is_not_a_tap() {
    let mut t = Pad::new();
    t.at(0, 0.9, true);
    for _ in 0..30 {
        t.frame();
    }
    t.at(0, 0.9, false);
    t.frame();
    assert_eq!(t.gestures(), []);
}

#[derive(States, Debug, Clone, PartialEq, Eq, Hash, Default)]
enum Screen {
    #[default]
    Game,
    Menu,
    Map,
}
#[test]
fn one_transition_event_when_two_actions_match() {
    let mut app = plain_app();
    app.init_state::<Screen>();
    app.insert_resource(
        StateMachineBuilder::<Screen, GameAction>::new()
            .on(Screen::Game, GameAction::Confirm, Screen::Menu)
            .on(Screen::Game, GameAction::Up, Screen::Map)
            .build(),
    );
    app.add_plugins(StateMachinePlugin::<Screen, GameAction>::default());
    log::<StateTransitionEvent<Screen>>(&mut app);
    app.update();
    key(&mut app, KeyCode::Space, ButtonState::Pressed);
    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    app.update();
    app.update();
    let events = got::<StateTransitionEvent<Screen>>(&app);
    assert_eq!(events.len(), 1);
    assert_eq!(&events[0].to, app.world().resource::<State<Screen>>().get());
}
