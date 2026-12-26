//! Input action mapping system.
//!
//! This module provides an abstraction layer over raw input,
//! allowing games to define logical actions that can be bound
//! to various input sources.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::marker::PhantomData;

use crate::config::ControllerConfig;
use crate::debug::{
    handle_recording_commands, play_recorded_input, record_input, register_recording,
};
use crate::multiplayer::{
    ControllerOwnership, PlayerActionMap, PlayerActionState, PlayerDeviceSettings, PlayerDevices,
    PlayerId,
};
use crate::plugin::ControllerSystemSet;
use crate::virtual_input::{
    PlayerVirtualAxisBindings, PlayerVirtualDPadBindings, VirtualAxis, VirtualAxisBindings,
    VirtualButton, VirtualDPad, VirtualDPadBindings,
};

/// Trait for types that can be used as action identifiers.
///
/// Implement this trait on your own enum to define custom game actions that
/// can be used with the generic helpers in this crate.
///
/// # Example
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use bevy_archie::actions::Actionlike;
///
/// #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
/// enum MyAction {
///     Jump,
///     Attack,
///     Interact,
/// }
///
/// impl Actionlike for MyAction {
///     fn all() -> Vec<Self> {
///         vec![Self::Jump, Self::Attack, Self::Interact]
///     }
///
///     fn display_name(&self) -> &'static str {
///         match self {
///             Self::Jump => "Jump",
///             Self::Attack => "Attack",
///             Self::Interact => "Interact",
///         }
///     }
/// }
/// ```
pub trait Actionlike: Clone + Copy + PartialEq + Eq + Hash + Send + Sync + 'static {
    /// Get all variants of this action type.
    fn all() -> Vec<Self>;

    /// Get the display name for this action.
    fn display_name(&self) -> &'static str;

    /// Whether this action can be remapped by the player.
    fn is_remappable(&self) -> bool {
        true
    }

    /// Whether this action requires a binding (cannot be unbound).
    fn is_required(&self) -> bool {
        false
    }

    /// The bindings [`ActionlikePlugin`] and [`PlayerActionMap::entry`] start from.
    ///
    /// Empty unless overridden.
    #[must_use]
    fn default_bindings() -> ActionMap<Self> {
        ActionMap::empty()
    }
}

impl Actionlike for GameAction {
    fn all() -> Vec<Self> {
        Self::all().to_vec()
    }

    fn display_name(&self) -> &'static str {
        Self::display_name(*self)
    }

    fn is_remappable(&self) -> bool {
        Self::is_remappable(*self)
    }

    fn is_required(&self) -> bool {
        Self::is_required(*self)
    }

    fn default_bindings() -> ActionMap<Self> {
        ActionMap::default()
    }
}

/// Predefined game actions that can be mapped to inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect, Default)]
pub enum GameAction {
    // Navigation
    /// Confirm/select action (A button, Enter key)
    #[default]
    Confirm,
    /// Cancel/back action (B button, Escape key)
    Cancel,
    /// Pause/menu action (Start button)
    Pause,
    /// Secondary menu action (Select button)
    Select,

    // Movement
    /// Move up
    Up,
    /// Move down
    Down,
    /// Move left
    Left,
    /// Move right
    Right,

    // Camera/View
    /// Look up
    LookUp,
    /// Look down
    LookDown,
    /// Look left
    LookLeft,
    /// Look right
    LookRight,

    // Actions
    /// Primary action (X button)
    Primary,
    /// Secondary action (Y button)
    Secondary,
    /// Left shoulder button
    LeftShoulder,
    /// Right shoulder button
    RightShoulder,
    /// Left trigger
    LeftTrigger,
    /// Right trigger
    RightTrigger,

    // UI Navigation
    /// Page left (in menus)
    PageLeft,
    /// Page right (in menus)
    PageRight,

    // Custom actions (use these for game-specific bindings)
    /// Custom action slot 1
    Custom1,
    /// Custom action slot 2
    Custom2,
    /// Custom action slot 3
    Custom3,
    /// Custom action slot 4
    Custom4,
}

impl GameAction {
    /// Get all actions as a slice.
    #[must_use]
    pub fn all() -> &'static [GameAction] {
        &[
            Self::Confirm,
            Self::Cancel,
            Self::Pause,
            Self::Select,
            Self::Up,
            Self::Down,
            Self::Left,
            Self::Right,
            Self::LookUp,
            Self::LookDown,
            Self::LookLeft,
            Self::LookRight,
            Self::Primary,
            Self::Secondary,
            Self::LeftShoulder,
            Self::RightShoulder,
            Self::LeftTrigger,
            Self::RightTrigger,
            Self::PageLeft,
            Self::PageRight,
            Self::Custom1,
            Self::Custom2,
            Self::Custom3,
            Self::Custom4,
        ]
    }

    /// Get the display name for this action.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Confirm => "Confirm",
            Self::Cancel => "Cancel",
            Self::Pause => "Pause",
            Self::Select => "Select",
            Self::Up => "Up",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::LookUp => "Look Up",
            Self::LookDown => "Look Down",
            Self::LookLeft => "Look Left",
            Self::LookRight => "Look Right",
            Self::Primary => "Primary Action",
            Self::Secondary => "Secondary Action",
            Self::LeftShoulder => "Left Shoulder",
            Self::RightShoulder => "Right Shoulder",
            Self::LeftTrigger => "Left Trigger",
            Self::RightTrigger => "Right Trigger",
            Self::PageLeft => "Page Left",
            Self::PageRight => "Page Right",
            Self::Custom1 => "Custom 1",
            Self::Custom2 => "Custom 2",
            Self::Custom3 => "Custom 3",
            Self::Custom4 => "Custom 4",
        }
    }

    /// Whether this action can be remapped by the player.
    #[must_use]
    pub const fn is_remappable(self) -> bool {
        !matches!(self, Self::Pause) // Pause is usually not remappable
    }

    /// Whether this action requires a binding (cannot be unbound).
    #[must_use]
    pub const fn is_required(self) -> bool {
        matches!(self, Self::Confirm | Self::Cancel | Self::Pause)
    }
}

/// A binding source for an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputBinding {
    /// A gamepad button
    GamepadButton(GamepadButton),
    /// A gamepad axis (with direction)
    GamepadAxis(GamepadAxis, AxisDirection),
    /// A keyboard key
    Key(KeyCode),
    /// A mouse button
    MouseButton(MouseButton),
}

/// Direction for axis bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AxisDirection {
    /// Positive direction (right, up)
    Positive,
    /// Negative direction (left, down)
    Negative,
}

