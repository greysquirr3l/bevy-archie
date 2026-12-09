//! Button chords and input clash detection.
//!
//! This module provides chord (button combination) support and
//! clash detection strategies for handling overlapping inputs.
//!
//! # Example
//!
//! ```rust,no_run
//! use bevy_archie::chords::{ButtonChord, ClashStrategy};
//! use bevy::prelude::*;
//!
//! // Create a chord that requires Ctrl+Shift+C
//! let chord = ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::ShiftLeft, KeyCode::KeyC]);
//! ```

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::actions::{ActionState, GameAction};
use crate::multiplayer::{ControllerOwnership, PlayerActionState, PlayerId};
use crate::plugin::ControllerSystemSet;
use crate::virtual_input::VirtualButton;

/// A chord of buttons that must all be pressed simultaneously.
///
/// Chords are used to create complex input combinations like
/// Ctrl+Shift+C or LB+RB on a gamepad.
#[derive(Debug, Clone, Default, Reflect)]
pub struct ButtonChord {
    /// The buttons that make up this chord
    #[reflect(ignore)]
    buttons: Vec<VirtualButton>,
}

impl ButtonChord {
    /// Create a new empty chord.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a chord from an iterator of buttons.
    #[must_use]
    pub fn from_buttons(buttons: impl IntoIterator<Item = VirtualButton>) -> Self {
        Self {
            buttons: buttons.into_iter().collect(),
        }
    }

    /// Create a chord from keyboard keys.
    #[must_use]
    pub fn from_keys(keys: &[KeyCode]) -> Self {
        Self {
            buttons: keys.iter().map(|k| VirtualButton::Key(*k)).collect(),
        }
    }

    /// Create a chord from gamepad buttons.
    #[must_use]
    pub fn from_gamepad_buttons(buttons: &[GamepadButton]) -> Self {
        Self {
            buttons: buttons.iter().map(|b| VirtualButton::Gamepad(*b)).collect(),
        }
    }

    /// Add a button to this chord.
    #[must_use]
    pub fn with(mut self, button: impl Into<VirtualButton>) -> Self {
        self.buttons.push(button.into());
        self
    }

    /// Add multiple buttons to this chord.
    #[must_use]
    pub fn with_multiple(
        mut self,
        buttons: impl IntoIterator<Item = impl Into<VirtualButton>>,
    ) -> Self {
        self.buttons.extend(buttons.into_iter().map(Into::into));
        self
    }

    /// Get the buttons in this chord.
    #[must_use]
    pub fn buttons(&self) -> &[VirtualButton] {
        &self.buttons
    }

    /// Get the number of buttons in this chord.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buttons.len()
    }

    /// Check if this chord is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buttons.is_empty()
    }

    /// Check if all buttons in this chord are pressed.
    #[must_use]
    pub fn is_pressed(&self, keyboard: &ButtonInput<KeyCode>, gamepads: &Query<&Gamepad>) -> bool {
        if self.buttons.is_empty() {
            return false;
        }
        self.buttons
            .iter()
            .all(|b| b.is_pressed(keyboard, gamepads))
    }

    /// Check if all buttons are pressed, including mouse.
    #[must_use]
    pub fn is_pressed_with_mouse(
        &self,
        keyboard: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
        gamepads: &Query<&Gamepad>,
    ) -> bool {
        if self.buttons.is_empty() {
            return false;
        }
        self.buttons
            .iter()
            .all(|b| b.is_pressed_with_mouse(keyboard, mouse, gamepads))
    }

    /// Check if all buttons are pressed on one specific gamepad.
    ///
    /// Keyboard and mouse buttons are still read from the shared input
    /// resources; gamepad buttons are only counted on `gamepad`, so a chord
    /// cannot be completed by another player's controller.
    #[must_use]
    pub fn is_pressed_on(
        &self,
        gamepad: &Gamepad,
        keyboard: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
    ) -> bool {
        if self.buttons.is_empty() {
            return false;
        }
        self.buttons.iter().all(|b| match b {
            VirtualButton::Key(key) => keyboard.pressed(*key),
            VirtualButton::Mouse(button) => mouse.pressed(*button),
            VirtualButton::Gamepad(button) => gamepad.pressed(*button),
        })
    }

    /// Check if this chord clashes with another chord.
    ///
    /// Two chords clash if one is a subset of the other.
    #[must_use]
    pub fn clashes_with(&self, other: &Self) -> bool {
        if self.is_empty() || other.is_empty() {
            return false;
        }

        let self_set: HashSet<_> = self.buttons.iter().collect();
        let other_set: HashSet<_> = other.buttons.iter().collect();

        // Check if one is a subset of the other
        self_set.is_subset(&other_set) || other_set.is_subset(&self_set)
    }

    /// Decompose this chord into its basic input buttons.
    #[must_use]
    pub fn decompose(&self) -> Vec<VirtualButton> {
        self.buttons.clone()
    }
}

