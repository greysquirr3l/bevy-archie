//! Guided test for a real controller.
//!
//! Walks through the behaviour that simulated input cannot fully prove, one check at a
//! time. Most checks pass or fail by themselves. For the ones only you can judge, such as
//! rumble strength, you answer with a key. The report is printed to the terminal.
//!
//! ```bash
//! cargo run --example hardware_test --features remapping
//! ```
//!
//! | Key | Does |
//! | --- | --- |
//! | Y / N | Answer yes or no |
//! | R | Restart the check |
//! | K | Skip the check, or go on after a failure |
//! | B | Go back one check |
//! | P | Play the rumble |
//!
//! Test one controller at a time.

#![allow(
    clippy::needless_pass_by_value,
    reason = "Bevy systems take their parameters by value"
)]

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_archie::action_modifiers::ModifiedActionEvent;
use bevy_archie::detection::{GamepadConnected, GamepadDisconnected, InputDeviceChanged};
use bevy_archie::multiplayer::AssignControllerRequest;
use bevy_archie::prelude::*;
use bevy_archie::remapping::{RemappingContext, SavedBindings};

/// Seconds a passed check stays on screen.
const PASS_PAUSE: f32 = 1.5;
/// Longest time from the first to the last input of the test combo.
const COMBO_WINDOW: f64 = 1.0;
/// How long to wait for a combo that should or should not arrive.
const COMBO_SETTLE: f64 = 0.4;
/// Frame time while testing taps shorter than a frame.
const SLOW_FRAME: Duration = Duration::from_millis(250);
/// The player a reconnecting controller has to go back to. Not the first free slot, which
/// it would get anyway.
const RECONNECT_PLAYER: PlayerId = PlayerId::new(2);

/// Buttons to press, with the action each one is bound to by default.
const BUTTONS: [(GamepadButton, GameAction); 14] = [
    (GamepadButton::South, GameAction::Confirm),
    (GamepadButton::East, GameAction::Cancel),
    (GamepadButton::West, GameAction::Primary),
    (GamepadButton::North, GameAction::Secondary),
    (GamepadButton::LeftTrigger, GameAction::LeftShoulder),
    (GamepadButton::RightTrigger, GameAction::RightShoulder),
    (GamepadButton::LeftTrigger2, GameAction::LeftTrigger),
    (GamepadButton::RightTrigger2, GameAction::RightTrigger),
    (GamepadButton::Select, GameAction::Select),
    (GamepadButton::Start, GameAction::Pause),
    (GamepadButton::DPadUp, GameAction::Up),
    (GamepadButton::DPadDown, GameAction::Down),
    (GamepadButton::DPadLeft, GameAction::Left),
    (GamepadButton::DPadRight, GameAction::Right),
];

const COMBO: [GameAction; 3] = [GameAction::Down, GameAction::Right, GameAction::Confirm];
const REVERSED: [GameAction; 3] = [GameAction::Confirm, GameAction::Right, GameAction::Down];

/// Where the cursor targets are, from the centre of the window (0) to its edge (1).
const TARGETS: [Vec2; 3] = [
    Vec2::new(0.1, -0.35),
    Vec2::new(0.8, -0.35),
    Vec2::new(0.45, -0.8),
];
const TARGET_SIZE: f32 = 80.0;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "bevy_archie hardware test".into(),
                resolution: (1280, 720).into(),
                // Keeps tiling window managers from shrinking it
                resizable: false,
                ..default()
            }),
            ..default()
        }))
        .add_plugins((ControllerPlugin::default(), HardwareTestPlugin))
        .add_systems(Startup, setup_screen)
        .add_systems(PostUpdate, (draw_guide, draw_live).after(CheckSet))
        .run();
}

/// The checks, without the screen.
struct HardwareTestPlugin;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
struct CheckSet;

impl Plugin for HardwareTestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Session>()
            .init_resource::<Progress>()
            .init_resource::<RumbleQueue>()
            .add_systems(Startup, register_combo)
            // After `Update`, so everything the crate reported this frame can be read.
            .add_systems(
                PostUpdate,
                (
                    handle_keys,
                    begin_check,
                    play_rumble,
                    (
                        check_buttons.run_if(testing(Check::Buttons)),
                        check_stick_takes_over.run_if(testing(Check::StickTakesOver)),
                        check_stick_threshold.run_if(testing(Check::StickThreshold)),
                        check_quick_tap.run_if(testing(Check::QuickTap)),
                        check_long_press.run_if(testing(Check::LongPress)),
                        check_combo.run_if(testing_combo),
                        check_cursor.run_if(testing(Check::Cursor)),
                        check_remapping.run_if(testing(Check::Remapping)),
                        check_reconnect.run_if(testing(Check::Reconnect)),
                    ),
                )
                    .chain()
                    .in_set(CheckSet),
            )
            .add_systems(Last, slow_down.run_if(testing(Check::QuickTap)));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Check {
    Model,
    Labels,
    Buttons,
    StickTakesOver,
    StickThreshold,
    QuickTap,
    LongPress,
    Combo,
    ComboReversed,
    ComboTooSlow,
    Cursor,
    RumbleStrength,
    RumbleSettings,
    RumbleFade,
    Remapping,
    Reconnect,
}

impl Check {
    const ALL: [Self; 16] = [
        Self::Model,
        Self::Labels,
        Self::Buttons,
        Self::StickTakesOver,
        Self::StickThreshold,
        Self::QuickTap,
        Self::LongPress,
        Self::Combo,
        Self::ComboReversed,
        Self::ComboTooSlow,
        Self::Cursor,
        Self::RumbleStrength,
        Self::RumbleSettings,
        Self::RumbleFade,
        Self::Remapping,
        Self::Reconnect,
    ];