/// Resource containing action-to-input mappings.
///
/// Generic over the action type, defaulting to [`GameAction`]. Add
/// [`ActionlikePlugin`] to have a custom action type read from its bindings.
///
/// It can be saved with serde when the action type can. Every binding is saved. Loading
/// fails if a kind of binding is missing or an axis threshold is not between 0 and 1, so a
/// damaged file gives an error instead of a controller that does nothing.
#[derive(Debug, Clone, PartialEq, Resource, Serialize, Deserialize, Reflect)]
#[serde(bound(serialize = "A: Serialize", deserialize = "A: Deserialize<'de>"))]
#[reflect(Resource)]
pub struct ActionMap<A: Actionlike = GameAction> {
    /// Gamepad button bindings
    #[reflect(ignore)]
    #[serde(with = "saved_bindings")]
    pub gamepad_bindings: HashMap<A, Vec<GamepadButton>>,

    /// Gamepad axis bindings (action -> (axis, direction, threshold))
    #[reflect(ignore)]
    #[serde(
        serialize_with = "saved_bindings::serialize",
        deserialize_with = "saved_bindings::deserialize_axes"
    )]
    pub axis_bindings: HashMap<A, Vec<(GamepadAxis, AxisDirection, f32)>>,

    /// Keyboard bindings
    #[reflect(ignore)]
    #[serde(with = "saved_bindings")]
    pub key_bindings: HashMap<A, Vec<KeyCode>>,

    /// Mouse button bindings
    #[reflect(ignore)]
    #[serde(with = "saved_bindings")]
    pub mouse_bindings: HashMap<A, Vec<MouseButton>>,
}

/// Saves bindings as a list of entries, because formats such as JSON only allow strings as
/// map keys.
mod saved_bindings {
    use super::{Actionlike, AxisDirection, GamepadAxis, HashMap};

    type AxisBindings<A> = HashMap<A, Vec<(GamepadAxis, AxisDirection, f32)>>;
    use serde::de::{Deserialize, Deserializer, Error};
    use serde::ser::{Serialize, Serializer};

    pub(super) fn serialize<A, T, S>(
        bindings: &HashMap<A, Vec<T>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        A: Actionlike + Serialize,
        T: Serialize,
        S: Serializer,
    {
        // A fixed order, so saving the same bindings twice gives the same file
        let order = A::all();
        let mut entries: Vec<_> = bindings.iter().collect();
        entries.sort_by_key(|(action, _)| {
            order
                .iter()
                .position(|other| other == *action)
                .unwrap_or(usize::MAX)
        });
        entries.serialize(serializer)
    }

    pub(super) fn deserialize<'de, A, T, D>(deserializer: D) -> Result<HashMap<A, Vec<T>>, D::Error>
    where
        A: Actionlike + Deserialize<'de>,
        T: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let mut bindings = HashMap::<A, Vec<T>>::new();
        for (action, inputs) in Vec::<(A, Vec<T>)>::deserialize(deserializer)? {
            bindings.entry(action).or_default().extend(inputs);
        }
        Ok(bindings)
    }

    pub(super) fn deserialize_axes<'de, A, D>(deserializer: D) -> Result<AxisBindings<A>, D::Error>
    where
        A: Actionlike + Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let bindings: AxisBindings<A> = deserialize(deserializer)?;
        for (_, _, threshold) in bindings.values().flatten() {
            if !(0.0..=1.0).contains(threshold) {
                return Err(D::Error::custom(format!(
                    "axis threshold {threshold} is not between 0 and 1"
                )));
            }
        }
        Ok(bindings)
    }
}

// Implemented for `GameAction` only, so that `ActionMap::default()` still infers its
// action type where nothing else names it, such as `insert_resource(ActionMap::default())`.
impl Default for ActionMap {
    fn default() -> Self {
        let mut map = Self::empty();

        // Default gamepad bindings
        map.bind_gamepad(GameAction::Confirm, GamepadButton::South);
        map.bind_gamepad(GameAction::Cancel, GamepadButton::East);
        map.bind_gamepad(GameAction::Pause, GamepadButton::Start);
        map.bind_gamepad(GameAction::Select, GamepadButton::Select);
        map.bind_gamepad(GameAction::Primary, GamepadButton::West);
        map.bind_gamepad(GameAction::Secondary, GamepadButton::North);
        map.bind_gamepad(GameAction::LeftShoulder, GamepadButton::LeftTrigger);
        map.bind_gamepad(GameAction::RightShoulder, GamepadButton::RightTrigger);
        map.bind_gamepad(GameAction::LeftTrigger, GamepadButton::LeftTrigger2);
        map.bind_gamepad(GameAction::RightTrigger, GamepadButton::RightTrigger2);
        map.bind_gamepad(GameAction::PageLeft, GamepadButton::LeftTrigger);
        map.bind_gamepad(GameAction::PageRight, GamepadButton::RightTrigger);

        // D-pad bindings
        map.bind_gamepad(GameAction::Up, GamepadButton::DPadUp);
        map.bind_gamepad(GameAction::Down, GamepadButton::DPadDown);
        map.bind_gamepad(GameAction::Left, GamepadButton::DPadLeft);
        map.bind_gamepad(GameAction::Right, GamepadButton::DPadRight);

        // Left stick axis bindings
        map.bind_axis(
            GameAction::Up,
            GamepadAxis::LeftStickY,
            AxisDirection::Positive,
            0.5,
        );
        map.bind_axis(
            GameAction::Down,
            GamepadAxis::LeftStickY,
            AxisDirection::Negative,
            0.5,
        );
        map.bind_axis(
            GameAction::Left,
            GamepadAxis::LeftStickX,
            AxisDirection::Negative,
            0.5,
        );
        map.bind_axis(
            GameAction::Right,
            GamepadAxis::LeftStickX,
            AxisDirection::Positive,
            0.5,
        );

        // Right stick for looking
        map.bind_axis(
            GameAction::LookUp,
            GamepadAxis::RightStickY,
            AxisDirection::Positive,
            0.5,
        );
        map.bind_axis(
            GameAction::LookDown,
            GamepadAxis::RightStickY,
            AxisDirection::Negative,
            0.5,
        );
        map.bind_axis(
            GameAction::LookLeft,
            GamepadAxis::RightStickX,
            AxisDirection::Negative,
            0.5,
        );
        map.bind_axis(
            GameAction::LookRight,
            GamepadAxis::RightStickX,
            AxisDirection::Positive,
            0.5,
        );

        // Default keyboard bindings
        map.bind_key(GameAction::Confirm, KeyCode::Enter);
        map.bind_key(GameAction::Confirm, KeyCode::Space);
        map.bind_key(GameAction::Cancel, KeyCode::Escape);
        map.bind_key(GameAction::Pause, KeyCode::Escape);
        map.bind_key(GameAction::Up, KeyCode::ArrowUp);
        map.bind_key(GameAction::Up, KeyCode::KeyW);
        map.bind_key(GameAction::Down, KeyCode::ArrowDown);
        map.bind_key(GameAction::Down, KeyCode::KeyS);
        map.bind_key(GameAction::Left, KeyCode::ArrowLeft);
        map.bind_key(GameAction::Left, KeyCode::KeyA);
        map.bind_key(GameAction::Right, KeyCode::ArrowRight);
        map.bind_key(GameAction::Right, KeyCode::KeyD);
        map.bind_key(GameAction::PageLeft, KeyCode::KeyQ);
        map.bind_key(GameAction::PageRight, KeyCode::KeyE);

        map
    }
}