impl PartialEq for ButtonChord {
    fn eq(&self, other: &Self) -> bool {
        if self.buttons.len() != other.buttons.len() {
            return false;
        }
        let self_set: HashSet<_> = self.buttons.iter().collect();
        let other_set: HashSet<_> = other.buttons.iter().collect();
        self_set == other_set
    }
}

impl Eq for ButtonChord {}

impl std::hash::Hash for ButtonChord {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // Sort buttons for consistent hashing regardless of order
        let mut sorted: Vec<_> = self.buttons.iter().collect();
        sorted.sort_by_key(|b| format!("{b:?}"));
        for button in sorted {
            button.hash(state);
        }
    }
}

/// Strategy for resolving input clashes.
///
/// When multiple actions are bound to overlapping inputs (e.g., "A" and "Ctrl+A"),
/// this strategy determines which actions are triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Reflect)]
pub enum ClashStrategy {
    /// Prioritize the longest chord (most buttons).
    ///
    /// If Ctrl+Shift+A is pressed and there are bindings for:
    /// - A
    /// - Ctrl+A
    /// - Ctrl+Shift+A
    ///
    /// Only Ctrl+Shift+A will trigger.
    #[default]
    PrioritizeLongest,

    /// Trigger all matching actions.
    ///
    /// All three bindings (A, Ctrl+A, Ctrl+Shift+A) would trigger.
    UseAll,

    /// Prioritize the first registered action.
    ///
    /// Whichever action was registered first will trigger.
    PrioritizeFirst,

    /// Only trigger exact matches (no chord subset matching).
    ///
    /// Only Ctrl+Shift+A would trigger; A and Ctrl+A would not.
    ExactOnly,
}

/// A chord binding that associates a chord with an action value.
#[derive(Debug, Clone)]
pub struct ChordBinding<A> {
    /// The chord to match
    pub chord: ButtonChord,
    /// The action to trigger
    pub action: A,
    /// Priority for clash resolution (higher = more priority)
    pub priority: i32,
}

impl<A> ChordBinding<A> {
    /// Create a new chord binding.
    pub fn new(chord: ButtonChord, action: A) -> Self {
        Self {
            chord,
            action,
            priority: 0,
        }
    }

    /// Create a binding with a specific priority.
    pub fn with_priority(chord: ButtonChord, action: A, priority: i32) -> Self {
        Self {
            chord,
            action,
            priority,
        }
    }
}

/// Resolves clashes between multiple pressed chords.
pub fn resolve_clashes<A: Clone>(
    pressed_bindings: &[ChordBinding<A>],
    strategy: ClashStrategy,
) -> Vec<A> {
    if pressed_bindings.is_empty() {
        return Vec::new();
    }

    match strategy {
        ClashStrategy::UseAll => pressed_bindings.iter().map(|b| b.action.clone()).collect(),
        ClashStrategy::PrioritizeLongest => {
            // Group by chord length, take the longest
            let max_len = pressed_bindings
                .iter()
                .map(|b| b.chord.len())
                .max()
                .unwrap_or(0);
            pressed_bindings
                .iter()
                .filter(|b| b.chord.len() == max_len)
                .map(|b| b.action.clone())
                .collect()
        }
        ClashStrategy::PrioritizeFirst => {
            // Just take the first one
            pressed_bindings
                .first()
                .map(|b| b.action.clone())
                .into_iter()
                .collect()
        }
        ClashStrategy::ExactOnly => {
            // Only include chords that don't clash with longer chords
            let mut result = Vec::new();
            for binding in pressed_bindings {
                let is_subset_of_longer = pressed_bindings.iter().any(|other| {
                    other.chord.len() > binding.chord.len()
                        && binding.chord.clashes_with(&other.chord)
                });
                if !is_subset_of_longer {
                    result.push(binding.action.clone());
                }
            }
            result
        }
    }
}