    const fn title(self) -> &'static str {
        match self {
            Self::Model => "Controller model",
            Self::Labels => "Button names",
            Self::Buttons => "Every button, without lag",
            Self::StickTakesOver => "Stick takes over from mouse",
            Self::StickThreshold => "Stick near its threshold",
            Self::QuickTap => "Tap shorter than a frame",
            Self::LongPress => "Long press",
            Self::Combo => "Combo",
            Self::ComboReversed => "Combo in reverse",
            Self::ComboTooSlow => "Combo too slowly",
            Self::Cursor => "Virtual cursor",
            Self::RumbleStrength => "Rumble strength",
            Self::RumbleSettings => "Rumble settings",
            Self::RumbleFade => "Rumble fade",
            Self::Remapping => "Remapping and saving",
            Self::Reconnect => "Unplug and reconnect",
        }
    }

    /// Whether you have to answer, because the app cannot see or feel the result.
    const fn needs_answer(self) -> bool {
        matches!(
            self,
            Self::Model
                | Self::Labels
                | Self::RumbleStrength
                | Self::RumbleSettings
                | Self::RumbleFade
        )
    }

    const fn is_rumble(self) -> bool {
        matches!(
            self,
            Self::RumbleStrength | Self::RumbleSettings | Self::RumbleFade
        )
    }

    const fn instructions(self) -> &'static str {
        match self {
            Self::Model => {
                "Look at the Model and Layout shown for your controller.\n\nDo they match your controller?"
            }
            Self::Labels => {
                "Press the face buttons, shoulders and triggers one at a time.\n\n\
                 Does the name shown under Pressed match what is printed on each one?"
            }
            Self::Buttons => {
                "Press each button listed below once.\n\n\
                 Skip this if your controller does not have them all."
            }
            Self::StickTakesOver => {
                "Move the mouse and stop. Then push either stick all the way.\n\
                 Do not press any buttons."
            }
            Self::StickThreshold => {
                "Push the left stick slowly to the right until the marker reaches the 0.50\n\
                 line. Wobble it slightly back and forth across the line several times,\n\
                 then let go."
            }
            Self::QuickTap => {
                "The app now runs at 4 frames per second on purpose.\n\
                 Tap the bottom face button as briefly as you can, several times."
            }
            Self::LongPress => "Hold the bottom face button for about 2 seconds, then let go.",
            Self::Combo => {
                "On the D-pad press Down, then Right, then the bottom face button.\n\
                 Do it within 1 second."
            }
            Self::ComboReversed => {
                "Now the other way round: bottom face button, then Right, then Down.\n\
                 Do it within 1 second. The combo must not fire."
            }
            Self::ComboTooSlow => {
                "Press Down, Right, bottom face button again, but slowly: take about\n\
                 2 seconds in total. The combo must not fire."
            }
            Self::Cursor => {
                "Move the white cursor with the right stick.\n\
                 Click all three squares with the bottom face button."
            }
            Self::RumbleStrength => {
                "Press P to play three buzzes at 25%, 50% and 100%.\n\n\
                 Is each one clearly stronger than the last, and the first one gentle?"
            }
            Self::RumbleSettings => {
                "Press P. Three buzzes are requested at full strength, but with these settings:\n\
                 1. vibration_intensity = 1.0\n\
                 2. vibration_intensity = 0.3\n\
                 3. vibration_enabled = false\n\n\
                 Did you feel a strong one, a weak one, and then nothing?"
            }
            Self::RumbleFade => {
                "Press P to play a 3 second explosion.\n\nDid it fade smoothly down to nothing?"
            }
            Self::Remapping => "",
            Self::Reconnect => {
                "Hold the bottom face button and keep holding it while you unplug the\n\
                 controller or switch it off. Then connect it again.\n\n\
                 Skip this if it uses a wireless dongle that stays connected."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    Pass,
    Fail(String),
    Skipped,
}

impl Outcome {
    const fn label(&self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail(_) => "FAIL",
            Self::Skipped => "skipped",
        }
    }
}

/// Which check is running, and the results so far.
#[derive(Resource, Default)]
struct Session {
    index: usize,
    outcomes: [Option<Outcome>; Check::ALL.len()],
    /// Seconds until the next check, after a pass.
    pause: Option<f32>,
    /// Set until the current check has been prepared.
    begin: bool,
    started: bool,
    reported: bool,
}

impl Session {
    fn check(&self) -> Option<Check> {
        Check::ALL.get(self.index).copied()
    }

    fn outcome(&self) -> Option<&Outcome> {
        self.outcomes.get(self.index).and_then(Option::as_ref)
    }

    /// The check that is waiting for input, if it has no result yet.
    fn running(&self) -> Option<Check> {
        self.check()
            .filter(|_| self.started && !self.begin && self.outcome().is_none())
    }

    fn finish(&mut self, outcome: Outcome) {
        let Some(check) = self.check() else {
            return;
        };
        match &outcome {
            Outcome::Fail(why) => info!("{}: FAIL ({why})", check.title()),
            other => info!("{}: {}", check.title(), other.label()),
        }
        self.pause = (outcome == Outcome::Pass).then_some(PASS_PAUSE);
        if let Some(slot) = self.outcomes.get_mut(self.index) {
            *slot = Some(outcome);
        }
    }

    fn fail(&mut self, why: impl Into<String>) {
        self.finish(Outcome::Fail(why.into()));
    }

    fn go_to(&mut self, index: usize) {
        self.index = index.min(Check::ALL.len());
        self.pause = None;
        self.begin = true;
        if let Some(slot) = self.outcomes.get_mut(self.index) {
            *slot = None;
            self.reported = false;
        }
    }
}

fn testing(check: Check) -> impl FnMut(Res<Session>) -> bool + Clone {
    move |session| session.running() == Some(check)
}

fn testing_combo(session: Res<Session>) -> bool {
    matches!(
        session.running(),
        Some(Check::Combo | Check::ComboReversed | Check::ComboTooSlow)
    )
}

/// What the current check has seen. Cleared when a check starts.
#[derive(Resource, Default)]
struct Progress {
    /// Shown below the instructions.
    note: String,
    seen: BTreeSet<GamepadButton>,
    /// Good results so far, for checks that need several.
    count: u32,

    // Sticks
    mouse_still_for: f32,
    stick_armed: bool,
    stick_pushed_for: f32,
    last_x: f32,
    held: bool,
    crossings: u32,
    expected: u32,
    presses: u32,

    // Long press and combos
    pressed_at: Option<f64>,
    long_presses: u32,
    history: Vec<(GameAction, f64)>,
    attempt_at: Option<f64>,
    combos: u32,

    // Cursor
    clicked: [bool; TARGETS.len()],

    // Remapping
    remapped: Option<GamepadButton>,
    conflict_seen: bool,

    // Reconnecting
    /// Seconds since the button was last seen held.
    held_ago: Option<f32>,
    dropped_for: Option<f32>,
    returned_for: Option<f32>,
}

/// The controller being tested.
#[derive(SystemParam)]
struct Pad<'w, 's> {
    devices: Res<'w, InputDeviceState>,
    gamepads: Query<
        'w,
        's,
        (
            Entity,
            &'static Gamepad,
            Option<&'static Name>,
            Option<&'static DetectedController>,
        ),
    >,
}

type PadItem<'a> = (
    Entity,
    &'a Gamepad,
    Option<&'a Name>,
    Option<&'a DetectedController>,
);

impl Pad<'_, '_> {
    fn get(&self) -> Option<PadItem<'_>> {
        let entity = self
            .devices
            .active_gamepad()
            .or(self.devices.primary_gamepad)?;
        self.gamepads.get(entity).ok()
    }
}