impl<A: Actionlike> ActionMap<A> {
    /// Create a map with no bindings.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            gamepad_bindings: HashMap::new(),
            axis_bindings: HashMap::new(),
            key_bindings: HashMap::new(),
            mouse_bindings: HashMap::new(),
        }
    }

    /// Bind a gamepad button to an action.
    pub fn bind_gamepad(&mut self, action: A, button: GamepadButton) {
        self.gamepad_bindings
            .entry(action)
            .or_default()
            .push(button);
    }

    /// Bind a gamepad axis to an action.
    ///
    /// The action presses above `threshold` and releases slightly below it; see
    /// [`ControllerConfig::axis_release_margin`].
    pub fn bind_axis(
        &mut self,
        action: A,
        axis: GamepadAxis,
        direction: AxisDirection,
        threshold: f32,
    ) {
        self.axis_bindings
            .entry(action)
            .or_default()
            .push((axis, direction, threshold));
    }

    /// Bind a keyboard key to an action.
    pub fn bind_key(&mut self, action: A, key: KeyCode) {
        self.key_bindings.entry(action).or_default().push(key);
    }

    /// Bind a mouse button to an action.
    pub fn bind_mouse(&mut self, action: A, button: MouseButton) {
        self.mouse_bindings.entry(action).or_default().push(button);
    }

    /// Clear all bindings for an action.
    pub fn clear_bindings(&mut self, action: A) {
        self.gamepad_bindings.remove(&action);
        self.axis_bindings.remove(&action);
        self.key_bindings.remove(&action);
        self.mouse_bindings.remove(&action);
    }

    /// Clear only gamepad bindings for an action.
    pub fn clear_gamepad_bindings(&mut self, action: A) {
        self.gamepad_bindings.remove(&action);
        self.axis_bindings.remove(&action);
    }

    /// Get the primary gamepad button for an action (for icon display).
    #[must_use]
    pub fn primary_gamepad_button(&self, action: A) -> Option<GamepadButton> {
        self.gamepad_bindings
            .get(&action)
            .and_then(|buttons| buttons.first().copied())
    }
}

/// Resource tracking the current state of all actions.
#[derive(Debug, Clone, Resource, Reflect)]
#[reflect(Resource)]
pub struct ActionState<A: Actionlike = GameAction> {
    /// Actions that are currently pressed.
    #[reflect(ignore)]
    pressed: HashMap<A, bool>,

    /// Actions that were just pressed this frame.
    #[reflect(ignore)]
    just_pressed: HashMap<A, bool>,

    /// Actions that were just released this frame.
    #[reflect(ignore)]
    just_released: HashMap<A, bool>,

    /// Analog values for actions (0.0 - 1.0).
    #[reflect(ignore)]
    values: HashMap<A, f32>,

    /// Signed axis values for actions (-1.0 - 1.0).
    #[reflect(ignore)]
    signed_values: HashMap<A, f32>,

    /// 2D composite values (e.g. from a [`VirtualDPad`](crate::virtual_input::VirtualDPad)).
    #[reflect(ignore)]
    dual_axis_values: HashMap<A, Vec2>,

    /// `pressed` as it stood at the end of the previous frame.
    ///
    /// Edges are measured against this, so several systems can write the same
    /// action in one frame without producing spurious presses or releases.
    #[reflect(ignore)]
    previously_pressed: HashMap<A, bool>,

    /// Axis bindings currently past their press threshold and not yet released.
    #[reflect(ignore)]
    held_axes: HashSet<HeldAxis<A>>,

    /// How long each pressed action has been pressed (seconds).
    #[reflect(ignore)]
    pressed_for: HashMap<A, f32>,

    /// Actions pressed for at least [`ControllerConfig::hold_threshold`].
    #[reflect(ignore)]
    held: HashSet<A>,

    /// Actions that repeat this frame because they are being held down.
    #[reflect(ignore)]
    repeated: HashSet<A>,
}

/// Identifies one axis binding on one gamepad.
type HeldAxis<A> = (Entity, A, GamepadAxis, AxisDirection);

impl<A: Actionlike> Default for ActionState<A> {
    fn default() -> Self {
        Self {
            pressed: HashMap::new(),
            just_pressed: HashMap::new(),
            just_released: HashMap::new(),
            values: HashMap::new(),
            signed_values: HashMap::new(),
            dual_axis_values: HashMap::new(),
            previously_pressed: HashMap::new(),
            held_axes: HashSet::new(),
            pressed_for: HashMap::new(),
            held: HashSet::new(),
            repeated: HashSet::new(),
        }
    }
}

impl<A: Actionlike> ActionState<A> {
    /// Check if an action is currently pressed.
    #[must_use]
    pub fn pressed(&self, action: A) -> bool {
        self.pressed.get(&action).copied().unwrap_or(false)
    }

    /// Check if an action was just pressed this frame.
    ///
    /// An input that goes down and up within one frame sets both this and
    /// [`ActionState::just_released`], while [`ActionState::pressed`] stays false.
    #[must_use]
    pub fn just_pressed(&self, action: A) -> bool {
        self.just_pressed.get(&action).copied().unwrap_or(false)
    }

    /// Check if an action was just released this frame.
    #[must_use]
    pub fn just_released(&self, action: A) -> bool {
        self.just_released.get(&action).copied().unwrap_or(false)
    }

    /// Check if an action has been pressed for at least
    /// [`ControllerConfig::hold_threshold`].
    #[must_use]
    pub fn held(&self, action: A) -> bool {
        self.held.contains(&action)
    }