/// A modified key that acts as a button.
///
/// This is useful for treating modifier keys (Ctrl, Shift, Alt) as buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect)]
pub enum ModifierKey {
    /// Control key (either left or right)
    Control,
    /// Shift key (either left or right)
    Shift,
    /// Alt key (either left or right)
    Alt,
    /// Super/Windows/Command key (either left or right)
    Super,
}

impl ModifierKey {
    /// Check if this modifier is pressed.
    #[must_use]
    pub fn is_pressed(self, keyboard: &ButtonInput<KeyCode>) -> bool {
        match self {
            Self::Control => {
                keyboard.pressed(KeyCode::ControlLeft) || keyboard.pressed(KeyCode::ControlRight)
            }
            Self::Shift => {
                keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight)
            }
            Self::Alt => keyboard.pressed(KeyCode::AltLeft) || keyboard.pressed(KeyCode::AltRight),
            Self::Super => {
                keyboard.pressed(KeyCode::SuperLeft) || keyboard.pressed(KeyCode::SuperRight)
            }
        }
    }
}

/// Register chord types with the app.
pub(crate) fn register_chord_types(app: &mut App) {
    app.register_type::<ButtonChord>()
        .register_type::<ClashStrategy>()
        .register_type::<ModifierKey>()
        .init_resource::<ChordBindings>()
        .init_resource::<ChordStrategy>();
}

/// Resource holding [`ButtonChord`] bindings for [`GameAction`]s.
///
/// Applied by [`update_chord_actions`] in [`PreUpdate`] after
/// [`crate::actions::update_action_state`], so a chord press layers on top of
/// the raw bindings rather than replacing them.
///
/// ```rust,no_run
/// # use bevy::prelude::*;
/// # use bevy_archie::prelude::*;
/// fn setup(mut chords: ResMut<ChordBindings>) {
///     let chord = ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::KeyC]);
///     chords.bind(ChordBinding::with_priority(chord, GameAction::Confirm, 10));
/// }
/// ```
#[derive(Resource, Debug, Clone, Default)]
pub struct ChordBindings {
    /// All registered chord bindings.
    pub bindings: Vec<ChordBinding<GameAction>>,
}

impl ChordBindings {
    /// Create an empty binding set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a chord binding.
    pub fn bind(&mut self, binding: ChordBinding<GameAction>) -> &mut Self {
        self.bindings.push(binding);
        self
    }

    /// Remove every binding for an action.
    pub fn clear_action(&mut self, action: GameAction) -> &mut Self {
        self.bindings.retain(|binding| binding.action != action);
        self
    }

    /// Remove all bindings.
    pub fn clear(&mut self) -> &mut Self {
        self.bindings.clear();
        self
    }
}

/// Resource controlling how clashing chord bindings are resolved.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct ChordStrategy {
    /// The clash resolution strategy.
    pub strategy: ClashStrategy,
}

/// Per-player [`ChordBindings`], keyed by [`PlayerId`].
///
/// A player without an entry falls back to the global [`ChordBindings`].
#[derive(Resource, Debug, Clone, Default)]
pub struct PlayerChordBindings {
    /// Player -> that player's chord bindings.
    bindings: HashMap<PlayerId, Vec<ChordBinding<GameAction>>>,
}

impl PlayerChordBindings {
    /// Create an empty binding set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a chord binding for one player.
    pub fn bind(&mut self, player: PlayerId, binding: ChordBinding<GameAction>) -> &mut Self {
        self.bindings.entry(player).or_default().push(binding);
        self
    }

    /// The bindings for a player, falling back to the global bindings.
    #[must_use]
    pub fn bindings_for<'a>(
        &'a self,
        player: PlayerId,
        global: &'a ChordBindings,
    ) -> &'a [ChordBinding<GameAction>] {
        self.bindings
            .get(&player)
            .map_or(&global.bindings[..], Vec::as_slice)
    }

    /// Whether this player has their own bindings.
    #[must_use]
    pub fn contains(&self, player: PlayerId) -> bool {
        self.bindings.contains_key(&player)
    }

    /// Remove every binding for a player.
    pub fn remove(&mut self, player: PlayerId) -> &mut Self {
        self.bindings.remove(&player);
        self
    }

    /// Remove all bindings.
    pub fn clear(&mut self) -> &mut Self {
        self.bindings.clear();
        self
    }
}

