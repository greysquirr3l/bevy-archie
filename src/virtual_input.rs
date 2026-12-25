//! Virtual input composites for creating complex input bindings.
//!
//! This module provides virtual axis and D-pad types that compose
//! multiple button inputs into unified axis values, similar to
//! leafwing-input-manager's approach.
//!
//! # Example
//!
//! ```rust,no_run
//! use bevy_archie::virtual_input::{VirtualAxis, VirtualDPad};
//! use bevy::prelude::*;
//!
//! // Create a virtual axis from two keys
//! let horizontal = VirtualAxis::from_keys(KeyCode::KeyA, KeyCode::KeyD);
//!
//! // Create a virtual D-pad from WASD
//! let movement = VirtualDPad::wasd();
//!
//! // Create a virtual D-pad from arrow keys
//! let arrows = VirtualDPad::arrow_keys();
//! ```

use bevy::prelude::*;
use std::collections::HashMap;

use crate::actions::GameAction;
use crate::multiplayer::PlayerId;

/// A virtual axis that combines two button inputs into a single axis value.
///
/// The axis value ranges from -1.0 to 1.0:
/// - Negative button pressed: -1.0
/// - Positive button pressed: 1.0
/// - Both or neither pressed: 0.0
#[derive(Debug, Clone, Reflect)]
pub struct VirtualAxis {
    /// The button that produces negative values (-1.0)
    pub negative: VirtualButton,
    /// The button that produces positive values (+1.0)
    pub positive: VirtualButton,
}

impl VirtualAxis {
    /// Create a new virtual axis from two buttons.
    #[must_use]
    pub const fn new(negative: VirtualButton, positive: VirtualButton) -> Self {
        Self { negative, positive }
    }

    /// Create a virtual axis from two keyboard keys.
    #[must_use]
    pub const fn from_keys(negative: KeyCode, positive: KeyCode) -> Self {
        Self {
            negative: VirtualButton::Key(negative),
            positive: VirtualButton::Key(positive),
        }
    }

    /// Create a virtual axis from two gamepad buttons.
    #[must_use]
    pub const fn from_gamepad(negative: GamepadButton, positive: GamepadButton) -> Self {
        Self {
            negative: VirtualButton::Gamepad(negative),
            positive: VirtualButton::Gamepad(positive),
        }
    }

    /// Horizontal arrow keys (Left = negative, Right = positive).
    #[must_use]
    pub const fn horizontal_arrow_keys() -> Self {
        Self::from_keys(KeyCode::ArrowLeft, KeyCode::ArrowRight)
    }

    /// Vertical arrow keys (Down = negative, Up = positive).
    #[must_use]
    pub const fn vertical_arrow_keys() -> Self {
        Self::from_keys(KeyCode::ArrowDown, KeyCode::ArrowUp)
    }

    /// A/D keys for horizontal movement.
    #[must_use]
    pub const fn ad() -> Self {
        Self::from_keys(KeyCode::KeyA, KeyCode::KeyD)
    }

    /// W/S keys for vertical movement.
    #[must_use]
    pub const fn ws() -> Self {
        Self::from_keys(KeyCode::KeyS, KeyCode::KeyW)
    }

    /// Horizontal D-pad (Left = negative, Right = positive).
    #[must_use]
    pub const fn horizontal_dpad() -> Self {
        Self::from_gamepad(GamepadButton::DPadLeft, GamepadButton::DPadRight)
    }

    /// Vertical D-pad (Down = negative, Up = positive).
    #[must_use]
    pub const fn vertical_dpad() -> Self {
        Self::from_gamepad(GamepadButton::DPadDown, GamepadButton::DPadUp)
    }

    /// Horizontal face buttons (West = negative, East = positive).
    #[must_use]
    pub const fn horizontal_face_buttons() -> Self {
        Self::from_gamepad(GamepadButton::West, GamepadButton::East)
    }

    /// Vertical face buttons (South = negative, North = positive).
    #[must_use]
    pub const fn vertical_face_buttons() -> Self {
        Self::from_gamepad(GamepadButton::South, GamepadButton::North)
    }