    /// How long an action has been pressed, in seconds. Zero when it is not pressed.
    #[must_use]
    pub fn pressed_duration(&self, action: A) -> f32 {
        self.pressed_for.get(&action).copied().unwrap_or(0.0)
    }

    /// Check if an action was just pressed, or repeats because it is being held down.
    ///
    /// Use this instead of [`ActionState::just_pressed`] to move through a menu. It repeats
    /// after [`ControllerConfig::repeat_delay`], then every
    /// [`ControllerConfig::repeat_rate`], at most once per frame.
    #[must_use]
    pub fn just_pressed_or_repeated(&self, action: A) -> bool {
        self.just_pressed(action) || self.repeated.contains(&action)
    }

    /// Advance the time each action has been held by one frame.
    pub(crate) fn update_held(&mut self, delta: f32, config: &ControllerConfig) {
        self.held.clear();
        self.repeated.clear();

        for action in A::all() {
            if !self.pressed(action) {
                self.pressed_for.remove(&action);
                continue;
            }

            let before = if self.just_pressed(action) {
                None
            } else {
                self.pressed_for.get(&action).copied()
            };
            let now = before.map_or(0.0, |time| time + delta);
            if before.is_some_and(|time| config.repeats_by(now) > config.repeats_by(time)) {
                self.repeated.insert(action);
            }
            if now >= config.hold_threshold {
                self.held.insert(action);
            }
            self.pressed_for.insert(action, now);
        }
    }

    /// Get the analog value of an action (0.0 - 1.0).
    #[must_use]
    pub fn value(&self, action: A) -> f32 {
        self.values.get(&action).copied().unwrap_or(0.0)
    }

    /// Get the signed value of an action (-1.0 - 1.0).
    ///
    /// Unlike [`ActionState::value`], this is not clamped to the positive range,
    /// so it can represent a [`VirtualAxis`] composite. Falls back to
    /// [`ActionState::value`] when no signed value is set.
    #[must_use]
    pub fn signed_value(&self, action: A) -> f32 {
        self.signed_values
            .get(&action)
            .copied()
            .unwrap_or_else(|| self.value(action))
    }

    /// Get the 2D composite value of an action.
    ///
    /// Returns [`Vec2::ZERO`] when the action has no dual-axis value.
    #[must_use]
    pub fn dual_axis(&self, action: A) -> Vec2 {
        self.dual_axis_values
            .get(&action)
            .copied()
            .unwrap_or(Vec2::ZERO)
    }

    /// Start a new frame: reset `just_pressed` and `just_released`, and remember
    /// what was pressed so new edges can be measured against it.
    pub(crate) fn reset_frame_state(&mut self) {
        self.previously_pressed.clone_from(&self.pressed);
        self.just_pressed.clear();
        self.just_released.clear();
    }

    /// Clear every value channel, including signed and dual-axis values.
    pub(crate) fn clear_values(&mut self) {
        self.values.clear();
        self.signed_values.clear();
        self.dual_axis_values.clear();
    }

    /// Set an action's pressed state.
    ///
    /// The last write in a frame wins, and decides the edges.
    pub(crate) fn set_pressed(&mut self, action: A, pressed: bool) {
        self.set_pressed_or_tapped(action, pressed, false);
    }

    /// Set an action's pressed state, where `tapped` reports a press and a release
    /// that both happened since the last frame.
    pub(crate) fn set_pressed_or_tapped(&mut self, action: A, pressed: bool, tapped: bool) {
        let was_pressed = self
            .previously_pressed
            .get(&action)
            .copied()
            .unwrap_or(false);

        self.just_pressed
            .insert(action, tapped || (pressed && !was_pressed));
        self.just_released
            .insert(action, tapped || (!pressed && was_pressed));
        self.pressed.insert(action, pressed);
    }

    /// Set an action's analog value (clamped to 0.0 - 1.0).
    pub(crate) fn set_value(&mut self, action: A, value: f32) {
        self.values.insert(action, value.clamp(0.0, 1.0));
    }

    /// Set an action's signed value (clamped to -1.0 - 1.0).
    pub(crate) fn set_signed_value(&mut self, action: A, value: f32) {
        let clamped = value.clamp(-1.0, 1.0);
        self.signed_values.insert(action, clamped);
        self.values.insert(action, clamped.abs());
    }

    /// Set an action's 2D composite value.
    pub(crate) fn set_dual_axis(&mut self, action: A, value: Vec2) {
        self.dual_axis_values.insert(action, value);
    }
}

/// Everything one action's bindings report in a frame, across devices.
#[derive(Debug, Clone, Copy, Default)]
struct Reading {
    /// Some binding is down now.
    held: bool,
    /// Some binding was down for the whole frame, so taps on others add nothing.
    held_throughout: bool,
    /// Some binding was both pressed and released since the last frame.
    tapped: bool,
    /// Largest analog value reported.
    value: f32,
}

impl Reading {
    /// Add the state of each bound button.
    fn add_buttons<T>(&mut self, input: &ButtonInput<T>, buttons: Option<&Vec<T>>)
    where
        T: Copy + Eq + Hash + Send + Sync + 'static,
    {
        for button in buttons.into_iter().flatten() {
            let pressed = input.pressed(*button);
            let just_pressed = input.just_pressed(*button);

            if pressed {
                self.held = true;
                self.held_throughout |= !just_pressed;
                self.value = 1.0;
            }
            self.tapped |= just_pressed && (!pressed || input.just_released(*button));
        }
    }

    /// Add another action state's view of an action.
    fn add_state<A: Actionlike>(&mut self, state: &ActionState<A>, action: A) {
        let pressed = state.pressed(action);
        let just_pressed = state.just_pressed(action);

        self.held |= pressed;
        self.held_throughout |= pressed && !just_pressed;
        self.tapped |= just_pressed && state.just_released(action);
        self.value = self.value.max(state.value(action));
    }

    /// Write the combined result.
    fn apply<A: Actionlike>(self, state: &mut ActionState<A>, action: A) {
        state.set_pressed_or_tapped(action, self.held, self.tapped && !self.held_throughout);
        state.set_value(action, self.value);
    }
}