/// Resolve the actions currently triggered by a set of chord bindings.
///
/// Gamepad buttons are only considered pressed on `owned_pad` when one is
/// given, so a chord cannot be completed by another player's controller.
fn resolve_chord_actions(
    bindings: &[ChordBinding<GameAction>],
    strategy: ClashStrategy,
    keyboard: &ButtonInput<KeyCode>,
    mouse_buttons: &ButtonInput<MouseButton>,
    owned_pad: Option<&Gamepad>,
    all_gamepads: &Query<&Gamepad>,
) -> Vec<GameAction> {
    if bindings.is_empty() {
        return Vec::new();
    }

    let pressed: Vec<ChordBinding<GameAction>> = bindings
        .iter()
        .filter(|binding| match owned_pad {
            Some(pad) => binding.chord.is_pressed_on(pad, keyboard, mouse_buttons),
            None => binding
                .chord
                .is_pressed_with_mouse(keyboard, mouse_buttons, all_gamepads),
        })
        .cloned()
        .collect();

    resolve_clashes(&pressed, strategy)
}

/// System that evaluates chord bindings and applies them to [`ActionState`].
pub fn update_chord_actions(
    mut state: ResMut<ActionState>,
    chords: Res<ChordBindings>,
    strategy: Res<ChordStrategy>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gamepads: Query<&Gamepad>,
) {
    for action in resolve_chord_actions(
        &chords.bindings,
        strategy.strategy,
        &keyboard,
        &mouse_buttons,
        None,
        &gamepads,
    ) {
        state.set_pressed(action, true);
        state.set_value(action, 1.0);
    }
}

/// System that evaluates per-player chord bindings.
///
/// Each player's chords are matched against that player's own gamepad (from
/// [`ControllerOwnership`](crate::multiplayer::ControllerOwnership)) so a chord
/// pressed by one player never fires for another.
#[expect(
    clippy::too_many_arguments,
    reason = "Bevy system signature; params are all distinct resources"
)]
pub fn update_player_chord_actions(
    mut players: ResMut<PlayerActionState>,
    mut global: ResMut<ActionState>,
    player_chords: Res<PlayerChordBindings>,
    chords: Res<ChordBindings>,
    strategy: Res<ChordStrategy>,
    ownership: Res<ControllerOwnership>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gamepads: Query<(Entity, &Gamepad)>,
    all_gamepads: Query<&Gamepad>,
) {
    let owner_pads: Vec<(PlayerId, Option<&Gamepad>)> = players
        .players()
        .map(|player| {
            let pad = ownership
                .get_gamepad(player)
                .and_then(|entity| gamepads.get(entity).ok())
                .map(|(_, pad)| pad);
            (player, pad)
        })
        .collect();

    for (player, pad) in owner_pads {
        let bindings = player_chords.bindings_for(player, &chords);
        let actions = resolve_chord_actions(
            bindings,
            strategy.strategy,
            &keyboard,
            &mouse_buttons,
            pad,
            &all_gamepads,
        );

        if actions.is_empty() {
            continue;
        }

        let Some(state) = players.get_mut(player) else {
            continue;
        };

        for action in actions {
            state.set_pressed(action, true);
            state.set_value(action, 1.0);
            global.set_pressed(action, true);
            global.set_value(action, 1.0);
        }
    }
}