fn register_combo(mut registry: ResMut<ComboRegistry>, mut session: ResMut<Session>) {
    registry.register(
        Combo::new("test", COMBO.to_vec()).with_window(Duration::from_secs_f64(COMBO_WINDOW)),
    );
    session.started = true;
    session.begin = true;
}

fn handle_keys(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    pad: Pad,
    mut session: ResMut<Session>,
    mut rumble: ResMut<RumbleQueue>,
) {
    if let Some(left) = session.pause {
        let left = left - time.delta_secs();
        session.pause = Some(left);
        if left <= 0.0 {
            let next = session.index + 1;
            session.go_to(next);
        }
    }

    let index = session.index;
    if keys.just_pressed(KeyCode::KeyB) {
        session.go_to(index.saturating_sub(1));
        return;
    }
    let Some(check) = session.check() else {
        return;
    };
    if keys.just_pressed(KeyCode::KeyR) {
        session.go_to(index);
    } else if keys.just_pressed(KeyCode::KeyK) {
        if session.outcome().is_none() {
            session.finish(Outcome::Skipped);
        }
        session.go_to(index + 1);
    } else if session.running().is_some() && check.needs_answer() && pad.get().is_some() {
        if check.is_rumble() && keys.just_pressed(KeyCode::KeyP) {
            rumble.play(check);
        } else if check.is_rumble() && !rumble.finished() {
            // Nothing to answer until the rumble has been played
        } else if keys.just_pressed(KeyCode::KeyY) {
            session.finish(Outcome::Pass);
        } else if keys.just_pressed(KeyCode::KeyN) {
            session.fail("answered no");
        }
    }
}

/// Prepare the check that is about to run, undoing anything an earlier one changed.
#[expect(
    clippy::too_many_arguments,
    reason = "resets every resource the checks touch"
)]
fn begin_check(
    mut commands: Commands,
    mut session: ResMut<Session>,
    mut progress: ResMut<Progress>,
    mut rumble: ResMut<RumbleQueue>,
    mut config: ResMut<ControllerConfig>,
    mut action_map: ResMut<ActionMap>,
    mut buffer: ResMut<InputBuffer>,
    mut remapping: ResMut<RemappingContext>,
    mut start_remap: MessageWriter<StartRemapEvent>,
    mut assign: MessageWriter<AssignControllerRequest>,
    playfield: Query<Entity, With<Playfield>>,
    window: Single<&Window, With<PrimaryWindow>>,
    pad: Pad,
) {
    if !session.begin {
        return;
    }
    let Some(check) = session.check() else {
        session.begin = false;
        clear_playfield(&mut commands, &playfield);
        if !session.reported {
            session.reported = true;
            println!("{}", report(&session, pad.get()));
        }
        return;
    };
    let Some((gamepad, ..)) = pad.get() else {
        // Wait for a controller
        return;
    };
    session.begin = false;

    *progress = Progress::default();
    *rumble = RumbleQueue::default();
    *action_map = ActionMap::default();
    let defaults = ControllerConfig::default();
    config.vibration_enabled = defaults.vibration_enabled;
    config.vibration_intensity = defaults.vibration_intensity;
    // Keep inputs for longer than the combo allows, so its own time limit is what counts
    *buffer = InputBuffer::new(Duration::from_secs(5));
    remapping.cancel();
    clear_playfield(&mut commands, &playfield);

    match check {
        Check::Cursor => spawn_playfield(&mut commands, window.size() / 2.0),
        Check::Remapping => {
            start_remap.write(StartRemapEvent::with_timeout(GameAction::Up, 120.0));
        }
        Check::Reconnect => {
            assign.write(AssignControllerRequest {
                gamepad,
                player: RECONNECT_PLAYER,
            });
        }
        _ => {}
    }
}

fn check_buttons(
    pad: Pad,
    actions: Res<ActionState>,
    config: Res<ControllerConfig>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    let Some((_, gamepad, ..)) = pad.get() else {
        return;
    };
    for (button, action) in BUTTONS {
        if gamepad.just_pressed(button) {
            if !actions.just_pressed(action) {
                let name = config.layout().button_name(button);
                session.fail(format!(
                    "{name} was pressed, but {} was not reported in the same frame",
                    action.display_name()
                ));
                return;
            }
            progress.seen.insert(button);
        }
    }

    let missing: Vec<_> = BUTTONS
        .iter()
        .filter(|(button, _)| !progress.seen.contains(button))
        .map(|(button, _)| config.layout().button_name(*button))
        .collect();
    if missing.is_empty() {
        session.finish(Outcome::Pass);
    }
    progress.note = format!("Still to press: {}", missing.join(", "));
}

fn check_stick_takes_over(
    pad: Pad,
    time: Res<Time>,
    mut motion: MessageReader<MouseMotion>,
    mut changes: MessageReader<InputDeviceChanged>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    let Some((_, gamepad, ..)) = pad.get() else {
        return;
    };
    if motion.read().next().is_some() {
        progress.mouse_still_for = 0.0;
    } else {
        progress.mouse_still_for += time.delta_secs();
    }

    let took_over = changes
        .read()
        .any(|change| change.previous.is_mouse() && change.current.is_gamepad());
    if took_over {
        if gamepad.get_just_pressed().next().is_none() {
            session.finish(Outcome::Pass);
        } else {
            progress.stick_armed = false;
            progress.note = "That was a button. Move the mouse and try again.".into();
        }
        return;
    }

    let stick = gamepad
        .left_stick()
        .length()
        .max(gamepad.right_stick().length());
    if !pad.devices.using_mouse() {
        progress.stick_armed = false;
        progress.stick_pushed_for = 0.0;
    } else if stick < 0.1 && progress.mouse_still_for > 0.2 {
        progress.stick_armed = true;
        progress.stick_pushed_for = 0.0;
        progress.note = "Mouse in use. Now push a stick.".into();
    } else if progress.stick_armed && stick > 0.6 {
        progress.stick_pushed_for += time.delta_secs();
        if progress.mouse_still_for < progress.stick_pushed_for {
            progress.stick_armed = false;
            progress.note = "The mouse moved too. Let go of both and try again.".into();
        } else if progress.stick_pushed_for > 0.3 {
            session.fail("the stick was pushed, but the mouse stayed the active device");
        }
    }
}