/// Fill `state` from bindings, reading only the devices given.
fn read_bindings<A: Actionlike>(
    state: &mut ActionState<A>,
    bindings: &ActionMap<A>,
    keyboard_and_mouse: Option<(&ButtonInput<KeyCode>, &ButtonInput<MouseButton>)>,
    gamepads: &[(Entity, &Gamepad)],
    config: &ControllerConfig,
) {
    state.reset_frame_state();
    state.clear_values();

    // Rebuilt every frame, so an unplugged pad or removed binding cannot stay held.
    let previously_held = std::mem::take(&mut state.held_axes);

    for action in A::all() {
        let mut reading = Reading::default();

        if let Some((keyboard, mouse_buttons)) = keyboard_and_mouse {
            reading.add_buttons(keyboard, bindings.key_bindings.get(&action));
            reading.add_buttons(mouse_buttons, bindings.mouse_bindings.get(&action));
        }

        for (entity, gamepad) in gamepads {
            reading.add_buttons(gamepad.digital(), bindings.gamepad_bindings.get(&action));

            let axes = bindings.axis_bindings.get(&action);
            for (axis, direction, threshold) in axes.into_iter().flatten() {
                let Some(raw) = gamepad.get(config.stick_axis(*axis)) else {
                    continue;
                };
                let value = match direction {
                    AxisDirection::Positive => raw,
                    AxisDirection::Negative => -raw,
                };

                let key = (*entity, action, *axis, *direction);
                let was_held = previously_held.contains(&key);

                if value > *threshold
                    || (was_held && value > config.axis_release_threshold(*threshold))
                {
                    state.held_axes.insert(key);
                    reading.held = true;
                    reading.held_throughout |= was_held;
                    reading.value = reading.value.max(value);
                }
            }
        }

        reading.apply(state, action);
    }
}

/// Layer virtual composites on top of raw bindings.
///
/// An idle composite leaves an action that a raw binding is holding alone, so both
/// remain usable.
fn read_composites<A: Actionlike>(
    state: &mut ActionState<A>,
    axes: &HashMap<A, VirtualAxis>,
    dpads: &HashMap<A, VirtualDPad>,
    is_pressed: impl Fn(&VirtualButton) -> bool,
) {
    for (action, axis) in axes {
        let value = axis.value_with(&is_pressed);
        if value != 0.0 {
            state.set_signed_value(*action, value);
            state.set_pressed(*action, true);
        }
    }

    for (action, dpad) in dpads {
        let vec = dpad.axis_pair_with(&is_pressed);
        if vec != Vec2::ZERO {
            state.set_dual_axis(*action, vec);
            state.set_signed_value(*action, vec.x);
            state.set_pressed(*action, true);
        }
    }
}

/// System to update action states from input.
#[expect(
    clippy::too_many_arguments,
    reason = "Bevy system signature; params are all distinct resources"
)]
pub fn update_action_state(
    mut state: ResMut<ActionState>,
    action_map: Res<ActionMap>,
    config: Res<ControllerConfig>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gamepads: Query<(Entity, &Gamepad)>,
    all_gamepads: Query<&Gamepad>,
    virtual_axes: Res<VirtualAxisBindings>,
    virtual_dpads: Res<VirtualDPadBindings>,
) {
    let pads: Vec<_> = gamepads.iter().collect();
    read_bindings(
        &mut state,
        &action_map,
        Some((&keyboard, &mouse_buttons)),
        &pads,
        &config,
    );
    read_composites(
        &mut state,
        &virtual_axes.axes,
        &virtual_dpads.dpads,
        |button| button.is_pressed_with_mouse(&keyboard, &mouse_buttons, &all_gamepads),
    );
}

/// [`update_action_state`] for a custom action type. Added by [`ActionlikePlugin`].
///
/// Virtual composites are only available for [`GameAction`].
pub fn update_custom_action_state<A: Actionlike>(
    mut state: ResMut<ActionState<A>>,
    action_map: Res<ActionMap<A>>,
    config: Res<ControllerConfig>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gamepads: Query<(Entity, &Gamepad)>,
) {
    let pads: Vec<_> = gamepads.iter().collect();
    read_bindings(
        &mut state,
        &action_map,
        Some((&keyboard, &mouse_buttons)),
        &pads,
        &config,
    );
}

/// The devices one player is read from this frame.
struct PlayerSources<'a> {
    player: PlayerId,
    gamepad: Option<(Entity, &'a Gamepad)>,
    keyboard: bool,
}

/// Work out which players to read, and from which devices.
fn player_sources<'a, A: Actionlike>(
    gamepads: &'a Query<(Entity, &Gamepad)>,
    ownership: &ControllerOwnership,
    maps: &PlayerActionMap<A>,
    devices: &PlayerDeviceSettings,
) -> Vec<PlayerSources<'a>> {
    let owned: HashMap<PlayerId, (Entity, &Gamepad)> = gamepads
        .iter()
        .filter_map(|(entity, gamepad)| {
            ownership
                .get_owner(entity)
                .map(|player| (player, (entity, gamepad)))
        })
        .collect();

    (0..4)
        .map(PlayerId::new)
        .chain(owned.keys().copied().filter(|player| player.id() >= 4))
        .filter_map(|player| {
            let pad = owned.get(&player).copied();
            let (gamepad, keyboard) = match devices.get(player) {
                PlayerDevices::Auto => (pad, pad.is_none() && maps.contains(player)),
                PlayerDevices::Gamepad => (pad, false),
                PlayerDevices::Keyboard => (None, true),
                PlayerDevices::Both => (pad, true),
            };

            (gamepad.is_some() || keyboard).then_some(PlayerSources {
                player,
                gamepad,
                keyboard,
            })
        })
        .collect()
}

/// Rebuild the global state as the union of every player's state.
///
/// With no gamepad assigned the global state also keeps what it read itself, so
/// giving players their own keys does not take the global bindings away.
fn merge_players_into_global<A: Actionlike>(
    global: &mut ActionState<A>,
    players: &PlayerActionState<A>,
    any_pad_assigned: bool,
) {
    let own = (!any_pad_assigned).then(|| global.clone());
    let states: Vec<&ActionState<A>> = players
        .players()
        .filter_map(|player| players.get(player))
        .chain(own.as_ref())
        .collect();

    for action in A::all() {
        let mut reading = Reading::default();
        for state in &states {
            reading.add_state(state, action);
        }

        let signed = states
            .iter()
            .map(|state| state.signed_value(action))
            .fold(0.0f32, |acc, v| if v.abs() > acc.abs() { v } else { acc });
        let dual = states
            .iter()
            .map(|state| state.dual_axis(action))
            .find(|vec| *vec != Vec2::ZERO)
            .unwrap_or(Vec2::ZERO);

        reading.apply(global, action);
        global.set_signed_value(action, signed);
        global.set_dual_axis(action, dual);
    }
}