/// Add chord systems to the app.
pub(crate) fn add_chord_systems(app: &mut App) {
    app.init_resource::<PlayerChordBindings>();
    app.add_systems(
        PreUpdate,
        (
            update_chord_actions.after(crate::actions::update_action_state),
            update_player_chord_actions.after(crate::actions::update_player_action_state),
        )
            .in_set(ControllerSystemSet::Actions),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chord_creation() {
        let chord = ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::KeyC]);
        assert_eq!(chord.len(), 2);
        assert!(!chord.is_empty());
    }

    #[test]
    fn test_chord_with_builder() {
        let chord = ButtonChord::new()
            .with(KeyCode::ControlLeft)
            .with(KeyCode::ShiftLeft)
            .with(KeyCode::KeyC);
        assert_eq!(chord.len(), 3);
    }

    #[test]
    fn test_chord_equality() {
        let chord1 = ButtonChord::from_keys(&[KeyCode::KeyA, KeyCode::KeyB]);
        let chord2 = ButtonChord::from_keys(&[KeyCode::KeyB, KeyCode::KeyA]);
        assert_eq!(chord1, chord2); // Order independent
    }

    #[test]
    fn test_chord_clash_detection() {
        let short = ButtonChord::from_keys(&[KeyCode::KeyA]);
        let long = ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::KeyA]);
        let unrelated = ButtonChord::from_keys(&[KeyCode::KeyB]);

        assert!(short.clashes_with(&long)); // A is subset of Ctrl+A
        assert!(long.clashes_with(&short));
        assert!(!short.clashes_with(&unrelated));
    }

    #[test]
    fn test_clash_strategy_prioritize_longest() {
        let bindings = vec![
            ChordBinding::new(ButtonChord::from_keys(&[KeyCode::KeyA]), "A"),
            ChordBinding::new(
                ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::KeyA]),
                "Ctrl+A",
            ),
        ];

        let result = resolve_clashes(&bindings, ClashStrategy::PrioritizeLongest);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], "Ctrl+A");
    }

    #[test]
    fn test_clash_strategy_use_all() {
        let bindings = vec![
            ChordBinding::new(ButtonChord::from_keys(&[KeyCode::KeyA]), "A"),
            ChordBinding::new(
                ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::KeyA]),
                "Ctrl+A",
            ),
        ];

        let result = resolve_clashes(&bindings, ClashStrategy::UseAll);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn test_modifier_key() {
        // Can't test is_pressed without a World, but can test enum variants
        assert_ne!(ModifierKey::Control, ModifierKey::Shift);
        assert_ne!(ModifierKey::Alt, ModifierKey::Super);
    }

    #[test]
    fn test_chord_bindings_bind_and_clear() {
        let mut bindings = ChordBindings::new();
        let chord = ButtonChord::from_keys(&[KeyCode::ControlLeft, KeyCode::KeyC]);

        bindings.bind(ChordBinding::with_priority(chord, GameAction::Confirm, 10));
        bindings.bind(ChordBinding::new(
            ButtonChord::from_keys(&[KeyCode::KeyX]),
            GameAction::Cancel,
        ));

        assert_eq!(bindings.bindings.len(), 2);

        bindings.clear_action(GameAction::Confirm);
        assert_eq!(bindings.bindings.len(), 1);
        assert_eq!(bindings.bindings[0].action, GameAction::Cancel);

        bindings.clear();
        assert!(bindings.bindings.is_empty());
    }

    #[test]
    fn test_player_chord_bindings_fall_back_to_global() {
        let mut global = ChordBindings::new();
        global.bind(ChordBinding::new(
            ButtonChord::from_keys(&[KeyCode::KeyA]),
            GameAction::Confirm,
        ));

        let mut per_player = PlayerChordBindings::new();
        per_player.bind(
            PlayerId::new(1),
            ChordBinding::new(
                ButtonChord::from_gamepad_buttons(&[GamepadButton::South]),
                GameAction::Cancel,
            ),
        );

        assert!(per_player.contains(PlayerId::new(1)));
        assert!(!per_player.contains(PlayerId::new(0)));

        // Player 1 uses their own bindings, player 0 inherits the global ones.
        let p1 = per_player.bindings_for(PlayerId::new(1), &global);
        assert_eq!(p1.len(), 1);
        assert_eq!(p1[0].action, GameAction::Cancel);

        let p0 = per_player.bindings_for(PlayerId::new(0), &global);
        assert_eq!(p0.len(), 1);
        assert_eq!(p0[0].action, GameAction::Confirm);
    }

    #[test]
    fn test_chord_is_not_pressed_by_another_players_gamepad() {
        let chord = ButtonChord::from_gamepad_buttons(&[
            GamepadButton::LeftTrigger,
            GamepadButton::RightTrigger,
        ]);

        let keyboard = ButtonInput::<KeyCode>::default();
        let mouse = ButtonInput::<MouseButton>::default();

        let mut mine = Gamepad::default();
        mine.digital_mut().press(GamepadButton::LeftTrigger);
        mine.digital_mut().press(GamepadButton::RightTrigger);

        let mut theirs = Gamepad::default();
        theirs.digital_mut().press(GamepadButton::LeftTrigger);
        theirs.digital_mut().press(GamepadButton::RightTrigger);

        // Both pads have the buttons down, but a chord scoped to one pad only
        // reads that pad.
        assert!(chord.is_pressed_on(&mine, &keyboard, &mouse));
        assert!(chord.is_pressed_on(&theirs, &keyboard, &mouse));

        let mut partial = Gamepad::default();
        partial.digital_mut().press(GamepadButton::LeftTrigger);
        assert!(!chord.is_pressed_on(&partial, &keyboard, &mouse));
    }
}