fn check_stick_threshold(
    pad: Pad,
    actions: Res<ActionState>,
    action_map: Res<ActionMap>,
    config: Res<ControllerConfig>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    let Some((_, gamepad, ..)) = pad.get() else {
        return;
    };
    let Some(press_at) = action_map
        .axis_bindings
        .get(&GameAction::Right)
        .and_then(|bindings| bindings.first())
        .map(|(_, _, threshold)| *threshold)
    else {
        return;
    };
    let release_at = config.axis_release_threshold(press_at);
    let x = gamepad.get(GamepadAxis::LeftStickX).unwrap_or(0.0);

    if x > press_at && progress.last_x <= press_at {
        progress.crossings += 1;
    }
    let held = x > press_at || (progress.held && x > release_at);
    if held && !progress.held {
        progress.expected += 1;
    }
    progress.held = held;
    progress.last_x = x;
    if actions.just_pressed(GameAction::Right) && !gamepad.just_pressed(GamepadButton::DPadRight) {
        progress.presses += 1;
    }

    progress.note = format!(
        "{}\n\nLine crossings: {}   Presses reported: {}\nPresses at {press_at:.2}, \
         lets go at {release_at:.2}.",
        gauge(x, release_at, press_at),
        progress.crossings,
        progress.presses,
    );

    if progress.presses != progress.expected {
        session.fail(format!(
            "expected {} presses for this movement, got {}",
            progress.expected, progress.presses
        ));
    } else if x < 0.1 && progress.crossings >= progress.expected + 3 {
        session.finish(Outcome::Pass);
    }
}

/// A line from 0 to 1 with the stick on it, as text.
fn gauge(value: f32, release_at: f32, press_at: f32) -> String {
    const CELLS: u8 = 50;
    let at = |cell: u8, point: f32| {
        let left = f32::from(cell) / f32::from(CELLS);
        let right = f32::from(cell + 1) / f32::from(CELLS);
        (left..right).contains(&point)
    };
    let value = value.clamp(0.0, 0.999);
    let line: String = (0..CELLS)
        .map(|cell| {
            if at(cell, value) {
                '#'
            } else if at(cell, press_at) || at(cell, release_at) {
                '|'
            } else {
                '-'
            }
        })
        .collect();
    format!("[{line}] {value:.2}")
}

/// Make frames long enough for a tap to start and end within one.
fn slow_down() {
    std::thread::sleep(SLOW_FRAME);
}

fn check_quick_tap(
    pad: Pad,
    actions: Res<ActionState>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    let Some((_, gamepad, ..)) = pad.get() else {
        return;
    };
    let button = GamepadButton::South;
    if !gamepad.just_pressed(button) {
        return;
    }
    if !gamepad.just_released(button) || gamepad.pressed(button) {
        progress.note = format!("{} of 3. That one was too long.", progress.count);
        return;
    }

    let action = GameAction::Confirm;
    if actions.just_pressed(action) && actions.just_released(action) && !actions.pressed(action) {
        progress.count += 1;
        progress.note = format!("{} of 3.", progress.count);
        if progress.count >= 3 {
            session.finish(Outcome::Pass);
        }
    } else {
        session.fail("a tap within one frame did not report both a press and a release");
    }
}

fn check_long_press(
    actions: Res<ActionState>,
    time: Res<Time>,
    mut events: MessageReader<ModifiedActionEvent>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    use bevy_archie::prelude::ActionModifier::{LongPress, Released};

    let action = GameAction::Confirm;
    let now = time.elapsed_secs_f64();
    if actions.just_pressed(action) {
        progress.pressed_at = Some(now);
        progress.long_presses = 0;
    }

    let mut reported = None;
    for event in events.read().filter(|event| event.action == action) {
        match event.modifier {
            LongPress => progress.long_presses += 1,
            Released => reported = Some(f64::from(event.duration)),
            _ => {}
        }
    }

    let Some(pressed_at) = progress.pressed_at else {
        return;
    };
    let held = now - pressed_at;
    progress.note = format!(
        "Held for {held:.1} s, long presses reported: {}",
        progress.long_presses
    );
    if progress.long_presses > 1 {
        session.fail("the long press was reported more than once");
    } else if actions.just_released(action) {
        progress.pressed_at = None;
        if held < 1.5 {
            progress.note = format!("Held for {held:.1} s. Hold it a little longer.");
        } else if progress.long_presses == 0 {
            session.fail(format!("held for {held:.1} s, but no long press reported"));
        } else if reported.is_some_and(|duration| (duration - held).abs() < 0.05) {
            session.finish(Outcome::Pass);
        } else {
            session.fail(format!(
                "held for {held:.2} s, but the release reported {reported:?}"
            ));
        }
    }
}

fn check_combo(
    actions: Res<ActionState>,
    time: Res<Time>,
    mut detected: MessageReader<ComboDetected>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    let Some(check) = session.running() else {
        return;
    };
    let sequence = if check == Check::ComboReversed {
        REVERSED
    } else {
        COMBO
    };
    let now = time.elapsed_secs_f64();

    for action in GameAction::all() {
        if actions.just_pressed(*action) {
            progress.history.push((*action, now));
        }
    }
    let extra = progress.history.len().saturating_sub(sequence.len());
    progress.history.drain(..extra);

    let performed = progress
        .history
        .iter()
        .map(|(action, _)| *action)
        .eq(sequence);
    if performed && actions.just_pressed(sequence[2]) {
        progress.attempt_at = Some(now);
        progress.combos = 0;
    }
    // The registry is also checked for each player; count only the shared input
    let fired = detected.read().filter(|combo| combo.player.is_none());
    progress.combos += u32::try_from(fired.count()).unwrap_or(u32::MAX);

    if progress.attempt_at.is_none() {
        let names: Vec<_> = progress
            .history
            .iter()
            .map(|(action, _)| action.display_name())
            .collect();
        progress.note = format!("Last inputs: {}", names.join(", "));
    }
    let Some(attempt_at) = progress.attempt_at else {
        return;
    };
    if now - attempt_at < COMBO_SETTLE {
        return;
    }
    progress.attempt_at = None;
    let first = progress.history.first().map_or(attempt_at, |(_, at)| *at);
    let took = attempt_at - first;
    let combos = progress.combos;
    progress.combos = 0;

    let in_time = took <= COMBO_WINDOW;
    match (check, in_time) {
        (Check::ComboTooSlow, true) => {
            progress.note = format!("That took {took:.1} s. Go slower.");
        }
        (Check::Combo | Check::ComboReversed, false) => {
            progress.note = format!("That took {took:.1} s. Go faster.");
        }
        (Check::Combo, true) if combos != 1 => {
            session.fail(format!(
                "performed in {took:.2} s, but fired {combos} times"
            ));
        }
        (Check::ComboReversed | Check::ComboTooSlow, _) if combos != 0 => {
            session.fail(format!("performed in {took:.2} s, but the combo fired"));
        }
        _ => session.finish(Outcome::Pass),
    }
}

/// Everything that belongs to the virtual cursor check.
#[derive(Component)]
struct Playfield;

#[derive(Component)]
struct Target(usize);