/// System to update per-player action states from the devices each player uses.
///
/// By default a player's state is built only from the gamepad [`ControllerOwnership`]
/// assigns to them, so one player pressing a button no longer registers for the
/// others. A player with a [`PlayerActionMap`] override but no assigned gamepad reads
/// keyboard and mouse instead, whether or not anyone else has a gamepad.
/// [`PlayerDeviceSettings`] changes which devices a player is read from.
///
/// When there is no player to read, this system leaves the global [`ActionState`] to
/// [`update_action_state`]. Otherwise it also rebuilds the global resource as the
/// union of every player's state, so single-player code keeps reading
/// `Res<ActionState>`. While no gamepad is assigned, that union includes the global
/// bindings.
///
/// Must run after [`update_action_state`].
#[expect(
    clippy::too_many_arguments,
    reason = "Bevy system signature; params are all distinct resources"
)]
pub fn update_player_action_state(
    mut players: ResMut<PlayerActionState>,
    mut global: ResMut<ActionState>,
    player_maps: Res<PlayerActionMap>,
    action_map: Res<ActionMap>,
    devices: Res<PlayerDeviceSettings>,
    config: Res<ControllerConfig>,
    ownership: Res<ControllerOwnership>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gamepads: Query<(Entity, &Gamepad)>,
    virtual_axes: Res<VirtualAxisBindings>,
    virtual_dpads: Res<VirtualDPadBindings>,
    player_axes: Res<PlayerVirtualAxisBindings>,
    player_dpads: Res<PlayerVirtualDPadBindings>,
    all_gamepads: Query<&Gamepad>,
) {
    let sources = player_sources(&gamepads, &ownership, &player_maps, &devices);
    players.retain(|player| sources.iter().any(|source| source.player == player));
    if sources.is_empty() {
        return;
    }

    for source in &sources {
        let player = source.player;
        let state = players.entry(player);
        read_bindings(
            state,
            player_maps.get(player).unwrap_or(&action_map),
            source.keyboard.then_some((&*keyboard, &*mouse_buttons)),
            source.gamepad.as_slice(),
            &config,
        );

        if source.keyboard {
            read_composites(
                state,
                player_axes.axes_for(player, &virtual_axes),
                player_dpads.dpads_for(player, &virtual_dpads),
                |button| match source.gamepad {
                    Some((_, gamepad)) => button.is_pressed_on(&keyboard, &mouse_buttons, gamepad),
                    None => button.is_pressed_with_mouse(&keyboard, &mouse_buttons, &all_gamepads),
                },
            );
        }
    }

    let any_pad_assigned = gamepads
        .iter()
        .any(|(entity, _)| ownership.is_assigned(entity));
    merge_players_into_global(&mut global, &players, any_pad_assigned);
}

/// [`update_player_action_state`] for a custom action type. Added by [`ActionlikePlugin`].
#[expect(
    clippy::too_many_arguments,
    reason = "Bevy system signature; params are all distinct resources"
)]
pub fn update_custom_player_action_state<A: Actionlike>(
    mut players: ResMut<PlayerActionState<A>>,
    mut global: ResMut<ActionState<A>>,
    player_maps: Res<PlayerActionMap<A>>,
    action_map: Res<ActionMap<A>>,
    devices: Res<PlayerDeviceSettings>,
    config: Res<ControllerConfig>,
    ownership: Res<ControllerOwnership>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gamepads: Query<(Entity, &Gamepad)>,
) {
    let sources = player_sources(&gamepads, &ownership, &player_maps, &devices);
    players.retain(|player| sources.iter().any(|source| source.player == player));
    if sources.is_empty() {
        return;
    }

    for source in &sources {
        read_bindings(
            players.entry(source.player),
            player_maps.get(source.player).unwrap_or(&action_map),
            source.keyboard.then_some((&*keyboard, &*mouse_buttons)),
            source.gamepad.as_slice(),
            &config,
        );
    }

    let any_pad_assigned = gamepads
        .iter()
        .any(|(entity, _)| ownership.is_assigned(entity));
    merge_players_into_global(&mut global, &players, any_pad_assigned);
}

/// System to track how long actions have been held, for [`ActionState::held`] and
/// [`ActionState::just_pressed_or_repeated`].
///
/// Runs once the pressed actions of the frame are known.
pub fn update_held_actions<A: Actionlike>(
    mut state: ResMut<ActionState<A>>,
    mut players: ResMut<PlayerActionState<A>>,
    config: Res<ControllerConfig>,
    time: Res<Time>,
) {
    let delta = time.delta_secs();
    state.update_held(delta, &config);
    for player in players.states_mut() {
        player.update_held(delta, &config);
    }
}

/// Reads input for a custom [`Actionlike`] type.
///
/// Add it next to [`ControllerPlugin`](crate::plugin::ControllerPlugin), once per action
/// type. It fills [`ActionState<A>`] and [`PlayerActionState<A>`] from [`ActionMap<A>`]
/// and [`PlayerActionMap<A>`], which start from [`Actionlike::default_bindings`].
///
/// [`GameAction`] is already handled by `ControllerPlugin`, so adding this for it does
/// nothing.
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use bevy_archie::prelude::*;
///
/// #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
/// enum Attack {
///     LightPunch,
///     HeavyPunch,
/// }
///
/// impl Actionlike for Attack {
///     fn all() -> Vec<Self> {
///         vec![Self::LightPunch, Self::HeavyPunch]
///     }
///
///     fn display_name(&self) -> &'static str {
///         match self {
///             Self::LightPunch => "Light Punch",
///             Self::HeavyPunch => "Heavy Punch",
///         }
///     }
///
///     fn default_bindings() -> ActionMap<Self> {
///         let mut map = ActionMap::empty();
///         map.bind_gamepad(Self::LightPunch, GamepadButton::West);
///         map.bind_key(Self::HeavyPunch, KeyCode::KeyI);
///         map
///     }
/// }
///
/// fn punch(attacks: Res<ActionState<Attack>>) {
///     if attacks.just_pressed(Attack::LightPunch) {
///         println!("jab");
///     }
/// }
///
/// App::new()
///     .add_plugins((DefaultPlugins, ControllerPlugin::default()))
///     .add_plugins(ActionlikePlugin::<Attack>::default())
///     .add_systems(Update, punch)
///     .run();
/// ```
pub struct ActionlikePlugin<A: Actionlike>(PhantomData<fn() -> A>);