    /// Get the axis value based on current input state.
    #[must_use]
    pub fn value(&self, keyboard: &ButtonInput<KeyCode>, gamepads: &Query<&Gamepad>) -> f32 {
        self.value_with(|button| button.is_pressed(keyboard, gamepads))
    }

    /// Get the axis value, asking `is_pressed` about each button.
    pub(crate) fn value_with(&self, is_pressed: impl Fn(&VirtualButton) -> bool) -> f32 {
        let neg = is_pressed(&self.negative);
        let pos = is_pressed(&self.positive);

        match (neg, pos) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            _ => 0.0,
        }
    }
}

/// A virtual D-pad that combines four button inputs into a 2D axis value.
///
/// The output is a `Vec2` where:
/// - X ranges from -1.0 (left) to 1.0 (right)
/// - Y ranges from -1.0 (down) to 1.0 (up)
#[derive(Debug, Clone, Reflect)]
pub struct VirtualDPad {
    /// Button for up direction (+Y)
    pub up: VirtualButton,
    /// Button for down direction (-Y)
    pub down: VirtualButton,
    /// Button for left direction (-X)
    pub left: VirtualButton,
    /// Button for right direction (+X)
    pub right: VirtualButton,
}

impl VirtualDPad {
    /// Create a new virtual D-pad from four buttons.
    #[must_use]
    pub const fn new(
        up: VirtualButton,
        down: VirtualButton,
        left: VirtualButton,
        right: VirtualButton,
    ) -> Self {
        Self {
            up,
            down,
            left,
            right,
        }
    }

    /// Create a virtual D-pad from four keyboard keys.
    #[must_use]
    pub const fn from_keys(up: KeyCode, down: KeyCode, left: KeyCode, right: KeyCode) -> Self {
        Self {
            up: VirtualButton::Key(up),
            down: VirtualButton::Key(down),
            left: VirtualButton::Key(left),
            right: VirtualButton::Key(right),
        }
    }

    /// Create a virtual D-pad from four gamepad buttons.
    #[must_use]
    pub const fn from_gamepad(
        up: GamepadButton,
        down: GamepadButton,
        left: GamepadButton,
        right: GamepadButton,
    ) -> Self {
        Self {
            up: VirtualButton::Gamepad(up),
            down: VirtualButton::Gamepad(down),
            left: VirtualButton::Gamepad(left),
            right: VirtualButton::Gamepad(right),
        }
    }

    /// WASD keys for movement.
    #[must_use]
    pub const fn wasd() -> Self {
        Self::from_keys(KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD)
    }

    /// Arrow keys for movement.
    #[must_use]
    pub const fn arrow_keys() -> Self {
        Self::from_keys(
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
        )
    }

    /// Gamepad D-pad.
    #[must_use]
    pub const fn dpad() -> Self {
        Self::from_gamepad(
            GamepadButton::DPadUp,
            GamepadButton::DPadDown,
            GamepadButton::DPadLeft,
            GamepadButton::DPadRight,
        )
    }

    /// Gamepad face buttons (North/South/West/East).
    #[must_use]
    pub const fn face_buttons() -> Self {
        Self::from_gamepad(
            GamepadButton::North,
            GamepadButton::South,
            GamepadButton::West,
            GamepadButton::East,
        )
    }

    /// Get the 2D axis value based on current input state.
    #[must_use]
    pub fn axis_pair(&self, keyboard: &ButtonInput<KeyCode>, gamepads: &Query<&Gamepad>) -> Vec2 {
        self.axis_pair_with(|button| button.is_pressed(keyboard, gamepads))
    }

    /// Get the 2D value, asking `is_pressed` about each button.
    pub(crate) fn axis_pair_with(&self, is_pressed: impl Fn(&VirtualButton) -> bool) -> Vec2 {
        let up = is_pressed(&self.up);
        let down = is_pressed(&self.down);
        let left = is_pressed(&self.left);
        let right = is_pressed(&self.right);

        let x = match (left, right) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            _ => 0.0,
        };