fn spawn_playfield(commands: &mut Commands, half_window: Vec2) {
    for (index, position) in TARGETS.into_iter().enumerate() {
        commands.spawn((
            Playfield,
            Target(index),
            Sprite::from_color(Color::srgb(0.8, 0.3, 0.3), Vec2::splat(TARGET_SIZE)),
            Transform::from_translation((position * half_window).extend(0.0)),
        ));
    }
    commands.spawn((
        Playfield,
        VirtualCursor::default(),
        Sprite::from_color(Color::WHITE, Vec2::splat(16.0)),
        Transform::from_xyz(0.0, 0.0, 10.0),
        Visibility::Hidden,
    ));
}

fn clear_playfield(commands: &mut Commands, playfield: &Query<Entity, With<Playfield>>) {
    for entity in playfield {
        commands.entity(entity).despawn();
    }
}

fn check_cursor(
    mut clicks: MessageReader<VirtualCursorClick>,
    mut targets: Query<(&Target, &Transform, &mut Sprite)>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    for click in clicks.read() {
        if !click.position.is_finite() {
            session.fail("the cursor has no valid position");
            return;
        }
        for (target, transform, mut sprite) in &mut targets {
            let offset = (click.position - transform.translation.truncate()).abs();
            if offset.max_element() <= TARGET_SIZE / 2.0
                && let Some(clicked) = progress.clicked.get_mut(target.0)
            {
                *clicked = true;
                sprite.color = Color::srgb(0.3, 0.8, 0.3);
            }
        }
    }

    let clicked = progress.clicked.iter().filter(|clicked| **clicked).count();
    progress.note = format!("{clicked} of {} clicked.", TARGETS.len());
    if clicked == TARGETS.len() {
        session.finish(Outcome::Pass);
    }
}

/// One rumble to play, with the settings to play it under.
struct Buzz {
    /// Seconds after pressing P.
    at: f32,
    strength: f32,
    seconds: f32,
    pattern: Option<RumblePattern>,
    vibration_intensity: f32,
    vibration_enabled: bool,
}

impl Buzz {
    const fn new(at: f32, strength: f32) -> Self {
        Self {
            at,
            strength,
            seconds: 1.0,
            pattern: None,
            vibration_intensity: 1.0,
            vibration_enabled: true,
        }
    }
}

/// Rumbles waiting to be played.
#[derive(Resource, Default)]
struct RumbleQueue {
    waiting: Vec<Buzz>,
    elapsed: f32,
    ends_at: f32,
    played: u32,
}

impl RumbleQueue {
    fn play(&mut self, check: Check) {
        let waiting = match check {
            Check::RumbleStrength => vec![
                Buzz::new(0.0, 0.25),
                Buzz::new(1.8, 0.5),
                Buzz::new(3.6, 1.0),
            ],
            Check::RumbleSettings => vec![
                Buzz::new(0.0, 1.0),
                Buzz {
                    vibration_intensity: 0.3,
                    ..Buzz::new(1.8, 1.0)
                },
                Buzz {
                    vibration_enabled: false,
                    ..Buzz::new(3.6, 1.0)
                },
            ],
            Check::RumbleFade => vec![Buzz {
                seconds: 3.0,
                pattern: Some(RumblePattern::Explosion),
                ..Buzz::new(0.0, 1.0)
            }],
            _ => Vec::new(),
        };
        *self = Self {
            ends_at: waiting
                .iter()
                .map(|buzz| buzz.at + buzz.seconds)
                .fold(0.0, f32::max),
            waiting,
            ..default()
        };
    }

    /// Whether everything has been played at least once.
    fn finished(&self) -> bool {
        self.played > 0 && self.waiting.is_empty() && self.elapsed >= self.ends_at
    }
}

fn play_rumble(
    pad: Pad,
    time: Res<Time>,
    session: Res<Session>,
    mut queue: ResMut<RumbleQueue>,
    mut config: ResMut<ControllerConfig>,
    mut requests: MessageWriter<RumbleRequest>,
    mut progress: ResMut<Progress>,
) {
    if !session.running().is_some_and(Check::is_rumble) {
        return;
    }
    let Some((gamepad, ..)) = pad.get() else {
        return;
    };
    while queue
        .waiting
        .first()
        .is_some_and(|buzz| buzz.at <= queue.elapsed)
    {
        let buzz = queue.waiting.remove(0);
        config.vibration_intensity = buzz.vibration_intensity;
        config.vibration_enabled = buzz.vibration_enabled;
        let mut request = RumbleRequest::new(
            gamepad,
            buzz.strength,
            Duration::from_secs_f32(buzz.seconds),
        );
        request.pattern = buzz.pattern;
        requests.write(request);
        queue.played += 1;
        progress.note = format!("Playing {}", queue.played);
    }
    if queue.finished() {
        progress.note = "Done. Press P to play it again, or answer Y or N.".into();
    }
    queue.elapsed += time.delta_secs();
}

fn check_remapping(
    pad: Pad,
    actions: Res<ActionState>,
    action_map: Res<ActionMap>,
    config: Res<ControllerConfig>,
    mut events: MessageReader<RemapEvent>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    let Some((_, gamepad, ..)) = pad.get() else {
        return;
    };
    let layout = config.layout();

    for event in events.read() {
        match event {
            RemapEvent::Conflict { .. } => progress.conflict_seen = true,
            RemapEvent::Success { button, .. } if !progress.conflict_seen => {
                session.fail(format!(
                    "{} was already in use, but was accepted",
                    layout.button_name(*button)
                ));
                return;
            }
            RemapEvent::Success { button, .. } => {
                if let Err(why) = saves_and_loads(&action_map) {
                    session.fail(why);
                    return;
                }
                progress.remapped = Some(*button);
            }
            RemapEvent::Swapped { .. } => {}
            RemapEvent::Cancelled { .. } => {
                session.fail("cancelled with the right face button or Escape");
                return;
            }
            RemapEvent::TimedOut { .. } => {
                session.fail("no button was chosen in time");
                return;
            }
        }
    }

    if let Some(button) = progress.remapped {
        progress.note = format!(
            "3. Up is now on {}, and saving and loading worked.\n   Push the left stick up: it \
             must still work.",
            layout.button_name(button)
        );
        if gamepad.get(GamepadAxis::LeftStickY).unwrap_or(0.0) > 0.7 {
            if actions.pressed(GameAction::Up) {
                session.finish(Outcome::Pass);
            } else {
                session.fail("the left stick no longer triggers Up after remapping");
            }
        }
    } else if progress.conflict_seen {
        progress.note =
            "2. Refused, as it should be.\n   Now click the left stick, which is free, \
                         to use it for Up."
                .into();
    } else {
        progress.note = "1. Choose a new button for Up. First press the bottom face button.\n   \
                         It is already in use, so it must be refused."
            .into();
    }
}

