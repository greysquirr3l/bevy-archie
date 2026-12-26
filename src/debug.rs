//! Developer debugging tools for input visualization and testing.
//!
//! This module provides debugging utilities for visualizing controller
//! input, recording/playback, and automated testing.

use bevy::prelude::*;
use log::{debug, trace};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

use crate::actions::{ActionState, Actionlike, GameAction};

/// Debug overlay state.
#[derive(Debug, Clone, Default, Resource)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "debug toggles are naturally boolean flags"
)]
pub struct InputDebugger {
    /// Whether debugging is enabled.
    pub enabled: bool,
    /// Show input history.
    pub show_history: bool,
    /// Show stick positions.
    pub show_sticks: bool,
    /// Show button states.
    pub show_buttons: bool,
    /// Show gyro data.
    pub show_gyro: bool,
    /// Input history size.
    pub history_size: usize,
}

impl InputDebugger {
    /// Create a new debugger.
    #[must_use]
    pub fn new() -> Self {
        Self {
            enabled: false,
            show_history: true,
            show_sticks: true,
            show_buttons: true,
            show_gyro: false,
            history_size: 20,
        }
    }

    /// Enable all debug features.
    pub fn enable_all(&mut self) {
        self.enabled = true;
        self.show_history = true;
        self.show_sticks = true;
        self.show_buttons = true;
        self.show_gyro = true;
    }
}

/// Allowance for rounding when frame times are compared with recorded ones (seconds).
const TIME_SLACK: f64 = 1e-6;

/// One change to one action, as recorded or to be played back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordedInput<A = GameAction> {
    /// The action that changed.
    pub action: A,
    /// Seconds since the recording started.
    pub timestamp: f64,
    /// Whether the action is pressed after the change.
    pub pressed: bool,
    /// Signed analog value (-1.0 - 1.0). Playback uses 1.0 for a pressed action without one.
    pub analog_value: Option<f32>,
    /// Value of a 2D composite such as a virtual D-pad.
    #[serde(default)]
    pub dual_axis: Option<Vec2>,
}

/// What an action looks like at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Sample {
    pressed: bool,
    value: f32,
    dual_axis: Vec2,
}

/// Records what [`ActionState`] reports while [`InputRecorder::recording`] is true.
///
/// Start and stop it with [`RecordingCommand`]. [`InputRecorder::recorded`] can be saved
/// with serde when the action type can. It records the global action state, not the
/// state of each player.
#[derive(Debug, Clone, Resource)]
pub struct InputRecorder<A: Actionlike = GameAction> {
    /// Whether recording is active.
    pub recording: bool,
    /// Recorded inputs.
    pub recorded: Vec<RecordedInput<A>>,
    /// Recording start time.
    pub start_time: f64,
    /// The last sample recorded for each action.
    last: HashMap<A, Sample>,
}

// Implemented for `GameAction` only, so that `InputRecorder::default()` still infers its action
// type. Other action types use `empty`.
impl Default for InputRecorder {
    fn default() -> Self {
        Self::empty()
    }
}

impl<A: Actionlike> InputRecorder<A> {
    /// Create an idle one for any action type.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            recording: false,
            recorded: Vec::new(),
            start_time: 0.0,
            last: HashMap::new(),
        }
    }

    /// Start recording.
    pub fn start(&mut self, time: f64) {
        self.recording = true;
        self.recorded.clear();
        self.last.clear();
        self.start_time = time;
    }

    /// Stop recording.
    pub fn stop(&mut self) {
        self.recording = false;
    }

    /// Add an input by hand.
    pub fn record(&mut self, input: RecordedInput<A>) {
        if self.recording {
            self.recorded.push(input);
        }
    }

    /// Get recording duration.
    #[must_use]
    pub fn duration(&self, current_time: f64) -> f64 {
        current_time - self.start_time
    }

    /// Record every action that changed this frame.
    fn capture(&mut self, state: &ActionState<A>, current_time: f64) {
        let timestamp = current_time - self.start_time;
        for action in A::all() {
            let now = Sample {
                pressed: state.pressed(action),
                value: state.signed_value(action),
                dual_axis: state.dual_axis(action),
            };
            let before = self.last.insert(action, now).unwrap_or_default();
            let entry = |sample: Sample| RecordedInput {
                action,
                timestamp,
                pressed: sample.pressed,
                analog_value: Some(sample.value),
                dual_axis: (sample.dual_axis != Vec2::ZERO).then_some(sample.dual_axis),
            };

            // Pressed and released, or the other way round, within this frame
            if state.just_pressed(action) && state.just_released(action) {
                self.recorded.push(entry(Sample {
                    pressed: !now.pressed,
                    value: if now.pressed { 0.0 } else { 1.0 },
                    dual_axis: Vec2::ZERO,
                }));
                self.recorded.push(entry(now));
            } else if now != before {
                self.recorded.push(entry(now));
            }
        }
    }
}