impl<A: Actionlike> Default for ActionlikePlugin<A> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<A: Actionlike> Plugin for ActionlikePlugin<A> {
    fn build(&self, app: &mut App) {
        if TypeId::of::<A>() == TypeId::of::<GameAction>() {
            return;
        }

        crate::plugin::configure_system_sets(app);

        if !app.world().contains_resource::<ActionMap<A>>() {
            app.insert_resource(A::default_bindings());
        }
        if !app.world().contains_resource::<PlayerActionMap<A>>() {
            app.insert_resource(PlayerActionMap::<A>::empty());
        }

        app.init_resource::<ActionState<A>>()
            .init_resource::<PlayerActionState<A>>()
            .init_resource::<ControllerConfig>()
            .init_resource::<ControllerOwnership>()
            .init_resource::<PlayerDeviceSettings>()
            .add_systems(
                PreUpdate,
                (
                    update_custom_action_state::<A>,
                    update_custom_player_action_state::<A>,
                    play_recorded_input::<A>,
                    update_held_actions::<A>,
                    record_input::<A>,
                )
                    .chain()
                    .in_set(ControllerSystemSet::Actions),
            )
            .add_systems(Update, handle_recording_commands::<A>);
        register_recording::<A>(app);
    }
}

/// Plugin for registering action types and systems.
pub(crate) fn register_action_types(app: &mut App) {
    app.register_type::<GameAction>()
        .register_type::<ActionMap>()
        .register_type::<ActionState>()
        .init_resource::<ActionMap>()
        .init_resource::<ActionState>();
}