/// Save the bindings to JSON, load them into a fresh map and compare.
fn saves_and_loads(action_map: &ActionMap) -> Result<(), String> {
    let mut saved = SavedBindings::default();
    saved.save_from(action_map);
    let json = serde_json::to_string(&saved).map_err(|error| format!("saving failed: {error}"))?;
    let loaded: SavedBindings =
        serde_json::from_str(&json).map_err(|error| format!("loading failed: {error}"))?;

    let mut restored = ActionMap::default();
    loaded.apply_to(&mut restored);
    if restored.gamepad_bindings == action_map.gamepad_bindings {
        Ok(())
    } else {
        Err("the loaded buttons differ from the saved ones".into())
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "watches both connection events and what they lead to"
)]
fn check_reconnect(
    pad: Pad,
    time: Res<Time>,
    actions: Res<ActionState>,
    ownership: Res<ControllerOwnership>,
    mut lost: MessageReader<GamepadDisconnected>,
    mut found: MessageReader<GamepadConnected>,
    mut progress: ResMut<Progress>,
    mut session: ResMut<Session>,
) {
    if lost.read().next().is_some() {
        progress.dropped_for = Some(0.0);
        progress.returned_for = None;
    }
    if found.read().next().is_some() && progress.dropped_for.is_some() {
        progress.returned_for = Some(0.0);
    }

    let Some(dropped_for) = progress.dropped_for else {
        let holding = actions.pressed(GameAction::Confirm);
        progress.held_ago = if holding {
            Some(0.0)
        } else {
            // Some controllers let go of everything just before they disconnect
            progress
                .held_ago
                .map(|ago| ago + time.delta_secs())
                .filter(|ago| *ago < 1.0)
        };
        progress.note = if holding {
            "Holding. Now unplug it or switch it off.".into()
        } else {
            "Waiting for you to hold the button.".into()
        };
        return;
    };
    progress.dropped_for = Some(dropped_for + time.delta_secs());

    if let Some(returned_for) = progress.returned_for {
        // Give the crate a moment to assign it
        progress.returned_for = Some(returned_for + time.delta_secs());
        if returned_for < 0.5 {
            return;
        }
        let owner = pad
            .get()
            .and_then(|(gamepad, ..)| ownership.get_owner(gamepad));
        if owner != Some(RECONNECT_PLAYER) {
            session.fail(format!(
                "it belonged to player {}, but came back as {}",
                RECONNECT_PLAYER.id() + 1,
                owner.map_or_else(
                    || "nobody's".into(),
                    |player| format!("player {}", player.id() + 1)
                )
            ));
        } else if progress.held_ago.is_some() {
            session.finish(Outcome::Pass);
        } else {
            progress.dropped_for = None;
            progress.returned_for = None;
        }
    } else if dropped_for > 0.2 && actions.pressed(GameAction::Confirm) {
        session.fail("the held button stayed pressed after disconnecting");
    } else {
        progress.note = "Disconnected. Now connect it again.".into();
    }
}

/// The results as Markdown, for pasting into an issue.
fn report(session: &Session, pad: Option<PadItem>) -> String {
    let mut text = format!(
        "\n## bevy_archie {} hardware test ({})\n\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    if let Some((_, _, name, detected)) = pad {
        let _ = writeln!(text, "{}\n", describe(name, detected));
    }
    text.push_str("| Check | Result | Details |\n| --- | --- | --- |\n");
    for (check, outcome) in Check::ALL.iter().zip(&session.outcomes) {
        let label = outcome.as_ref().map_or("not run", Outcome::label);
        let why = match outcome {
            Some(Outcome::Fail(why)) => why.as_str(),
            _ => "",
        };
        let _ = writeln!(text, "| {} | {label} | {why} |", check.title());
    }
    text
}

fn describe(name: Option<&Name>, detected: Option<&DetectedController>) -> String {
    let name = name.map_or("Unnamed controller", Name::as_str);
    detected.map_or_else(
        || name.to_owned(),
        |detected| {
            format!(
                "{name}\nModel: {:?}   USB ID: {:04x}:{:04x}",
                detected.model, detected.vendor_id, detected.product_id
            )
        },
    )
}

#[derive(Component)]
struct GuideText;

#[derive(Component)]
struct LiveText;

fn setup_screen(mut commands: Commands) {
    commands.spawn(Camera2d);
    let panel = |width: f32| {
        (
            Text::default(),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            Node {
                width: px(width),
                max_width: percent(100),
                ..default()
            },
        )
    };
    // Side by side, or below each other in a narrow window
    commands.spawn((
        Node {
            width: percent(100),
            padding: UiRect::all(px(16)),
            column_gap: px(32),
            row_gap: px(16),
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::FlexStart,
            align_content: AlignContent::FlexStart,
            ..default()
        },
        children![(GuideText, panel(700.0)), (LiveText, panel(480.0))],
    ));
}

fn draw_guide(
    session: Res<Session>,
    progress: Res<Progress>,
    pad: Pad,
    mut text: Single<&mut Text, With<GuideText>>,
) {
    let mut out = String::new();
    if let Some(check) = session.check() {
        let _ = writeln!(
            out,
            "{} of {}: {}\n",
            session.index + 1,
            Check::ALL.len(),
            check.title()
        );
        if pad.get().is_none() && check != Check::Reconnect {
            out.push_str("Connect a controller and press a button on it.\n");
        } else {
            let _ = writeln!(out, "{}\n\n{}\n", check.instructions(), progress.note);
        }
        match session.outcome() {
            Some(Outcome::Pass) => out.push_str("PASS\n"),
            Some(Outcome::Fail(why)) => {
                let _ = writeln!(out, "FAIL: {why}\nR: try again   K: go on");
            }
            _ if check.needs_answer() => {
                let play = if check.is_rumble() { "P: play   " } else { "" };
                let _ = writeln!(out, "{play}Y: yes   N: no   K: skip   R: restart   B: back");
            }
            _ => out.push_str("K: skip   R: restart   B: back\n"),
        }
    } else {
        out.push_str("Finished. The report is in the terminal.\n\nB: back\n");
    }

    out.push_str("\nResults\n");
    for (check, outcome) in Check::ALL.iter().zip(&session.outcomes) {
        let label = outcome.as_ref().map_or("-", Outcome::label);
        let _ = writeln!(out, "  {label:<8} {}", check.title());
    }
    text.0 = out;
}