/// Plays recorded inputs back into [`ActionState`].
///
/// Start it with [`PlaybackCommand`]. While it plays, the global action state comes from
/// the recording alone and real input is ignored. The state of each player still follows
/// their devices.
#[derive(Debug, Clone, Resource)]
pub struct InputPlayback<A: Actionlike = GameAction> {
    /// Whether playback is active.
    pub playing: bool,
    /// Inputs still to be played.
    pub inputs: VecDeque<RecordedInput<A>>,
    /// Playback start time.
    pub start_time: f64,
    /// How many inputs have been played.
    pub current_index: usize,
    /// Where playback has put each action.
    current: HashMap<A, Sample>,
}

// Implemented for `GameAction` only, so that `InputPlayback::default()` still infers its action
// type. Other action types use `empty`.
impl Default for InputPlayback {
    fn default() -> Self {
        Self::empty()
    }
}

impl<A: Actionlike> InputPlayback<A> {
    /// Create an idle one for any action type.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            playing: false,
            inputs: VecDeque::new(),
            start_time: 0.0,
            current_index: 0,
            current: HashMap::new(),
        }
    }

    /// Start playback.
    pub fn start(&mut self, mut inputs: Vec<RecordedInput<A>>, time: f64) {
        // Stable, so changes recorded in one frame keep their order
        inputs.sort_by(|a, b| a.timestamp.total_cmp(&b.timestamp));
        self.playing = true;
        self.inputs = inputs.into();
        self.start_time = time;
        self.current_index = 0;
        self.current.clear();
    }

    /// Stop playback.
    pub fn stop(&mut self) {
        self.playing = false;
        self.inputs.clear();
        self.current.clear();
    }

    /// Take the inputs that are due. Ends playback after the last one.
    #[must_use]
    pub fn get_next(&mut self, current_time: f64) -> Vec<RecordedInput<A>> {
        if !self.playing {
            return Vec::new();
        }

        let playback_time = current_time - self.start_time + TIME_SLACK;
        let due = self
            .inputs
            .iter()
            .take_while(|input| input.timestamp <= playback_time)
            .count();
        let to_play: Vec<_> = self.inputs.drain(..due).collect();
        self.current_index += to_play.len();

        if self.inputs.is_empty() {
            self.playing = false;
        }

        to_play
    }

    /// Write this frame of the recording over `state`.
    fn drive(&mut self, state: &mut ActionState<A>, current_time: f64) {
        let mut pressed = HashSet::new();
        let mut released = HashSet::new();
        for input in self.get_next(current_time) {
            let sample = self.current.entry(input.action).or_default();
            if input.pressed && !sample.pressed {
                pressed.insert(input.action);
            } else if !input.pressed && sample.pressed {
                released.insert(input.action);
            }
            *sample = Sample {
                pressed: input.pressed,
                value: input
                    .analog_value
                    .unwrap_or(if input.pressed { 1.0 } else { 0.0 }),
                dual_axis: input.dual_axis.unwrap_or(Vec2::ZERO),
            };
        }

        state.clear_values();
        for action in A::all() {
            let sample = self.current.get(&action).copied().unwrap_or_default();
            let tapped = pressed.contains(&action) && released.contains(&action);
            state.set_pressed_or_tapped(action, sample.pressed, tapped);
            state.set_signed_value(action, sample.value);
            state.set_dual_axis(action, sample.dual_axis);
        }
    }
}

/// Command to toggle debug overlay.
#[derive(Debug, Clone, Message)]
pub struct ToggleInputDebug {
    /// Whether to enable or disable.
    pub enable: bool,
}

/// Command to start/stop recording.
#[derive(Debug, Clone, Message)]
pub struct RecordingCommand {
    /// Whether to start or stop.
    pub start: bool,
}

