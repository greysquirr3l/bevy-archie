//! Controller remapping system.
//!
//! This module allows players to remap controller buttons at runtime.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::actions::{ActionMap, GameAction};

/// The current state of the remapping system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, States, Hash)]
pub enum RemappingState {
    /// Not currently remapping.
    #[default]
    Inactive,
    /// Waiting for the player to press a button.
    WaitingForInput,
}

/// Resource tracking the current remapping operation.
#[derive(Debug, Clone, Default, Resource)]
pub struct RemappingContext {
    /// The action being remapped.
    pub action: Option<GameAction>,
    /// Timeout timer for the remap operation.
    pub timeout: f32,
    /// Maximum time to wait for input.
    pub max_timeout: f32,
}

impl RemappingContext {
    /// Start a new remapping operation.
    pub fn start(&mut self, action: GameAction, timeout: f32) {
        self.action = Some(action);
        self.timeout = timeout;
        self.max_timeout = timeout;
    }

    /// Cancel the current remapping operation.
    pub fn cancel(&mut self) {
        self.action = None;
        self.timeout = 0.0;
    }

    /// Check if remapping is active.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.action.is_some()
    }

    /// Get the remaining time as a percentage (0.0 - 1.0).
    #[must_use]
    pub fn time_remaining_percent(&self) -> f32 {
        if self.max_timeout > 0.0 {
            self.timeout / self.max_timeout
        } else {
            0.0
        }
    }
}

/// What to do when a player picks a button that another action uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConflictBehavior {
    /// Send [`RemapEvent::Conflict`] and keep waiting for another button.
    #[default]
    Reject,
    /// Give the other action the buttons the remapped action had before.
    ///
    /// Every action that uses the picked button gets them. The remap is still rejected if
    /// one of those actions is not [remappable](crate::actions::Actionlike::is_remappable), or is
    /// [required](crate::actions::Actionlike::is_required) and would be left without a button.
    Swap,
}

/// Settings for remapping.
#[derive(Debug, Clone, Resource)]
pub struct RemappingSettings {
    /// What to do when the picked button is in use.
    pub on_conflict: ConflictBehavior,
    /// Button that cancels remapping, B / Circle by default. It cannot be assigned. With
    /// `None`, every button can be assigned and only Escape cancels.
    pub cancel_button: Option<GamepadButton>,
}

impl Default for RemappingSettings {
    fn default() -> Self {
        Self {
            on_conflict: ConflictBehavior::Reject,
            cancel_button: Some(GamepadButton::East),
        }
    }
}

/// Buttons a player can assign.
const ASSIGNABLE_BUTTONS: [GamepadButton; 15] = [
    GamepadButton::South,
    GamepadButton::East,
    GamepadButton::North,
    GamepadButton::West,
    GamepadButton::LeftTrigger,
    GamepadButton::RightTrigger,
    GamepadButton::LeftTrigger2,
    GamepadButton::RightTrigger2,
    GamepadButton::LeftThumb,
    GamepadButton::RightThumb,
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
    GamepadButton::DPadLeft,
    GamepadButton::DPadRight,
    GamepadButton::Select,
];

/// Event to start remapping an action.
#[derive(Debug, Clone, Message)]
pub struct StartRemapEvent {
    /// The action to remap.
    pub action: GameAction,
    /// Timeout in seconds (default: 5.0).
    pub timeout: f32,
}

impl StartRemapEvent {
    /// Create a new remap event with default timeout.
    #[must_use]
    pub fn new(action: GameAction) -> Self {
        Self {
            action,
            timeout: 5.0,
        }
    }

    /// Create a new remap event with custom timeout.
    #[must_use]
    pub fn with_timeout(action: GameAction, timeout: f32) -> Self {
        Self { action, timeout }
    }
}

/// Event fired when remapping completes.
#[derive(Debug, Clone, Message)]
pub enum RemapEvent {
    /// Remapping was successful.
    Success {
        /// The action that was remapped.
        action: GameAction,
        /// The new button binding.
        button: GamepadButton,
    },
    /// Remapping was cancelled.
    Cancelled {
        /// The action that was being remapped.
        action: GameAction,
    },
    /// Remapping timed out.
    TimedOut {
        /// The action that was being remapped.
        action: GameAction,
    },
    /// Another action gave up the picked button under [`ConflictBehavior::Swap`]. Sent
    /// after [`RemapEvent::Success`], once for each such action.
    Swapped {
        /// The action that was remapped.
        action: GameAction,
        /// The action that gave up the button.
        other_action: GameAction,
        /// Every button that action has now.
        other_buttons: Vec<GamepadButton>,
    },
    /// The button is already bound to another action.
    Conflict {
        /// The action being remapped.
        action: GameAction,
        /// The conflicting action.
        conflicting_action: GameAction,
        /// The button that caused the conflict.
        button: GamepadButton,
    },
}

/// Saved controller bindings for persistence.
///
/// Holds gamepad button bindings only. Stick, keyboard and mouse bindings are not saved.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Resource)]
pub struct SavedBindings {
    /// Custom gamepad button bindings.
    #[serde(default)]
    pub gamepad: std::collections::HashMap<GameAction, Vec<GamepadButton>>,
}

impl SavedBindings {
    /// Apply saved bindings to an action map.
    pub fn apply_to(&self, action_map: &mut ActionMap) {
        for (action, buttons) in &self.gamepad {
            action_map.gamepad_bindings.remove(action);
            for button in buttons {
                action_map.bind_gamepad(*action, *button);
            }
        }
    }