fn draw_live(
    pad: Pad,
    config: Res<ControllerConfig>,
    actions: Res<ActionState>,
    ownership: Res<ControllerOwnership>,
    mut text: Single<&mut Text, With<LiveText>>,
) {
    let active = match pad.devices.active_device {
        InputDevice::Mouse => "mouse",
        InputDevice::Keyboard => "keyboard",
        InputDevice::Gamepad(_) => "controller",
    };
    let Some((entity, gamepad, name, detected)) = pad.get() else {
        text.0 = format!("No controller\nActive device: {active}");
        return;
    };

    let layout = config.layout();
    let mut pressed: Vec<_> = gamepad
        .get_pressed()
        .map(|button| layout.button_name(*button))
        .collect();
    pressed.sort_unstable();
    let doing: Vec<_> = GameAction::all()
        .iter()
        .filter(|action| actions.pressed(**action))
        .map(Actionlike::display_name)
        .collect();
    let (left, right) = (gamepad.left_stick(), gamepad.right_stick());
    text.0 = format!(
        "{}\nLayout: {layout:?}   Player: {}\nActive device: {active}\n\n\
         Pressed: {}\nActions: {}\nLeft stick:  {:+.2} {:+.2}\nRight stick: {:+.2} {:+.2}",
        describe(name, detected),
        ownership
            .get_owner(entity)
            .map_or_else(|| "-".into(), |player| (player.id() + 1).to_string()),
        pressed.join(", "),
        doing.join(", "),
        left.x,
        left.y,
        right.x,
        right.y,
    );
}

/// Walks through the checks with simulated input, to show that each one passes when the
/// crate works and fails when it does not. Run with
/// `cargo test --example hardware_test --features remapping`.
#[cfg(test)]
mod tests {
    #![expect(clippy::unwrap_used, reason = "a panic is how a test fails")]

    use super::*;
    use bevy::input::gamepad::{
        GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
        RawGamepadButtonChangedEvent, RawGamepadEvent,
    };
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::input::{ButtonState, InputPlugin};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    struct Bench {
        app: App,
        pad: Entity,
    }