        let y = match (down, up) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            _ => 0.0,
        };

        Vec2::new(x, y)
    }

    /// Get the normalized 2D axis value (unit length when diagonal).
    #[must_use]
    pub fn axis_pair_normalized(
        &self,
        keyboard: &ButtonInput<KeyCode>,
        gamepads: &Query<&Gamepad>,
    ) -> Vec2 {
        let value = self.axis_pair(keyboard, gamepads);
        if value.length_squared() > 0.0 {
            value.normalize()
        } else {
            Vec2::ZERO
        }
    }
}

/// A virtual 3D D-pad for 6-directional input.
#[derive(Debug, Clone, Reflect)]
pub struct VirtualDPad3D {
    /// Button for up direction (+Y)
    pub up: VirtualButton,
    /// Button for down direction (-Y)
    pub down: VirtualButton,
    /// Button for left direction (-X)
    pub left: VirtualButton,
    /// Button for right direction (+X)
    pub right: VirtualButton,
    /// Button for forward direction (+Z)
    pub forward: VirtualButton,
    /// Button for backward direction (-Z)
    pub backward: VirtualButton,
}

impl VirtualDPad3D {
    /// Create a new 3D virtual D-pad.
    #[must_use]
    pub const fn new(
        up: VirtualButton,
        down: VirtualButton,
        left: VirtualButton,
        right: VirtualButton,
        forward: VirtualButton,
        backward: VirtualButton,
    ) -> Self {
        Self {
            up,
            down,
            left,
            right,
            forward,
            backward,
        }
    }

    /// Get the 3D axis value.
    #[must_use]
    pub fn axis_triple(&self, keyboard: &ButtonInput<KeyCode>, gamepads: &Query<&Gamepad>) -> Vec3 {
        let up = self.up.is_pressed(keyboard, gamepads);
        let down = self.down.is_pressed(keyboard, gamepads);
        let left = self.left.is_pressed(keyboard, gamepads);
        let right = self.right.is_pressed(keyboard, gamepads);
        let forward = self.forward.is_pressed(keyboard, gamepads);
        let backward = self.backward.is_pressed(keyboard, gamepads);

        let x = match (left, right) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            _ => 0.0,
        };

        let y = match (down, up) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            _ => 0.0,
        };

        let z = match (backward, forward) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            _ => 0.0,
        };

        Vec3::new(x, y, z)
    }
}

/// A virtual button that can be either a keyboard key or gamepad button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
pub enum VirtualButton {
    /// A keyboard key
    Key(KeyCode),
    /// A gamepad button
    Gamepad(GamepadButton),
    /// A mouse button
    Mouse(MouseButton),
}

impl VirtualButton {
    /// Check if this virtual button is currently pressed.
    ///
    /// Always `false` for a mouse button; use [`Self::is_pressed_with_mouse`] for those.
    #[must_use]
    pub fn is_pressed(&self, keyboard: &ButtonInput<KeyCode>, gamepads: &Query<&Gamepad>) -> bool {
        match self {
            Self::Key(key) => keyboard.pressed(*key),
            Self::Gamepad(button) => gamepads.iter().any(|gamepad| gamepad.pressed(*button)),
            Self::Mouse(_) => false, // Mouse handled separately
        }
    }

    /// Check if this virtual button is pressed, reading gamepad buttons from one pad only.
    pub(crate) fn is_pressed_on(
        &self,
        keyboard: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
        gamepad: &Gamepad,
    ) -> bool {
        match self {
            Self::Key(key) => keyboard.pressed(*key),
            Self::Gamepad(button) => gamepad.pressed(*button),
            Self::Mouse(button) => mouse.pressed(*button),
        }
    }

