//! Input action mapping system.
//!
//! This module provides an abstraction layer over raw input,
//! allowing games to define logical actions that can be bound
//! to various input sources.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::Hash;

use crate::multiplayer::{ControllerOwnership, PlayerActionMap, PlayerActionState, PlayerId};
use crate::virtual_input::{
    PlayerVirtualAxisBindings, PlayerVirtualDPadBindings, VirtualAxis, VirtualAxisBindings,
    VirtualDPad, VirtualDPadBindings,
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
#[derive(Debug, Clone, Resource, Serialize, Deserialize, Reflect)]
#[reflect(Resource)]
pub struct ActionMap {
    /// Gamepad button bindings
    #[reflect(ignore)]
    #[serde(skip)]
    pub gamepad_bindings: HashMap<GameAction, Vec<GamepadButton>>,

    /// Gamepad axis bindings (action -> (axis, direction, threshold))
    #[reflect(ignore)]
    #[serde(skip)]
    pub axis_bindings: HashMap<GameAction, Vec<(GamepadAxis, AxisDirection, f32)>>,

    /// Keyboard bindings
    #[reflect(ignore)]
    #[serde(skip)]
    pub key_bindings: HashMap<GameAction, Vec<KeyCode>>,

    /// Mouse button bindings
    #[reflect(ignore)]
    #[serde(skip)]
    pub mouse_bindings: HashMap<GameAction, Vec<MouseButton>>,
}

impl Default for ActionMap {
    fn default() -> Self {
        let mut map = Self {
            gamepad_bindings: HashMap::new(),
            axis_bindings: HashMap::new(),
            key_bindings: HashMap::new(),
            mouse_bindings: HashMap::new(),
        };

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

impl ActionMap {
    /// Bind a gamepad button to an action.
    pub fn bind_gamepad(&mut self, action: GameAction, button: GamepadButton) {
        self.gamepad_bindings
            .entry(action)
            .or_default()
            .push(button);
    }

    /// Bind a gamepad axis to an action.
    pub fn bind_axis(
        &mut self,
        action: GameAction,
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
    pub fn bind_key(&mut self, action: GameAction, key: KeyCode) {
        self.key_bindings.entry(action).or_default().push(key);
    }

    /// Bind a mouse button to an action.
    pub fn bind_mouse(&mut self, action: GameAction, button: MouseButton) {
        self.mouse_bindings.entry(action).or_default().push(button);
    }

    /// Clear all bindings for an action.
    pub fn clear_bindings(&mut self, action: GameAction) {
        self.gamepad_bindings.remove(&action);
        self.axis_bindings.remove(&action);
        self.key_bindings.remove(&action);
        self.mouse_bindings.remove(&action);
    }

    /// Clear only gamepad bindings for an action.
    pub fn clear_gamepad_bindings(&mut self, action: GameAction) {
        self.gamepad_bindings.remove(&action);
        self.axis_bindings.remove(&action);
    }

    /// Get the primary gamepad button for an action (for icon display).
    #[must_use]
    pub fn primary_gamepad_button(&self, action: GameAction) -> Option<GamepadButton> {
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
}

impl<A: Actionlike> Default for ActionState<A> {
    fn default() -> Self {
        Self {
            pressed: HashMap::new(),
            just_pressed: HashMap::new(),
            just_released: HashMap::new(),
            values: HashMap::new(),
            signed_values: HashMap::new(),
            dual_axis_values: HashMap::new(),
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
    #[must_use]
    pub fn just_pressed(&self, action: A) -> bool {
        self.just_pressed.get(&action).copied().unwrap_or(false)
    }

    /// Check if an action was just released this frame.
    #[must_use]
    pub fn just_released(&self, action: A) -> bool {
        self.just_released.get(&action).copied().unwrap_or(false)
    }

    /// Get the analog value of an action (0.0 - 1.0).
    #[must_use]
    pub fn value(&self, action: A) -> f32 {
        self.values.get(&action).copied().unwrap_or(0.0)
    }

    /// Get the signed value of an action (-1.0 - 1.0).
    ///
    /// Unlike [`ActionState::value`], this is not clamped to the positive range,
    /// so it can represent a [`VirtualAxis`](crate::virtual_input::VirtualAxis)
    /// composite. Falls back to [`ActionState::value`] when no signed value is set.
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

    /// Reset `just_pressed` and `just_released` flags.
    pub(crate) fn reset_frame_state(&mut self) {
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
    pub(crate) fn set_pressed(&mut self, action: A, pressed: bool) {
        let was_pressed = self.pressed.get(&action).copied().unwrap_or(false);

        if pressed && !was_pressed {
            self.just_pressed.insert(action, true);
        } else if !pressed && was_pressed {
            self.just_released.insert(action, true);
        }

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

/// System to update action states from input.
pub fn update_action_state(
    mut state: ResMut<ActionState>,
    action_map: Res<ActionMap>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gamepads: Query<&Gamepad>,
    virtual_axes: Res<VirtualAxisBindings>,
    virtual_dpads: Res<VirtualDPadBindings>,
) {
    // Reset frame state
    state.reset_frame_state();
    state.clear_values();

    // Check all actions
    for action in GameAction::all() {
        let mut pressed = false;
        let mut value = 0.0f32;

        // Check keyboard bindings
        if let Some(keys) = action_map.key_bindings.get(action) {
            for key in keys {
                if keyboard.pressed(*key) {
                    pressed = true;
                    value = 1.0;
                    break;
                }
            }
        }

        // Check mouse bindings
        if !pressed && let Some(buttons) = action_map.mouse_bindings.get(action) {
            for button in buttons {
                if mouse_buttons.pressed(*button) {
                    pressed = true;
                    value = 1.0;
                    break;
                }
            }
        }

        // Check gamepad bindings
        if !pressed {
            for gamepad in gamepads.iter() {
                // Check button bindings
                if let Some(buttons) = action_map.gamepad_bindings.get(action) {
                    for button_type in buttons {
                        if gamepad.pressed(*button_type) {
                            pressed = true;
                            value = 1.0;
                            break;
                        }
                    }
                }

                // Check axis bindings
                if !pressed && let Some(axes) = action_map.axis_bindings.get(action) {
                    for (axis_type, direction, threshold) in axes {
                        if let Some(axis_value) = gamepad.get(*axis_type) {
                            let check_value = match direction {
                                AxisDirection::Positive => axis_value,
                                AxisDirection::Negative => -axis_value,
                            };

                            if check_value > *threshold {
                                pressed = true;
                                value = value.max(check_value);
                            }
                        }
                    }
                }

                if pressed {
                    break;
                }
            }
        }

        state.set_pressed(*action, pressed);
        state.set_value(*action, value);
    }

    // Virtual composites layer on top of raw bindings so both remain usable.
    for (action, axis) in &virtual_axes.axes {
        let axis_value = axis.value(&keyboard, &gamepads);
        state.set_signed_value(*action, axis_value);
        state.set_pressed(*action, axis_value.abs() > 0.0);
    }

    for (action, dpad) in &virtual_dpads.dpads {
        let vec = dpad.axis_pair(&keyboard, &gamepads);
        state.set_dual_axis(*action, vec);
        state.set_signed_value(*action, vec.x);
        state.set_pressed(*action, vec != Vec2::ZERO);
    }
}

/// System to update per-player action states from the gamepad each player owns.
///
/// A player's state is built only from the gamepad [`ControllerOwnership`] assigns
/// to them, so one player pressing a button no longer registers for the others.
/// A player with a [`PlayerActionMap`] override but no assigned gamepad reads
/// keyboard and mouse instead.
///
/// When nothing is assigned this system does nothing, leaving the global
/// [`ActionState`] to be filled by [`update_action_state`]. When at least one
/// gamepad is assigned it also rebuilds the global resource as the union of every
/// player's state, so single-player code keeps reading `Res<ActionState>`.
///
/// Must run after [`update_action_state`].
/// Fill one player's state from their assigned gamepad only.
fn read_pad_into(state: &mut ActionState, bindings: &ActionMap, gamepad: &Gamepad) {
    state.reset_frame_state();
    state.clear_values();

    for action in GameAction::all() {
        let mut pressed = false;
        let mut value = 0.0f32;

        if let Some(buttons) = bindings.gamepad_bindings.get(action) {
            for button in buttons {
                if gamepad.pressed(*button) {
                    pressed = true;
                    value = 1.0;
                    break;
                }
            }
        }

        if !pressed && let Some(axes) = bindings.axis_bindings.get(action) {
            for (axis_type, direction, threshold) in axes {
                if let Some(axis_value) = gamepad.get(*axis_type) {
                    let check_value = match direction {
                        AxisDirection::Positive => axis_value,
                        AxisDirection::Negative => -axis_value,
                    };

                    if check_value > *threshold {
                        pressed = true;
                        value = value.max(check_value);
                    }
                }
            }
        }

        state.set_pressed(*action, pressed);
        state.set_value(*action, value);
    }
}

/// Fill one player's state from keyboard, mouse, and their virtual composites.
fn read_keyboard_into(
    state: &mut ActionState,
    bindings: &ActionMap,
    keyboard: &ButtonInput<KeyCode>,
    mouse_buttons: &ButtonInput<MouseButton>,
    axes: &HashMap<GameAction, VirtualAxis>,
    dpads: &HashMap<GameAction, VirtualDPad>,
    gamepads: &Query<&Gamepad>,
) {
    state.reset_frame_state();
    state.clear_values();

    for action in GameAction::all() {
        let key_pressed = bindings
            .key_bindings
            .get(action)
            .is_some_and(|keys| keys.iter().any(|key| keyboard.pressed(*key)));
        let pressed = key_pressed
            || bindings
                .mouse_bindings
                .get(action)
                .is_some_and(|buttons| buttons.iter().any(|button| mouse_buttons.pressed(*button)));

        state.set_pressed(*action, pressed);
        state.set_value(*action, if pressed { 1.0 } else { 0.0 });
    }

    for (action, axis) in axes {
        let axis_value = axis.value(keyboard, gamepads);
        state.set_signed_value(*action, axis_value);
        state.set_pressed(*action, axis_value.abs() > 0.0);
    }

    for (action, dpad) in dpads {
        let vec = dpad.axis_pair(keyboard, gamepads);
        state.set_dual_axis(*action, vec);
        state.set_signed_value(*action, vec.x);
        state.set_pressed(*action, vec != Vec2::ZERO);
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Bevy system signature; params are all distinct resources"
)]
pub fn update_player_action_state(
    mut players: ResMut<PlayerActionState>,
    mut global: ResMut<ActionState>,
    player_maps: Res<PlayerActionMap>,
    action_map: Res<ActionMap>,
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
    let owned: Vec<(PlayerId, &Gamepad)> = gamepads
        .iter()
        .filter_map(|(entity, gamepad)| ownership.get_owner(entity).map(|player| (player, gamepad)))
        .collect();

    if owned.is_empty() {
        players.clear();
        return;
    }

    // Players with an assigned pad read only that pad.
    for (player, gamepad) in &owned {
        let bindings = player_maps.get(*player).unwrap_or(&action_map);
        read_pad_into(players.entry(*player), bindings, gamepad);
    }

    // Players with binding overrides but no pad fall back to keyboard and mouse.
    let pad_owners: Vec<PlayerId> = owned.iter().map(|(player, _)| *player).collect();
    for player in [0u8, 1, 2, 3].map(PlayerId::new) {
        if pad_owners.contains(&player) {
            continue;
        }
        let Some(bindings) = player_maps.get(player) else {
            continue;
        };

        read_keyboard_into(
            players.entry(player),
            bindings,
            &keyboard,
            &mouse_buttons,
            player_axes.axes_for(player, &virtual_axes),
            player_dpads.dpads_for(player, &virtual_dpads),
            &all_gamepads,
        );
    }

    // Rebuild the global resource as the union of every player's state.
    let states: Vec<ActionState> = players
        .players()
        .filter_map(|player| players.get(player).cloned())
        .collect();

    for action in GameAction::all() {
        let pressed = states.iter().any(|state| state.pressed(*action));
        let value = states
            .iter()
            .map(|state| state.value(*action))
            .fold(0.0f32, f32::max);
        let signed = states
            .iter()
            .map(|state| state.signed_value(*action))
            .fold(0.0f32, |acc, v| if v.abs() > acc.abs() { v } else { acc });
        let dual = states
            .iter()
            .map(|state| state.dual_axis(*action))
            .find(|vec| *vec != Vec2::ZERO)
            .unwrap_or(Vec2::ZERO);

        global.set_pressed(*action, pressed);
        global.set_value(*action, value);
        global.set_signed_value(*action, signed);
        global.set_dual_axis(*action, dual);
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
        (update_action_state, update_player_action_state).chain(),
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