/// Command to start playback.
#[derive(Debug, Clone, Message)]
pub struct PlaybackCommand<A: Actionlike = GameAction> {
    /// Inputs to play back.
    pub inputs: Vec<RecordedInput<A>>,
}

/// System to handle debug commands.
pub fn handle_debug_commands(
    mut toggle_events: MessageReader<ToggleInputDebug>,
    mut debugger: ResMut<InputDebugger>,
) {
    for event in toggle_events.read() {
        debugger.enabled = event.enable;
    }
}

/// System to start and stop recording and playback of one action type.
pub fn handle_recording_commands<A: Actionlike>(
    mut record_events: MessageReader<RecordingCommand>,
    mut playback_events: MessageReader<PlaybackCommand<A>>,
    mut recorder: ResMut<InputRecorder<A>>,
    mut playback: ResMut<InputPlayback<A>>,
    time: Res<Time>,
) {
    for event in record_events.read() {
        if event.start {
            recorder.start(time.elapsed_secs_f64());
        } else {
            recorder.stop();
        }
    }

    for event in playback_events.read() {
        playback.start(event.inputs.clone(), time.elapsed_secs_f64());
    }
}

/// System to replace the action state with the recording while it plays.
pub fn play_recorded_input<A: Actionlike>(
    mut playback: ResMut<InputPlayback<A>>,
    mut state: ResMut<ActionState<A>>,
    time: Res<Time>,
) {
    if playback.playing {
        playback.drive(&mut state, time.elapsed_secs_f64());
    }
}

/// System to record the action state while recording is on.
pub fn record_input<A: Actionlike>(
    mut recorder: ResMut<InputRecorder<A>>,
    state: Res<ActionState<A>>,
    time: Res<Time>,
) {
    if recorder.recording {
        recorder.capture(&state, time.elapsed_secs_f64());
    }
}

/// Register the recording resources and messages of one action type.
pub(crate) fn register_recording<A: Actionlike>(app: &mut App) {
    if !app.world().contains_resource::<InputRecorder<A>>() {
        app.insert_resource(InputRecorder::<A>::empty());
    }
    if !app.world().contains_resource::<InputPlayback<A>>() {
        app.insert_resource(InputPlayback::<A>::empty());
    }
    app.add_message::<RecordingCommand>()
        .add_message::<PlaybackCommand<A>>();
}

/// System to render debug overlay.
///
/// This outputs debug information to the log. For visual overlay, integrate with
/// `bevy_egui` or a custom UI system.
pub fn render_debug_overlay(debugger: Res<InputDebugger>, gamepads: Query<(Entity, &Gamepad)>) {
    if !debugger.enabled {
        return;
    }

    // Log gamepad state when debug is enabled
    for (entity, gamepad) in &gamepads {
        if debugger.show_buttons {
            // Log digital button states
            for button in [
                GamepadButton::South,
                GamepadButton::East,
                GamepadButton::West,
                GamepadButton::North,
                GamepadButton::LeftTrigger,
                GamepadButton::RightTrigger,
                GamepadButton::LeftTrigger2,
                GamepadButton::RightTrigger2,
                GamepadButton::Start,
                GamepadButton::Select,
            ] {
                if gamepad.just_pressed(button) {
                    debug!("Gamepad {entity:?}: {button:?} pressed");
                }
            }
        }

        if debugger.show_sticks {
            // Log significant stick movement
            let left_x = gamepad.get(GamepadAxis::LeftStickX).unwrap_or(0.0);
            let left_y = gamepad.get(GamepadAxis::LeftStickY).unwrap_or(0.0);
            let right_x = gamepad.get(GamepadAxis::RightStickX).unwrap_or(0.0);
            let right_y = gamepad.get(GamepadAxis::RightStickY).unwrap_or(0.0);

            // Only log if sticks are significantly moved
            if left_x.abs() > 0.5 || left_y.abs() > 0.5 {
                trace!("Gamepad {entity:?}: Left stick ({left_x:.2}, {left_y:.2})");
            }
            if right_x.abs() > 0.5 || right_y.abs() > 0.5 {
                trace!("Gamepad {entity:?}: Right stick ({right_x:.2}, {right_y:.2})");
            }
        }
    }
}