    /// Check if this virtual button is pressed, including mouse buttons.
    #[must_use]
    pub fn is_pressed_with_mouse(
        &self,
        keyboard: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
        gamepads: &Query<&Gamepad>,
    ) -> bool {
        match self {
            Self::Key(key) => keyboard.pressed(*key),
            Self::Gamepad(button) => gamepads.iter().any(|gamepad| gamepad.pressed(*button)),
            Self::Mouse(button) => mouse.pressed(*button),
        }
    }
}

impl From<KeyCode> for VirtualButton {
    fn from(key: KeyCode) -> Self {
        Self::Key(key)
    }
}

impl From<GamepadButton> for VirtualButton {
    fn from(button: GamepadButton) -> Self {
        Self::Gamepad(button)
    }
}

impl From<MouseButton> for VirtualButton {
    fn from(button: MouseButton) -> Self {
        Self::Mouse(button)
    }
}

/// Resource holding [`VirtualAxis`] composites keyed by action.
///
/// These are applied by [`update_action_state`](crate::actions::update_action_state)
/// on top of the raw button/axis bindings, so an action can be driven by both a
/// keyboard composite and a physical analog stick.
///
/// ```rust,no_run
/// # use bevy::prelude::*;
/// # use bevy_archie::prelude::*;
/// fn setup(mut axes: ResMut<VirtualAxisBindings>) {
///     axes.bind(GameAction::Left, VirtualAxis::ad());
/// }
/// ```
#[derive(Resource, Debug, Clone, Default)]
pub struct VirtualAxisBindings {
    /// Action -> virtual axis composites.
    pub axes: HashMap<GameAction, VirtualAxis>,
}

impl VirtualAxisBindings {
    /// Create an empty binding set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind a virtual axis to an action, replacing any existing binding.
    pub fn bind(&mut self, action: GameAction, axis: VirtualAxis) -> &mut Self {
        self.axes.insert(action, axis);
        self
    }

    /// Remove the virtual axis bound to an action.
    pub fn unbind(&mut self, action: GameAction) -> &mut Self {
        self.axes.remove(&action);
        self
    }

    /// Whether the action has a virtual axis bound.
    #[must_use]
    pub fn contains(&self, action: GameAction) -> bool {
        self.axes.contains_key(&action)
    }
}

/// Resource holding [`VirtualDPad`] composites keyed by action.
///
/// Applied by [`update_action_state`](crate::actions::update_action_state); the
/// resulting 2D vector is available from
/// [`ActionState::dual_axis`](crate::actions::ActionState::dual_axis).
#[derive(Resource, Debug, Clone, Default)]
pub struct VirtualDPadBindings {
    /// Action -> virtual D-pad composites.
    pub dpads: HashMap<GameAction, VirtualDPad>,
}

impl VirtualDPadBindings {
    /// Create an empty binding set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind a virtual D-pad to an action, replacing any existing binding.
    pub fn bind(&mut self, action: GameAction, dpad: VirtualDPad) -> &mut Self {
        self.dpads.insert(action, dpad);
        self
    }

    /// Remove the virtual D-pad bound to an action.
    pub fn unbind(&mut self, action: GameAction) -> &mut Self {
        self.dpads.remove(&action);
        self
    }

    /// Whether the action has a virtual D-pad bound.
    #[must_use]
    pub fn contains(&self, action: GameAction) -> bool {
        self.dpads.contains_key(&action)
    }
}

/// Per-player [`VirtualAxisBindings`], keyed by [`PlayerId`].
///
/// A player without an entry falls back to the global [`VirtualAxisBindings`].
#[derive(Resource, Debug, Clone, Default)]
pub struct PlayerVirtualAxisBindings {
    /// Player -> action -> virtual axis composites.
    axes: HashMap<PlayerId, HashMap<GameAction, VirtualAxis>>,
}

impl PlayerVirtualAxisBindings {
    /// Create an empty binding set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind a virtual axis to an action for one player.
    pub fn bind(&mut self, player: PlayerId, action: GameAction, axis: VirtualAxis) -> &mut Self {
        self.axes.entry(player).or_default().insert(action, axis);
        self
    }