    impl Bench {
        /// Start with `check`, with a controller connected.
        fn at(check: Check) -> Self {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                InputPlugin,
                StatesPlugin,
                ControllerPlugin::default(),
                HardwareTestPlugin,
            ))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                20,
            )));
            app.world_mut().spawn((
                Window {
                    resolution: (1280, 720).into(),
                    ..default()
                },
                PrimaryWindow,
            ));
            let pad = app.world_mut().spawn_empty().id();
            let mut bench = Self { app, pad };
            bench.connect(true);
            bench.wait(0.1);
            let index = Check::ALL.iter().position(|other| *other == check).unwrap();
            bench.app.world_mut().resource_mut::<Session>().go_to(index);
            bench.wait(0.1);
            bench
        }

        fn wait(&mut self, seconds: f32) {
            for _ in 0..Duration::from_secs_f32(seconds).as_millis().div_ceil(20) {
                self.app.update();
            }
        }

        fn connect(&mut self, connected: bool) {
            let connection = if connected {
                GamepadConnection::Connected {
                    name: "Pad".into(),
                    vendor_id: None,
                    product_id: None,
                }
            } else {
                GamepadConnection::Disconnected
            };
            let event = GamepadConnectionEvent::new(self.pad, connection);
            self.app.world_mut().write_message(event);
        }

        fn button(&mut self, button: GamepadButton, value: f32) {
            let event = RawGamepadButtonChangedEvent::new(self.pad, button, value);
            self.app
                .world_mut()
                .write_message(RawGamepadEvent::Button(event));
        }

        fn axis(&mut self, axis: GamepadAxis, value: f32) {
            let event = RawGamepadAxisChangedEvent::new(self.pad, axis, value);
            self.app
                .world_mut()
                .write_message(RawGamepadEvent::Axis(event));
        }

        fn press(&mut self, button: GamepadButton) {
            self.button(button, 1.0);
            self.app.update();
            self.button(button, 0.0);
            self.app.update();
        }

        fn key(&mut self, key_code: KeyCode) {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                self.app.world_mut().write_message(KeyboardInput {
                    key_code,
                    logical_key: Key::Dead(None),
                    state,
                    text: None,
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                });
                self.app.update();
            }
        }

        fn combo(&mut self, buttons: [GamepadButton; 3], gap: f32) {
            for button in buttons {
                self.press(button);
                self.wait(gap);
            }
            self.wait(0.5);
        }

        fn outcome(&self, check: Check) -> Option<Outcome> {
            let session = self.app.world().resource::<Session>();
            let index = Check::ALL.iter().position(|other| *other == check).unwrap();
            session.outcomes.get(index).cloned().flatten()
        }

        #[track_caller]
        fn assert_passed(&self, check: Check) {
            assert_eq!(self.outcome(check), Some(Outcome::Pass), "{check:?}");
        }

        #[track_caller]
        fn assert_failed(&self, check: Check) {
            let outcome = self.outcome(check);
            assert!(matches!(outcome, Some(Outcome::Fail(_))), "{outcome:?}");
        }
    }

    const FORWARD: [GamepadButton; 3] = [
        GamepadButton::DPadDown,
        GamepadButton::DPadRight,
        GamepadButton::South,
    ];
    const BACKWARD: [GamepadButton; 3] = [
        GamepadButton::South,
        GamepadButton::DPadRight,
        GamepadButton::DPadDown,
    ];

    #[test]
    fn answers_move_through_the_checks() {
        let mut bench = Bench::at(Check::Model);
        bench.key(KeyCode::KeyY);
        bench.assert_passed(Check::Model);
        bench.wait(PASS_PAUSE + 0.1);
        bench.key(KeyCode::KeyN);
        bench.assert_failed(Check::Labels);
        bench.key(KeyCode::KeyR);
        assert_eq!(bench.outcome(Check::Labels), None);
        bench.key(KeyCode::KeyK);
        assert_eq!(bench.outcome(Check::Labels), Some(Outcome::Skipped));
    }

    #[test]
    fn buttons() {
        let mut bench = Bench::at(Check::Buttons);
        for (button, _) in BUTTONS {
            assert_eq!(bench.outcome(Check::Buttons), None);
            bench.press(button);
        }
        bench.assert_passed(Check::Buttons);

        let mut bench = Bench::at(Check::Buttons);
        *bench.app.world_mut().resource_mut::<ActionMap>() = ActionMap::empty();
        bench.press(GamepadButton::South);
        bench.assert_failed(Check::Buttons);
    }

    #[test]
    fn stick_takes_over() {
        for works in [true, false] {
            let mut bench = Bench::at(Check::StickTakesOver);
            bench.app.world_mut().write_message(MouseMotion {
                delta: Vec2::new(20.0, 0.0),
            });
            bench.wait(0.4);
            let mut devices = bench.app.world_mut().resource_mut::<InputDeviceState>();
            assert!(devices.using_mouse());
            devices.auto_switch = works;
            bench.axis(GamepadAxis::LeftStickX, 1.0);
            bench.wait(0.5);
            if works {
                bench.assert_passed(Check::StickTakesOver);
            } else {
                bench.assert_failed(Check::StickTakesOver);
            }
        }
    }

    #[test]
    fn stick_threshold() {
        let mut bench = Bench::at(Check::StickThreshold);
        for x in [0.3, 0.55, 0.45, 0.55, 0.45, 0.55, 0.45, 0.55, 0.0] {
            assert_eq!(bench.outcome(Check::StickThreshold), None);
            bench.axis(GamepadAxis::LeftStickX, x);
            bench.app.update();
        }
        bench.assert_passed(Check::StickThreshold);

        // The action never fires
        let mut bench = Bench::at(Check::StickThreshold);
        bench
            .app
            .add_systems(PostUpdate, clear_actions.before(CheckSet));
        bench.axis(GamepadAxis::LeftStickX, 0.8);
        bench.app.update();
        bench.assert_failed(Check::StickThreshold);
    }

    fn clear_actions(mut actions: ResMut<ActionState>) {
        *actions = ActionState::default();
    }

    #[test]
    fn quick_tap() {
        let mut bench = Bench::at(Check::QuickTap);
        for _ in 0..3 {
            bench.button(GamepadButton::South, 1.0);
            bench.button(GamepadButton::South, 0.0);
            bench.app.update();
        }
        bench.assert_passed(Check::QuickTap);

        let mut bench = Bench::at(Check::QuickTap);
        bench
            .app
            .add_systems(PostUpdate, clear_actions.before(CheckSet));
        bench.button(GamepadButton::South, 1.0);
        bench.button(GamepadButton::South, 0.0);
        bench.app.update();
        bench.assert_failed(Check::QuickTap);
    }

    #[test]
    fn long_press() {
        let mut bench = Bench::at(Check::LongPress);
        bench.button(GamepadButton::South, 1.0);
        bench.wait(2.0);
        assert_eq!(bench.outcome(Check::LongPress), None);
        bench.button(GamepadButton::South, 0.0);
        bench.wait(0.1);
        bench.assert_passed(Check::LongPress);

        // Reported a second time
        let mut bench = Bench::at(Check::LongPress);
        bench.button(GamepadButton::South, 1.0);
        bench.wait(1.0);
        bench.app.world_mut().write_message(ModifiedActionEvent {
            action: GameAction::Confirm,
            modifier: ActionModifier::LongPress,
            gamepad: None,
            duration: 0.8,
        });
        bench.wait(0.1);
        bench.assert_failed(Check::LongPress);
    }

    #[test]
    fn combos() {
        let mut bench = Bench::at(Check::Combo);
        bench.combo(FORWARD, 0.5);
        assert_eq!(bench.outcome(Check::Combo), None, "too slow, so try again");
        bench.wait(2.0);
        bench.combo(FORWARD, 0.1);
        bench.assert_passed(Check::Combo);

        let mut bench = Bench::at(Check::ComboReversed);
        bench.combo(BACKWARD, 0.1);
        bench.assert_passed(Check::ComboReversed);

        let mut bench = Bench::at(Check::ComboTooSlow);
        bench.combo(FORWARD, 0.8);
        bench.assert_passed(Check::ComboTooSlow);
    }

    #[test]
    fn broken_combos_fail() {
        // Matches in reverse only, as it did before 0.7.1, and ignores the time limit
        for (check, buttons, gap, broken) in [
            (Check::Combo, FORWARD, 0.1, REVERSED),
            (Check::ComboReversed, BACKWARD, 0.1, REVERSED),
            (Check::ComboTooSlow, FORWARD, 0.8, COMBO),
        ] {
            let mut bench = Bench::at(check);
            let mut registry = bench.app.world_mut().resource_mut::<ComboRegistry>();
            registry.combos.clear();
            registry
                .register(Combo::new("test", broken.to_vec()).with_window(Duration::from_secs(5)));
            bench.combo(buttons, gap);
            bench.assert_failed(check);
        }
    }

    #[test]
    fn cursor() {
        let mut bench = Bench::at(Check::Cursor);
        bench.press(GamepadButton::South);
        for target in TARGETS.map(|target| target * Vec2::new(640.0, 360.0)) {
            // Steer towards the target, as a player would
            for _ in 0..500 {
                let position = bench.app.world().resource::<VirtualCursorState>().position;
                let offset = target - position;
                if offset.abs().max_element() < TARGET_SIZE / 4.0 {
                    break;
                }
                let push = offset.normalize_or_zero() * 0.6;
                bench.axis(GamepadAxis::RightStickX, push.x);
                bench.axis(GamepadAxis::RightStickY, push.y);
                bench.app.update();
            }
            bench.axis(GamepadAxis::RightStickX, 0.0);
            bench.axis(GamepadAxis::RightStickY, 0.0);
            bench.app.update();
            bench.press(GamepadButton::South);
        }
        bench.assert_passed(Check::Cursor);
    }

    #[test]
    fn rumble_is_played_before_it_is_judged() {
        for check in [
            Check::RumbleStrength,
            Check::RumbleSettings,
            Check::RumbleFade,
        ] {
            let mut bench = Bench::at(check);
            bench.key(KeyCode::KeyY);
            assert_eq!(bench.outcome(check), None);
            bench.key(KeyCode::KeyP);
            bench.wait(1.0);
            bench.key(KeyCode::KeyY);
            assert_eq!(bench.outcome(check), None, "still playing");
            bench.wait(5.0);
            bench.key(KeyCode::KeyY);
            bench.assert_passed(check);
        }
    }

    #[test]
    fn remapping() {
        for works in [true, false] {
            let mut bench = Bench::at(Check::Remapping);
            bench.press(GamepadButton::South);
            bench.press(GamepadButton::LeftThumb);
            assert_eq!(bench.outcome(Check::Remapping), None);
            if !works {
                // Loses the stick binding, as it did before 0.7.1
                let mut map = bench.app.world_mut().resource_mut::<ActionMap>();
                map.axis_bindings.remove(&GameAction::Up);
            }
            bench.axis(GamepadAxis::LeftStickY, 1.0);
            bench.wait(0.1);
            if works {
                bench.assert_passed(Check::Remapping);
            } else {
                bench.assert_failed(Check::Remapping);
            }
        }
    }

    #[test]
    fn reconnect() {
        for works in [true, false] {
            let mut bench = Bench::at(Check::Reconnect);
            bench.button(GamepadButton::South, 1.0);
            bench.wait(0.1);
            bench.connect(false);
            bench.wait(1.0);
            assert_eq!(bench.outcome(Check::Reconnect), None);
            if !works {
                let mut ownership = bench.app.world_mut().resource_mut::<ControllerOwnership>();
                ownership.auto_assign = false;
            }
            bench.connect(true);
            bench.wait(1.0);
            if works {
                bench.assert_passed(Check::Reconnect);
                bench.wait(PASS_PAUSE + 0.1);
                let session = bench.app.world().resource::<Session>();
                assert!(session.reported, "the report comes after the last check");
            } else {
                bench.assert_failed(Check::Reconnect);
            }
        }
    }
}