/// Add action systems to the app.
pub(crate) fn add_action_systems(app: &mut App) {
    app.add_systems(
        PreUpdate,
        (
            update_action_state,
            update_player_action_state,
            play_recorded_input::<GameAction>,
            update_held_actions::<GameAction>,
            record_input::<GameAction>,
        )
            .chain()
            .in_set(ControllerSystemSet::Actions),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_game_action_all_contains_all_variants() {
        let all_actions = GameAction::all();
        assert!(all_actions.contains(&GameAction::Confirm));
        assert!(all_actions.contains(&GameAction::Cancel));
        assert!(all_actions.contains(&GameAction::Custom4));
        assert_eq!(all_actions.len(), 24);
    }

    #[test]
    fn test_game_action_display_names() {
        assert_eq!(GameAction::Confirm.display_name(), "Confirm");
        assert_eq!(GameAction::LeftTrigger.display_name(), "Left Trigger");
        assert_eq!(GameAction::Custom1.display_name(), "Custom 1");
    }

    #[test]
    fn test_game_action_remappable() {
        assert!(GameAction::Confirm.is_remappable());
        assert!(GameAction::Primary.is_remappable());
        // Pause is typically not remappable (system action)
        assert!(!GameAction::Pause.is_remappable());
    }

    #[test]
    fn test_game_action_required() {
        assert!(GameAction::Confirm.is_required());
        assert!(GameAction::Cancel.is_required());
        assert!(!GameAction::Custom1.is_required());
        assert!(!GameAction::Custom4.is_required());
    }

    #[test]
    fn test_action_binding_new() {
        let binding = InputBinding::GamepadButton(GamepadButton::South);
        assert!(matches!(binding, InputBinding::GamepadButton(_)));
    }

    #[test]
    fn test_action_binding_matches_button() {
        let binding = InputBinding::GamepadButton(GamepadButton::South);
        if let InputBinding::GamepadButton(btn) = binding {
            assert_eq!(btn, GamepadButton::South);
        }
    }

    #[test]
    fn test_action_binding_matches_key() {
        let binding = InputBinding::Key(KeyCode::Space);
        if let InputBinding::Key(key) = binding {
            assert_eq!(key, KeyCode::Space);
        }
    }

    #[test]
    fn test_action_map_default_bindings() {
        let map = ActionMap::default();

        // Check that default bindings exist for core actions
        assert!(map.primary_gamepad_button(GameAction::Confirm).is_some());
        assert!(map.primary_gamepad_button(GameAction::Cancel).is_some());
    }

    #[test]
    fn test_action_map_bind_gamepad() {
        let mut map = ActionMap::default();
        map.bind_gamepad(GameAction::Custom1, GamepadButton::West);

        let button = map.primary_gamepad_button(GameAction::Custom1);
        assert_eq!(button, Some(GamepadButton::West));
    }

    #[test]
    fn test_action_map_bind_key() {
        let mut map = ActionMap::default();
        map.bind_key(GameAction::Custom2, KeyCode::KeyG);

        let bindings = &map.key_bindings[&GameAction::Custom2];
        assert!(bindings.contains(&KeyCode::KeyG));
    }

    #[test]
    fn test_action_map_bind_mouse() {
        let mut map = ActionMap::default();
        map.bind_mouse(GameAction::Primary, MouseButton::Left);

        assert!(map.mouse_bindings.contains_key(&GameAction::Primary));
    }

    #[test]
    fn test_action_map_clear_bindings() {
        let mut map = ActionMap::default();
        map.bind_key(GameAction::Custom3, KeyCode::KeyH);

        map.clear_bindings(GameAction::Custom3);
        // After clearing, the action should have no bindings
        assert!(
            map.key_bindings
                .get(&GameAction::Custom3)
                .map_or(true, |v| v.is_empty())
        );
    }

    #[test]
    fn test_action_state_pressed() {
        let mut state = ActionState::default();

        state.set_pressed(GameAction::Confirm, true);
        assert!(state.pressed(GameAction::Confirm));
        assert!(!state.pressed(GameAction::Cancel));
    }

    #[test]
    fn test_action_state_just_pressed() {
        let mut state = ActionState::default();

        state.just_pressed.insert(GameAction::Primary, true);
        assert!(state.just_pressed(GameAction::Primary));
        assert!(!state.just_pressed(GameAction::Secondary));
    }

    #[test]
    fn test_action_state_just_released() {
        let mut state = ActionState::default();

        state.just_released.insert(GameAction::LeftShoulder, true);
        assert!(state.just_released(GameAction::LeftShoulder));
        assert!(!state.just_released(GameAction::RightShoulder));
    }

    #[test]
    fn test_action_state_value() {
        let mut state = ActionState::default();

        state.set_value(GameAction::LeftTrigger, 0.75);
        assert_eq!(state.value(GameAction::LeftTrigger), 0.75);
        assert_eq!(state.value(GameAction::RightTrigger), 0.0);
    }

    #[test]
    fn test_action_state_set_pressed_updates_state() {
        let mut state = ActionState::default();

        // First press should set pressed
        state.set_pressed(GameAction::Confirm, true);
        assert!(state.pressed(GameAction::Confirm));

        // Release should clear pressed
        state.set_pressed(GameAction::Confirm, false);
        assert!(!state.pressed(GameAction::Confirm));
    }

    #[test]
    fn test_axis_direction_variants() {
        let pos = AxisDirection::Positive;
        let neg = AxisDirection::Negative;
        assert_ne!(pos, neg);
    }

    #[test]
    fn test_action_state_signed_value_is_not_clamped_to_positive() {
        let mut state = ActionState::default();

        state.set_signed_value(GameAction::Left, -1.0);

        assert_eq!(state.signed_value(GameAction::Left), -1.0);
        // The unsigned channel stays clamped, preserving existing behaviour.
        assert_eq!(state.value(GameAction::Left), 1.0);
    }

    #[test]
    fn test_action_state_signed_value_falls_back_to_value() {
        let mut state = ActionState::default();

        state.set_value(GameAction::Right, 0.5);

        assert_eq!(state.signed_value(GameAction::Right), 0.5);
    }

    #[test]
    fn test_action_state_dual_axis_defaults_to_zero() {
        let mut state = ActionState::default();

        assert_eq!(state.dual_axis(GameAction::Up), Vec2::ZERO);

        state.set_dual_axis(GameAction::Up, Vec2::new(1.0, -1.0));

        assert_eq!(state.dual_axis(GameAction::Up), Vec2::new(1.0, -1.0));
    }

    #[test]
    fn test_action_state_clear_values_resets_all_channels() {
        let mut state = ActionState::default();
        state.set_value(GameAction::Confirm, 1.0);
        state.set_signed_value(GameAction::Left, -1.0);
        state.set_dual_axis(GameAction::Up, Vec2::ONE);

        state.clear_values();

        assert_eq!(state.value(GameAction::Confirm), 0.0);
        assert_eq!(state.signed_value(GameAction::Left), 0.0);
        assert_eq!(state.dual_axis(GameAction::Up), Vec2::ZERO);
    }

    #[test]
    fn test_action_state_is_generic_over_actionlike() {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Reflect)]
        enum CustomAction {
            #[default]
            Fire,
        }

        impl Actionlike for CustomAction {
            fn all() -> Vec<Self> {
                vec![Self::Fire]
            }
            fn display_name(&self) -> &'static str {
                "Fire"
            }
        }

        let mut state: ActionState<CustomAction> = ActionState::default();
        state.set_pressed(CustomAction::Fire, true);

        assert!(state.pressed(CustomAction::Fire));
        assert!(state.just_pressed(CustomAction::Fire));
    }

    /// Spawn two gamepads owned by different players and press South on the
    /// first. Player 0 must see it; player 1 must not.
    #[test]
    fn test_player_action_state_isolates_players() {
        let mut app = App::new();
        app.init_resource::<ActionState>()
            .init_resource::<ActionMap>()
            .init_resource::<PlayerActionState>()
            .init_resource::<PlayerActionMap>()
            .init_resource::<PlayerDeviceSettings>()
            .init_resource::<ControllerConfig>()
            .init_resource::<ControllerOwnership>()
            .init_resource::<VirtualAxisBindings>()
            .init_resource::<VirtualDPadBindings>()
            .init_resource::<PlayerVirtualAxisBindings>()
            .init_resource::<PlayerVirtualDPadBindings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(PreUpdate, update_player_action_state);

        let pad_a = app.world_mut().spawn(Gamepad::default()).id();
        let pad_b = app.world_mut().spawn(Gamepad::default()).id();

        {
            let mut ownership = app.world_mut().resource_mut::<ControllerOwnership>();
            ownership.assign(pad_a, PlayerId::new(0));
            ownership.assign(pad_b, PlayerId::new(1));
        }

        if let Some(mut pad) = app.world_mut().get_mut::<Gamepad>(pad_a) {
            pad.digital_mut().press(GamepadButton::South);
        }

        app.update();

        let players = app.world().resource::<PlayerActionState>();
        assert!(
            players.pressed(PlayerId::new(0), GameAction::Confirm),
            "player 0 owns the pressing pad"
        );
        assert!(
            !players.pressed(PlayerId::new(1), GameAction::Confirm),
            "player 1 must not see player 0's button"
        );

        // The global resource stays the union, so single-player code works.
        assert!(
            app.world()
                .resource::<ActionState>()
                .pressed(GameAction::Confirm)
        );
    }

    /// With no assigned gamepad the per-player map stays empty and the global
    /// resource is left to `update_action_state`.
    #[test]
    fn test_player_action_state_empty_without_assignments() {
        let mut app = App::new();
        app.init_resource::<ActionState>()
            .init_resource::<ActionMap>()
            .init_resource::<PlayerActionState>()
            .init_resource::<PlayerActionMap>()
            .init_resource::<PlayerDeviceSettings>()
            .init_resource::<ControllerConfig>()
            .init_resource::<ControllerOwnership>()
            .init_resource::<VirtualAxisBindings>()
            .init_resource::<VirtualDPadBindings>()
            .init_resource::<PlayerVirtualAxisBindings>()
            .init_resource::<PlayerVirtualDPadBindings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(PreUpdate, update_player_action_state);

        app.world_mut().spawn(Gamepad::default());
        app.update();

        let players = app.world().resource::<PlayerActionState>();
        assert_eq!(players.players().count(), 0);
    }

    /// A player with binding overrides but no pad reads keyboard and mouse.
    #[test]
    fn test_player_action_state_keyboard_fallback() {
        let mut app = App::new();
        app.init_resource::<ActionState>()
            .init_resource::<ActionMap>()
            .init_resource::<PlayerActionState>()
            .init_resource::<PlayerActionMap>()
            .init_resource::<PlayerDeviceSettings>()
            .init_resource::<ControllerConfig>()
            .init_resource::<ControllerOwnership>()
            .init_resource::<VirtualAxisBindings>()
            .init_resource::<VirtualDPadBindings>()
            .init_resource::<PlayerVirtualAxisBindings>()
            .init_resource::<PlayerVirtualDPadBindings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(PreUpdate, update_player_action_state);

        // One assigned pad, so the per-player path activates.
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        app.world_mut()
            .resource_mut::<ControllerOwnership>()
            .assign(pad, PlayerId::new(0));

        // Player 1 has no pad but does have a binding override.
        {
            let mut maps = app.world_mut().resource_mut::<PlayerActionMap>();
            maps.entry(PlayerId::new(1))
                .bind_key(GameAction::Confirm, KeyCode::Space);
        }

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);

        app.update();

        let players = app.world().resource::<PlayerActionState>();
        assert!(
            players.pressed(PlayerId::new(1), GameAction::Confirm),
            "keyboard player should read its own key binding"
        );
        assert!(!players.pressed(PlayerId::new(0), GameAction::Confirm));
    }
}