    /// The axes bound for a player, falling back to the global bindings.
    #[must_use]
    pub fn axes_for<'a>(
        &'a self,
        player: PlayerId,
        global: &'a VirtualAxisBindings,
    ) -> &'a HashMap<GameAction, VirtualAxis> {
        self.axes.get(&player).unwrap_or(&global.axes)
    }

    /// Whether this player has their own overrides.
    #[must_use]
    pub fn contains(&self, player: PlayerId) -> bool {
        self.axes.contains_key(&player)
    }

    /// Remove every override for a player.
    pub fn remove(&mut self, player: PlayerId) -> &mut Self {
        self.axes.remove(&player);
        self
    }

    /// Remove all overrides.
    pub fn clear(&mut self) -> &mut Self {
        self.axes.clear();
        self
    }
}

/// Per-player [`VirtualDPadBindings`], keyed by [`PlayerId`].
///
/// A player without an entry falls back to the global [`VirtualDPadBindings`].
#[derive(Resource, Debug, Clone, Default)]
pub struct PlayerVirtualDPadBindings {
    /// Player -> action -> virtual D-pad composites.
    dpads: HashMap<PlayerId, HashMap<GameAction, VirtualDPad>>,
}

impl PlayerVirtualDPadBindings {
    /// Create an empty binding set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind a virtual D-pad to an action for one player.
    pub fn bind(&mut self, player: PlayerId, action: GameAction, dpad: VirtualDPad) -> &mut Self {
        self.dpads.entry(player).or_default().insert(action, dpad);
        self
    }

    /// The D-pads bound for a player, falling back to the global bindings.
    #[must_use]
    pub fn dpads_for<'a>(
        &'a self,
        player: PlayerId,
        global: &'a VirtualDPadBindings,
    ) -> &'a HashMap<GameAction, VirtualDPad> {
        self.dpads.get(&player).unwrap_or(&global.dpads)
    }

    /// Whether this player has their own overrides.
    #[must_use]
    pub fn contains(&self, player: PlayerId) -> bool {
        self.dpads.contains_key(&player)
    }

    /// Remove every override for a player.
    pub fn remove(&mut self, player: PlayerId) -> &mut Self {
        self.dpads.remove(&player);
        self
    }

    /// Remove all overrides.
    pub fn clear(&mut self) -> &mut Self {
        self.dpads.clear();
        self
    }
}