    /// Save current bindings from an action map.
    pub fn save_from(&mut self, action_map: &ActionMap) {
        self.gamepad.clone_from(&action_map.gamepad_bindings);
    }
}

/// Component for a remap button UI element.
#[derive(Debug, Clone, Component)]
pub struct RemapButton {
    /// The action this button remaps.
    pub action: GameAction,
}

/// System to handle starting a remap operation.
pub fn handle_start_remap(
    mut events: MessageReader<StartRemapEvent>,
    mut context: ResMut<RemappingContext>,
    mut next_state: ResMut<NextState<RemappingState>>,
) {
    for event in events.read() {
        context.start(event.action, event.timeout);
        next_state.set(RemappingState::WaitingForInput);
    }
}

/// System to handle input during remapping.
///
/// [`RemappingSettings`] decides what happens to a button that another action uses.
#[expect(
    clippy::too_many_arguments,
    reason = "Bevy system signature; params are all distinct resources"
)]
pub fn handle_remap_input(
    mut context: ResMut<RemappingContext>,
    mut action_map: ResMut<ActionMap>,
    mut remap_events: MessageWriter<RemapEvent>,
    mut next_state: ResMut<NextState<RemappingState>>,
    time: Res<Time>,
    gamepads: Query<&Gamepad>,
    keyboard: Res<ButtonInput<KeyCode>>,
    settings: Res<RemappingSettings>,
) {
    let Some(action) = context.action else {
        return;
    };

    // Check for cancel (Escape key or the cancel button)
    if keyboard.just_pressed(KeyCode::Escape) {
        remap_events.write(RemapEvent::Cancelled { action });
        context.cancel();
        next_state.set(RemappingState::Inactive);
        return;
    }

    for gamepad in gamepads.iter() {
        if settings
            .cancel_button
            .is_some_and(|button| gamepad.just_pressed(button))
        {
            remap_events.write(RemapEvent::Cancelled { action });
            context.cancel();
            next_state.set(RemappingState::Inactive);
            return;
        }
    }

    // Check for button press to remap
    let picked = gamepads.iter().find_map(|gamepad| {
        ASSIGNABLE_BUTTONS
            .into_iter()
            .find(|button| gamepad.just_pressed(*button))
    });
    if let Some(button) = picked {
        match rebind(&mut action_map, action, button, settings.on_conflict) {
            Ok(swapped) => {
                remap_events.write(RemapEvent::Success { action, button });
                for (other_action, other_buttons) in swapped {
                    remap_events.write(RemapEvent::Swapped {
                        action,
                        other_action,
                        other_buttons,
                    });
                }
                context.cancel();
                next_state.set(RemappingState::Inactive);
            }
            Err(conflicting_action) => {
                remap_events.write(RemapEvent::Conflict {
                    action,
                    conflicting_action,
                    button,
                });
            }
        }
        return;
    }

    // Update timeout
    context.timeout -= time.delta_secs();
    if context.timeout <= 0.0 {
        remap_events.write(RemapEvent::TimedOut { action });
        context.cancel();
        next_state.set(RemappingState::Inactive);
    }
}

/// Actions that gave up a button, with the buttons each has now.
type Swaps = Vec<(GameAction, Vec<GamepadButton>)>;

/// Make `button` the only button of `action`. Stick bindings stay.
///
/// Fails with the action that stands in the way, changing nothing.
fn rebind(
    action_map: &mut ActionMap,
    action: GameAction,
    button: GamepadButton,
    on_conflict: ConflictBehavior,
) -> Result<Swaps, GameAction> {
    let old = action_map
        .gamepad_bindings
        .get(&action)
        .cloned()
        .unwrap_or_default();
    let others: Vec<GameAction> = GameAction::all()
        .iter()
        .copied()
        .filter(|other| {
            *other != action
                && action_map
                    .gamepad_bindings
                    .get(other)
                    .is_some_and(|buttons| buttons.contains(&button))
        })
        .collect();

    let mut swaps = Swaps::new();
    match on_conflict {
        ConflictBehavior::Reject => {
            if let Some(other) = others.first() {
                return Err(*other);
            }
        }
        // An action that already shares the button keeps sharing it
        ConflictBehavior::Swap if old.contains(&button) => {}
        ConflictBehavior::Swap => {
            for other in others {
                let mut buttons = action_map
                    .gamepad_bindings
                    .get(&other)
                    .cloned()
                    .unwrap_or_default();
                buttons.retain(|bound| *bound != button);
                for bound in &old {
                    if !buttons.contains(bound) {
                        buttons.push(*bound);
                    }
                }
                if !other.is_remappable() || (other.is_required() && buttons.is_empty()) {
                    return Err(other);
                }
                swaps.push((other, buttons));
            }
        }
    }

    for (other, buttons) in &swaps {
        action_map.gamepad_bindings.insert(*other, buttons.clone());
    }
    action_map.gamepad_bindings.insert(action, vec![button]);
    Ok(swaps)
}

/// System to reset bindings to defaults.
pub fn reset_bindings_to_default(mut action_map: ResMut<ActionMap>) {
    *action_map = ActionMap::default();
}

/// Add remapping systems to the app.
pub(crate) fn add_remapping_systems(app: &mut App) {
    app.init_state::<RemappingState>()
        .init_resource::<RemappingContext>()
        .init_resource::<SavedBindings>()
        .init_resource::<RemappingSettings>()
        .add_message::<StartRemapEvent>()
        .add_message::<RemapEvent>()
        .add_systems(
            Update,
            (
                handle_start_remap,
                handle_remap_input.run_if(in_state(RemappingState::WaitingForInput)),
            )
                .chain(),
        );
}