/// Plugin for registering debug types.
pub(crate) fn register_debug_types(app: &mut App) {
    app.init_resource::<InputDebugger>()
        .add_message::<ToggleInputDebug>();
    register_recording::<GameAction>(app);
}

/// Add debug systems to the app.
pub(crate) fn add_debug_systems(app: &mut App) {
    app.add_systems(
        Update,
        (
            handle_debug_commands,
            handle_recording_commands::<GameAction>,
            render_debug_overlay,
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input_debugger_new() {
        let debugger = InputDebugger::new();
        assert!(!debugger.enabled);
        assert!(debugger.show_history);
        assert!(debugger.show_sticks);
        assert!(debugger.show_buttons);
        assert!(!debugger.show_gyro);
        assert_eq!(debugger.history_size, 20);
    }

    #[test]
    fn test_input_debugger_default() {
        let debugger = InputDebugger::default();
        assert!(!debugger.enabled);
    }

    #[test]
    fn test_input_debugger_enable_all() {
        let mut debugger = InputDebugger::new();
        debugger.enable_all();

        assert!(debugger.enabled);
        assert!(debugger.show_history);
        assert!(debugger.show_sticks);
        assert!(debugger.show_buttons);
        assert!(debugger.show_gyro);
    }

    #[test]
    fn test_recorded_input_creation() {
        let input = RecordedInput {
            action: GameAction::Primary,
            timestamp: 1.5,
            pressed: true,
            analog_value: Some(0.5),
            dual_axis: None,
        };

        assert_eq!(input.timestamp, 1.5);
        assert!(input.pressed);
        assert_eq!(input.analog_value, Some(0.5));
    }

    #[test]
    fn test_input_recorder_default() {
        let recorder = InputRecorder::default();
        assert!(!recorder.recording);
        assert_eq!(recorder.recorded.len(), 0);
    }

    #[test]
    fn test_input_playback_default() {
        let playback = InputPlayback::default();
        assert!(!playback.playing);
        assert_eq!(playback.inputs.len(), 0);
        assert_eq!(playback.current_index, 0);
        assert_eq!(playback.start_time, 0.0);
    }

    #[test]
    fn test_toggle_input_debug() {
        let event = ToggleInputDebug { enable: true };
        assert!(event.enable);

        let event2 = ToggleInputDebug { enable: false };
        assert!(!event2.enable);
    }

    #[test]
    fn test_recording_command_creation() {
        let start = RecordingCommand { start: true };
        assert!(start.start);

        let stop = RecordingCommand { start: false };
        assert!(!stop.start);
    }

    #[test]
    fn test_playback_command_creation() {
        let empty: PlaybackCommand = PlaybackCommand { inputs: vec![] };
        assert_eq!(empty.inputs.len(), 0);

        let with_input = PlaybackCommand {
            inputs: vec![RecordedInput {
                timestamp: 0.0,
                action: GameAction::Primary,
                pressed: true,
                analog_value: None,
                dual_axis: None,
            }],
        };
        assert_eq!(with_input.inputs.len(), 1);
    }

    // ========== InputRecorder Additional Tests ==========

    #[test]
    fn test_input_recorder_start() {
        let mut recorder = InputRecorder::default();
        recorder.start(10.5);

        assert!(recorder.recording);
        assert_eq!(recorder.start_time, 10.5);
        assert_eq!(recorder.recorded, []);
    }

    #[test]
    fn test_input_recorder_stop() {
        let mut recorder = InputRecorder::default();
        recorder.start(0.0);
        recorder.stop();

        assert!(!recorder.recording);
    }

    #[test]
    fn test_input_recorder_record() {
        let mut recorder = InputRecorder::default();
        recorder.start(0.0);

        let input = RecordedInput {
            action: GameAction::Primary,
            timestamp: 1.0,
            pressed: true,
            analog_value: None,
            dual_axis: None,
        };
        recorder.record(input);

        assert_eq!(recorder.recorded.len(), 1);
    }

    #[test]
    fn test_input_recorder_record_not_recording() {
        let mut recorder = InputRecorder::default();
        // Not started

        let input = RecordedInput {
            action: GameAction::Primary,
            timestamp: 1.0,
            pressed: true,
            analog_value: None,
            dual_axis: None,
        };
        recorder.record(input);

        // Should not be recorded
        assert_eq!(recorder.recorded, []);
    }

    #[test]
    fn test_input_recorder_duration() {
        let mut recorder = InputRecorder::default();
        recorder.start(10.0);

        let duration = recorder.duration(15.0);
        assert!((duration - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_input_recorder_start_clears_previous() {
        let mut recorder = InputRecorder::default();
        recorder.start(0.0);

        let input = RecordedInput {
            action: GameAction::Secondary,
            timestamp: 1.0,
            pressed: false,
            analog_value: Some(0.7),
            dual_axis: None,
        };
        recorder.record(input);
        assert_eq!(recorder.recorded.len(), 1);

        // Start again - should clear
        recorder.start(5.0);
        assert_eq!(recorder.recorded, []);
    }

    // ========== InputPlayback Additional Tests ==========

    #[test]
    fn test_input_playback_start() {
        let mut playback = InputPlayback::default();
        let inputs = vec![
            RecordedInput {
                action: GameAction::Primary,
                timestamp: 0.5,
                pressed: true,
                analog_value: None,
                dual_axis: None,
            },
            RecordedInput {
                action: GameAction::Secondary,
                timestamp: 1.0,
                pressed: true,
                analog_value: None,
                dual_axis: None,
            },
        ];

        playback.start(inputs, 10.0);

        assert!(playback.playing);
        assert_eq!(playback.start_time, 10.0);
        assert_eq!(playback.inputs.len(), 2);
        assert_eq!(playback.current_index, 0);
    }

    #[test]
    fn test_input_playback_stop() {
        let mut playback = InputPlayback::default();
        playback.start(vec![], 0.0);
        playback.playing = true;

        playback.stop();

        assert!(!playback.playing);
        assert!(playback.inputs.is_empty());
    }

    #[test]
    fn test_input_playback_get_next_not_playing() {
        let mut playback = InputPlayback::default();

        let result = playback.get_next(5.0);
        assert_eq!(result, []);
    }

    #[test]
    fn test_input_playback_get_next_returns_due_inputs() {
        let mut playback = InputPlayback::default();
        let inputs = vec![
            RecordedInput {
                action: GameAction::Primary,
                timestamp: 0.5,
                pressed: true,
                analog_value: None,
                dual_axis: None,
            },
            RecordedInput {
                action: GameAction::Secondary,
                timestamp: 1.0,
                pressed: true,
                analog_value: None,
                dual_axis: None,
            },
            RecordedInput {
                action: GameAction::Up,
                timestamp: 2.0,
                pressed: true,
                analog_value: None,
                dual_axis: None,
            },
        ];

        playback.start(inputs, 10.0);

        // At time 10.7 (playback_time = 0.7), should get first input (0.5)
        let result = playback.get_next(10.7);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].timestamp, 0.5);

        // At time 11.1 (playback_time = 1.1), should get second input (1.0)
        let result = playback.get_next(11.1);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].timestamp, 1.0);

        // At time 15.0 (playback_time = 5.0), should get third input and stop
        let result = playback.get_next(15.0);
        assert_eq!(result.len(), 1);
        assert!(!playback.playing); // Should auto-stop when empty
    }

    #[test]
    fn test_input_playback_stops_when_empty() {
        let mut playback = InputPlayback::default();
        let inputs = vec![RecordedInput {
            action: GameAction::Primary,
            timestamp: 0.1,
            pressed: true,
            analog_value: None,
            dual_axis: None,
        }];

        playback.start(inputs, 0.0);
        assert!(playback.playing);

        // Get the only input
        let _ = playback.get_next(1.0);

        // Should have stopped
        assert!(!playback.playing);
    }

    // ========== RecordedInput Tests ==========

    #[test]
    fn test_recorded_input_with_analog() {
        let input = RecordedInput {
            action: GameAction::Up,
            timestamp: 2.5,
            pressed: false,
            analog_value: Some(0.75),
            dual_axis: None,
        };

        assert_eq!(input.analog_value, Some(0.75));
        assert!(!input.pressed);
    }

    #[test]
    fn test_recorded_input_without_analog() {
        let input = RecordedInput {
            action: GameAction::Primary,
            timestamp: 0.0,
            pressed: true,
            analog_value: None,
            dual_axis: None,
        };

        assert!(input.analog_value.is_none());
    }
}