/// Register virtual input types with the app.
pub(crate) fn register_virtual_input_types(app: &mut App) {
    app.register_type::<VirtualAxis>()
        .register_type::<VirtualDPad>()
        .register_type::<VirtualDPad3D>()
        .register_type::<VirtualButton>()
        .init_resource::<VirtualAxisBindings>()
        .init_resource::<VirtualDPadBindings>()
        .init_resource::<PlayerVirtualAxisBindings>()
        .init_resource::<PlayerVirtualDPadBindings>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_virtual_axis_wasd() {
        let axis = VirtualAxis::ad();
        assert!(matches!(axis.negative, VirtualButton::Key(KeyCode::KeyA)));
        assert!(matches!(axis.positive, VirtualButton::Key(KeyCode::KeyD)));
    }

    #[test]
    fn test_virtual_dpad_wasd() {
        let dpad = VirtualDPad::wasd();
        assert!(matches!(dpad.up, VirtualButton::Key(KeyCode::KeyW)));
        assert!(matches!(dpad.down, VirtualButton::Key(KeyCode::KeyS)));
        assert!(matches!(dpad.left, VirtualButton::Key(KeyCode::KeyA)));
        assert!(matches!(dpad.right, VirtualButton::Key(KeyCode::KeyD)));
    }

    #[test]
    fn test_virtual_dpad_arrow_keys() {
        let dpad = VirtualDPad::arrow_keys();
        assert!(matches!(dpad.up, VirtualButton::Key(KeyCode::ArrowUp)));
        assert!(matches!(dpad.down, VirtualButton::Key(KeyCode::ArrowDown)));
        assert!(matches!(dpad.left, VirtualButton::Key(KeyCode::ArrowLeft)));
        assert!(matches!(
            dpad.right,
            VirtualButton::Key(KeyCode::ArrowRight)
        ));
    }

    #[test]
    fn test_virtual_dpad_gamepad() {
        let dpad = VirtualDPad::dpad();
        assert!(matches!(
            dpad.up,
            VirtualButton::Gamepad(GamepadButton::DPadUp)
        ));
        assert!(matches!(
            dpad.down,
            VirtualButton::Gamepad(GamepadButton::DPadDown)
        ));
    }

    #[test]
    fn test_virtual_button_from() {
        let key: VirtualButton = KeyCode::Space.into();
        assert!(matches!(key, VirtualButton::Key(KeyCode::Space)));

        let button: VirtualButton = GamepadButton::South.into();
        assert!(matches!(
            button,
            VirtualButton::Gamepad(GamepadButton::South)
        ));

        let mouse: VirtualButton = MouseButton::Left.into();
        assert!(matches!(mouse, VirtualButton::Mouse(MouseButton::Left)));
    }

    #[test]
    fn test_virtual_axis_bindings_bind_and_unbind() {
        let mut bindings = VirtualAxisBindings::new();

        assert!(!bindings.contains(GameAction::Left));

        bindings.bind(GameAction::Left, VirtualAxis::ad());
        assert!(bindings.contains(GameAction::Left));

        bindings.unbind(GameAction::Left);
        assert!(!bindings.contains(GameAction::Left));
    }

    #[test]
    fn test_virtual_dpad_bindings_bind_replaces_previous() {
        let mut bindings = VirtualDPadBindings::new();

        bindings.bind(GameAction::Up, VirtualDPad::wasd());
        bindings.bind(GameAction::Up, VirtualDPad::arrow_keys());

        assert_eq!(bindings.dpads.len(), 1);
        assert!(matches!(
            bindings.dpads[&GameAction::Up].up,
            VirtualButton::Key(KeyCode::ArrowUp)
        ));
    }

    #[test]
    fn test_player_virtual_axis_bindings_fall_back_to_global() {
        let mut global = VirtualAxisBindings::new();
        global.bind(
            GameAction::Left,
            VirtualAxis::from_keys(KeyCode::KeyA, KeyCode::KeyD),
        );

        let mut per_player = PlayerVirtualAxisBindings::new();
        per_player.bind(
            PlayerId::new(1),
            GameAction::Right,
            VirtualAxis::from_keys(KeyCode::ArrowLeft, KeyCode::ArrowRight),
        );

        assert!(per_player.contains(PlayerId::new(1)));
        assert!(!per_player.contains(PlayerId::new(0)));

        // Player 1 has their own axis; player 0 inherits the global one.
        let p1 = per_player.axes_for(PlayerId::new(1), &global);
        assert_eq!(p1.len(), 1);
        assert!(p1.contains_key(&GameAction::Right));

        let p0 = per_player.axes_for(PlayerId::new(0), &global);
        assert_eq!(p0.len(), 1);
        assert!(p0.contains_key(&GameAction::Left));
    }

    #[test]
    fn test_player_virtual_dpad_bindings_fall_back_to_global() {
        let mut global = VirtualDPadBindings::new();
        global.bind(GameAction::Up, VirtualDPad::wasd());

        let mut per_player = PlayerVirtualDPadBindings::new();
        per_player.bind(
            PlayerId::new(2),
            GameAction::Down,
            VirtualDPad::arrow_keys(),
        );

        assert!(per_player.contains(PlayerId::new(2)));

        let p2 = per_player.dpads_for(PlayerId::new(2), &global);
        assert_eq!(p2.len(), 1);
        assert!(matches!(
            p2[&GameAction::Down].up,
            VirtualButton::Key(KeyCode::ArrowUp)
        ));

        let p0 = per_player.dpads_for(PlayerId::new(0), &global);
        assert_eq!(p0.len(), 1);
        assert!(p0.contains_key(&GameAction::Up));
    }
}
