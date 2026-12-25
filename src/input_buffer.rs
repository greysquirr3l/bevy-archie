//! Input buffering and combo detection.
//!
//! This module provides input buffering for fighting games and action games,
//! allowing detection of input sequences and combos.

use bevy::prelude::*;
use std::collections::HashMap;
use std::time::Duration;

use crate::actions::{ActionState, GameAction};
use crate::multiplayer::{PlayerActionState, PlayerId};

/// Maximum size of input buffer.
const MAX_BUFFER_SIZE: usize = 32;

/// Retention window used by [`InputBuffer::default`], matching [`Combo`]'s
/// default window so a freshly-initialised buffer can actually match a combo.
const DEFAULT_WINDOW: Duration = Duration::from_millis(500);

/// A buffered input entry.
#[derive(Debug, Clone)]
pub struct BufferedInput {
    /// The action that was pressed.
    pub action: GameAction,
    /// Time when it was pressed.
    pub timestamp: f64,
    /// Whether it's still being held.
    pub held: bool,
}

/// Input buffer resource for storing recent inputs.
#[derive(Debug, Clone, Resource)]
pub struct InputBuffer {
    /// Ring buffer of recent inputs.
    pub inputs: Vec<BufferedInput>,
    /// Buffer window duration.
    pub window: Duration,
    /// Current game time.
    pub current_time: f64,
}

impl Default for InputBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_WINDOW)
    }
}

impl InputBuffer {
    /// Create a new input buffer with specified window.
    #[must_use]
    pub fn new(window: Duration) -> Self {
        Self {
            inputs: Vec::with_capacity(MAX_BUFFER_SIZE),
            window,
            current_time: 0.0,
        }
    }

    /// Add an input to the buffer.
    pub fn push(&mut self, action: GameAction, held: bool) {
        let input = BufferedInput {
            action,
            timestamp: self.current_time,
            held,
        };

        self.inputs.push(input);

        // Limit buffer size
        if self.inputs.len() > MAX_BUFFER_SIZE {
            self.inputs.remove(0);
        }

        // Clean old inputs
        self.clean_old_inputs();
    }

    /// Clean inputs outside the window.
    fn clean_old_inputs(&mut self) {
        let cutoff = self.current_time - self.window.as_secs_f64();
        self.inputs.retain(|input| input.timestamp >= cutoff);
    }

    /// Check if a sequence of actions was performed, oldest action first.
    ///
    /// Other actions may come in between. The whole sequence must fit in `window`.
    #[must_use]
    pub fn check_sequence(&self, sequence: &[GameAction], window: Duration) -> bool {
        self.sequence_completed_at(sequence, window).is_some()
    }

    /// When the latest full match of `sequence` was completed, if there is one.
    fn sequence_completed_at(&self, sequence: &[GameAction], window: Duration) -> Option<f64> {
        let (last, earlier) = sequence.split_last()?;
        let window_secs = window.as_secs_f64();

        let mut recent = self.inputs.iter().rev();
        while let Some(end) = recent.next() {
            if end.action != *last {
                continue;
            }

            // Taking the nearest earlier match each time gives the shortest span.
            let mut before = recent.clone();
            let start = earlier.iter().rev().try_fold(end.timestamp, |_, action| {
                before
                    .find(|input| input.action == *action)
                    .map(|input| input.timestamp)
            });
            if start.is_some_and(|start| end.timestamp - start <= window_secs) {
                return Some(end.timestamp);
            }
        }

        None
    }

    /// Get the last N actions.
    #[must_use]
    pub fn last_actions(&self, count: usize) -> Vec<GameAction> {
        self.inputs
            .iter()
            .rev()
            .take(count)
            .map(|input| input.action)
            .collect()
    }

    /// Check for a specific action in the buffer.
    #[must_use]
    pub fn has_action(&self, action: GameAction, within: Duration) -> bool {
        let cutoff = self.current_time - within.as_secs_f64();
        self.inputs
            .iter()
            .rev()
            .any(|input| input.action == action && input.timestamp >= cutoff)
    }

    /// Clear the buffer.
    pub fn clear(&mut self) {
        self.inputs.clear();
    }
}

/// Combo definition.
#[derive(Debug, Clone)]
pub struct Combo {
    /// Name of the combo.
    pub name: String,
    /// Sequence of actions required.
    pub sequence: Vec<GameAction>,
    /// Maximum time from the first input of the sequence to the last.
    pub window: Duration,
    /// Whether this combo is enabled.
    pub enabled: bool,
}

impl Combo {
    /// Create a new combo.
    #[must_use]
    pub fn new(name: impl Into<String>, sequence: Vec<GameAction>) -> Self {
        Self {
            name: name.into(),
            sequence,
            window: Duration::from_millis(500),
            enabled: true,
        }
    }

    /// Set the window duration.
    ///
    /// A window longer than [`InputBuffer::window`] has no further effect, because
    /// older inputs have already left the buffer.
    #[must_use]
    pub const fn with_window(mut self, window: Duration) -> Self {
        self.window = window;
        self
    }

    /// Check if this combo matches the buffer.
    #[must_use]
    pub fn check(&self, buffer: &InputBuffer) -> bool {
        if !self.enabled {
            return false;
        }
        buffer.check_sequence(&self.sequence, self.window)
    }
}

/// Resource for managing combo definitions.
#[derive(Debug, Clone, Default, Resource)]
pub struct ComboRegistry {
    /// Registered combos.
    pub combos: Vec<Combo>,
}

impl ComboRegistry {
    /// Add a combo to the registry.
    pub fn register(&mut self, combo: Combo) {
        self.combos.push(combo);
    }

    /// Check all combos against buffer.
    #[must_use]
    pub fn check_combos(&self, buffer: &InputBuffer) -> Vec<String> {
        self.combos
            .iter()
            .filter(|combo| combo.check(buffer))
            .map(|combo| combo.name.clone())
            .collect()
    }
}

/// Names of the combos completed by an input newer than `seen`, which is then moved up
/// to the newest input. Each completed sequence is therefore reported once.
fn newly_completed(
    registry: &ComboRegistry,
    buffer: &InputBuffer,
    seen: &mut Option<f64>,
) -> Vec<String> {
    let Some(newest) = buffer.inputs.last().map(|input| input.timestamp) else {
        return Vec::new();
    };
    let previous = seen.replace(newest);
    if previous.is_some_and(|previous| newest <= previous) {
        return Vec::new();
    }

    registry
        .combos
        .iter()
        .filter(|combo| combo.enabled)
        .filter(|combo| {
            buffer
                .sequence_completed_at(&combo.sequence, combo.window)
                .is_some_and(|at| previous.is_none_or(|previous| at > previous))
        })
        .map(|combo| combo.name.clone())
        .collect()
}

/// Event fired once when a combo is completed.
#[derive(Debug, Clone, Message)]
pub struct ComboDetected {
    /// Name of the detected combo.
    pub combo: String,
    /// The gamepad that performed it.
    pub gamepad: Option<Entity>,
    /// The player that performed it, when per-player buffering is active.
    pub player: Option<PlayerId>,
}

/// Per-player input buffers, keyed by [`PlayerId`].
///
/// Without this, a combo entered by one player is buffered against the global
/// [`ActionState`] and fires for everyone. With it, each player's sequence is
/// tracked separately and [`ComboDetected::player`] says who performed it.
#[derive(Resource, Debug, Clone, Default)]
pub struct PlayerInputBuffers {
    /// Per-player buffers.
    buffers: HashMap<PlayerId, InputBuffer>,
}

impl PlayerInputBuffers {
    /// Create an empty per-player buffer set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Get a player's buffer, if that player has one.
    #[must_use]
    pub fn get(&self, player: PlayerId) -> Option<&InputBuffer> {
        self.buffers.get(&player)
    }

    /// Get a player's buffer, inserting an empty one if absent.
    pub fn entry(&mut self, player: PlayerId) -> &mut InputBuffer {
        self.buffers.entry(player).or_default()
    }

    /// Every player that currently has a buffer.
    pub fn players(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.buffers.keys().copied()
    }

    /// Remove a player's buffer.
    pub fn remove(&mut self, player: PlayerId) -> Option<InputBuffer> {
        self.buffers.remove(&player)
    }

    /// Remove every player's buffer.
    pub fn clear(&mut self) -> &mut Self {
        self.buffers.clear();
        self
    }
}

/// System to update the global input buffer with new inputs.
pub fn update_input_buffer(
    mut buffer: ResMut<InputBuffer>,
    action_state: Res<ActionState>,
    time: Res<Time>,
) {
    buffer.current_time = time.elapsed_secs_f64();

    // Add newly pressed actions to the buffer
    for action in GameAction::all() {
        let action = *action;

        if action_state.just_pressed(action) {
            // Push the action as pressed (held = true initially)
            buffer.push(action, true);
        }
    }
}

/// System to update per-player input buffers from each player's action state.
pub fn update_player_input_buffers(
    mut buffers: ResMut<PlayerInputBuffers>,
    players: Res<PlayerActionState>,
    time: Res<Time>,
) {
    let now = time.elapsed_secs_f64();

    for player in players.players() {
        let Some(state) = players.get(player) else {
            continue;
        };

        let buffer = buffers.entry(player);
        buffer.current_time = now;

        for action in GameAction::all() {
            if state.just_pressed(*action) {
                buffer.push(*action, true);
            }
        }
    }
}

/// System to detect combos.
pub fn detect_combos(
    buffer: Res<InputBuffer>,
    registry: Res<ComboRegistry>,
    mut combo_events: MessageWriter<ComboDetected>,
    mut seen: Local<Option<f64>>,
) {
    for combo_name in newly_completed(&registry, &buffer, &mut seen) {
        combo_events.write(ComboDetected {
            combo: combo_name,
            gamepad: None,
            player: None,
        });
    }
}

/// System to detect combos per player.
///
/// Emits a [`ComboDetected`] tagged with the performing player, so one player
/// entering a sequence no longer fires it for the whole couch.
pub fn detect_player_combos(
    buffers: Res<PlayerInputBuffers>,
    registry: Res<ComboRegistry>,
    mut combo_events: MessageWriter<ComboDetected>,
    mut seen: Local<bevy::platform::collections::HashMap<PlayerId, Option<f64>>>,
) {
    for player in buffers.players() {
        let Some(buffer) = buffers.get(player) else {
            continue;
        };

        for combo_name in newly_completed(&registry, buffer, seen.entry(player).or_default()) {
            combo_events.write(ComboDetected {
                combo: combo_name,
                gamepad: None,
                player: Some(player),
            });
        }
    }
}

/// Plugin for registering input buffer types.
pub(crate) fn register_input_buffer_types(app: &mut App) {
    app.init_resource::<InputBuffer>()
        .init_resource::<ComboRegistry>()
        .init_resource::<PlayerInputBuffers>()
        .add_message::<ComboDetected>();
}

/// Add input buffer systems to the app.
pub(crate) fn add_input_buffer_systems(app: &mut App) {
    app.add_systems(
        Update,
        (
            update_input_buffer,
            detect_combos,
            update_player_input_buffers,
            detect_player_combos,
        )
            .chain(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    /// Stand-in for an absent buffer; `check_combos` against it finds nothing.
    static EMPTY: LazyLock<InputBuffer> = LazyLock::new(InputBuffer::default);

    #[test]
    fn test_buffered_input_creation() {
        let input = BufferedInput {
            action: GameAction::Primary,
            timestamp: 1.0,
            held: true,
        };
        assert_eq!(input.action, GameAction::Primary);
        assert_eq!(input.timestamp, 1.0);
        assert!(input.held);
    }

    #[test]
    fn test_input_buffer_new() {
        let buffer = InputBuffer::new(Duration::from_millis(500));
        assert_eq!(buffer.window, Duration::from_millis(500));
        assert_eq!(buffer.inputs.len(), 0);
        assert_eq!(buffer.current_time, 0.0);
    }

    #[test]
    fn test_input_buffer_default() {
        let buffer = InputBuffer::default();
        assert_eq!(buffer.inputs.len(), 0);
        assert_eq!(buffer.current_time, 0.0);
    }

    #[test]
    #[expect(clippy::indexing_slicing, reason = "test verifies known buffer state")]
    fn test_input_buffer_push() {
        let mut buffer = InputBuffer::new(Duration::from_secs(1));
        buffer.push(GameAction::Primary, false);
        buffer.push(GameAction::Confirm, false);

        assert_eq!(buffer.inputs.len(), 2);
        assert_eq!(buffer.inputs[0].action, GameAction::Primary);
        assert_eq!(buffer.inputs[1].action, GameAction::Confirm);
    }

    #[test]
    #[expect(
        clippy::cast_lossless,
        reason = "loop counter fits in f64 for practical buffer testing"
    )]
    fn test_input_buffer_max_size() {
        let mut buffer = InputBuffer::new(Duration::from_secs(100));

        // Push more than MAX_BUFFER_SIZE
        for i in 0..40 {
            buffer.current_time = i as f64;
            buffer.push(GameAction::Primary, false);
        }

        assert!(buffer.inputs.len() <= MAX_BUFFER_SIZE);
    }

    #[test]
    fn test_input_buffer_clean_old_inputs() {
        let mut buffer = InputBuffer::new(Duration::from_millis(100));

        buffer.current_time = 0.0;
        buffer.push(GameAction::Primary, false);

        buffer.current_time = 0.05;
        buffer.push(GameAction::Confirm, false);

        buffer.current_time = 0.2;
        buffer.push(GameAction::Cancel, false);

        // Old inputs should be cleaned
        assert!(buffer.inputs.len() <= 2);
    }

    #[test]
    fn test_input_buffer_check_sequence_empty() {
        let buffer = InputBuffer::new(Duration::from_secs(1));
        assert!(!buffer.check_sequence(&[], Duration::from_secs(1)));
    }

    #[test]
    #[expect(clippy::indexing_slicing, reason = "test verifies known buffer state")]
    fn test_input_buffer_check_sequence_match() {
        let mut buffer = InputBuffer::new(Duration::from_secs(10));

        buffer.current_time = 0.0;
        buffer.push(GameAction::Primary, false);
        buffer.current_time = 0.1;
        buffer.push(GameAction::Confirm, false);
        buffer.current_time = 0.2;
        buffer.push(GameAction::Cancel, false);

        let window = Duration::from_secs(1);
        assert!(buffer.check_sequence(
            &[GameAction::Primary, GameAction::Confirm, GameAction::Cancel],
            window
        ));
        assert!(!buffer.check_sequence(
            &[GameAction::Cancel, GameAction::Confirm, GameAction::Primary],
            window
        ));
        assert_eq!(buffer.inputs.len(), 3);
        assert_eq!(buffer.inputs[0].action, GameAction::Primary);
        assert_eq!(buffer.inputs[2].action, GameAction::Cancel);
    }

    #[test]
    fn test_combo_registry_default() {
        let registry = ComboRegistry::default();
        assert_eq!(registry.combos.len(), 0);
    }

    #[test]
    fn test_combo_registry_register() {
        let mut registry = ComboRegistry::default();
        let sequence = vec![GameAction::Primary, GameAction::Confirm];
        let combo = Combo {
            enabled: true,
            name: "test_combo".to_string(),
            sequence,
            window: Duration::from_secs(1),
        };

        registry.register(combo);
        assert_eq!(registry.combos[0].name, "test_combo");
    }

    #[test]
    fn test_combo_detected_event() {
        let gamepad = Entity::from_bits(42);
        let event = ComboDetected {
            combo: "hadouken".to_string(),
            gamepad: Some(gamepad),
            player: None,
        };

        assert_eq!(event.combo, "hadouken");
        assert_eq!(event.gamepad, Some(gamepad));
    }

    // ========== Additional InputBuffer Tests ==========

    #[test]
    fn test_input_buffer_last_actions() {
        let mut buffer = InputBuffer::new(Duration::from_secs(10));
        buffer.push(GameAction::Primary, false);
        buffer.push(GameAction::Confirm, false);
        buffer.push(GameAction::Cancel, false);

        let last_two = buffer.last_actions(2);
        assert_eq!(last_two.len(), 2);
        assert_eq!(last_two[0], GameAction::Cancel); // Most recent first
        assert_eq!(last_two[1], GameAction::Confirm);
    }

    #[test]
    fn test_input_buffer_last_actions_more_than_available() {
        let mut buffer = InputBuffer::new(Duration::from_secs(10));
        buffer.push(GameAction::Primary, false);

        let last_ten = buffer.last_actions(10);
        assert_eq!(last_ten.len(), 1); // Only has one
    }

    #[test]
    fn test_input_buffer_has_action_within_window() {
        let mut buffer = InputBuffer::new(Duration::from_secs(10));
        buffer.current_time = 1.0;
        buffer.push(GameAction::Primary, false);
        buffer.current_time = 1.5;

        assert!(buffer.has_action(GameAction::Primary, Duration::from_secs(1)));
    }

    #[test]
    fn test_input_buffer_has_action_outside_window() {
        let mut buffer = InputBuffer::new(Duration::from_secs(10));
        buffer.current_time = 1.0;
        buffer.push(GameAction::Primary, false);
        buffer.current_time = 3.0;

        assert!(!buffer.has_action(GameAction::Primary, Duration::from_millis(500)));
    }

    #[test]
    fn test_input_buffer_clear() {
        let mut buffer = InputBuffer::new(Duration::from_secs(10));
        buffer.push(GameAction::Primary, false);
        buffer.push(GameAction::Confirm, false);

        buffer.clear();
        assert_eq!(buffer.inputs.len(), 0);
    }

    #[test]
    fn test_buffered_input_held_flag() {
        let input_held = BufferedInput {
            action: GameAction::Primary,
            timestamp: 0.5,
            held: true,
        };
        assert!(input_held.held);

        let input_released = BufferedInput {
            action: GameAction::Confirm,
            timestamp: 1.0,
            held: false,
        };
        assert!(!input_released.held);
    }

    // ========== Combo Tests ==========

    #[test]
    fn test_combo_new() {
        let sequence = vec![GameAction::Primary, GameAction::Confirm];
        let combo = Combo::new("test", sequence.clone());

        assert_eq!(combo.name, "test");
        assert_eq!(combo.sequence, sequence);
        assert_eq!(combo.window, Duration::from_millis(500));
        assert!(combo.enabled);
    }

    #[test]
    fn test_combo_with_window() {
        let combo =
            Combo::new("test", vec![GameAction::Primary]).with_window(Duration::from_secs(2));

        assert_eq!(combo.window, Duration::from_secs(2));
    }

    #[test]
    fn test_combo_check_disabled() {
        let mut combo = Combo::new("test", vec![GameAction::Primary]);
        combo.enabled = false;

        let mut buffer = InputBuffer::new(Duration::from_secs(1));
        buffer.push(GameAction::Primary, false);

        assert!(!combo.check(&buffer));
    }

    #[test]
    fn test_combo_check_enabled() {
        let mut combo = Combo::new("test", vec![GameAction::Primary]);
        combo.enabled = true;

        let mut buffer = InputBuffer::new(Duration::from_secs(1));
        buffer.current_time = 0.0;
        buffer.push(GameAction::Primary, false);

        // Sequence should be found
        let found = buffer.check_sequence(&combo.sequence, combo.window);
        assert!(found);
    }

    // ========== ComboRegistry Tests ==========

    #[test]
    fn test_combo_registry_check_combos_empty() {
        let registry = ComboRegistry::default();
        let buffer = InputBuffer::new(Duration::from_secs(1));

        let detected = registry.check_combos(&buffer);
        assert_eq!(detected.len(), 0);
    }

    #[test]
    fn test_combo_registry_check_combos_match() {
        let mut registry = ComboRegistry::default();
        let combo = Combo::new("test_combo", vec![GameAction::Primary]);
        registry.register(combo);

        let mut buffer = InputBuffer::new(Duration::from_secs(10));
        buffer.current_time = 0.0;
        buffer.push(GameAction::Primary, false);

        let detected = registry.check_combos(&buffer);
        assert_eq!(detected.len(), 1);
        assert_eq!(detected[0], "test_combo");
    }

    #[test]
    fn test_combo_registry_multiple_combos() {
        let mut registry = ComboRegistry::default();
        registry.register(Combo::new("combo1", vec![GameAction::Primary]));
        registry.register(Combo::new("combo2", vec![GameAction::Confirm]));

        assert_eq!(registry.combos.len(), 2);
    }

    #[test]
    fn test_combo_detected_event_no_gamepad() {
        let event = ComboDetected {
            combo: "test".to_string(),
            gamepad: None,
            player: None,
        };
        assert!(event.gamepad.is_none());
        assert!(event.player.is_none());
    }

    #[test]
    fn test_player_input_buffers_track_players_separately() {
        let mut buffers = PlayerInputBuffers::new();

        buffers
            .entry(PlayerId::new(0))
            .push(GameAction::Primary, true);
        buffers
            .entry(PlayerId::new(1))
            .push(GameAction::Confirm, true);

        assert_eq!(buffers.players().count(), 2);
        assert_eq!(
            buffers.get(PlayerId::new(0)).map(|b| b.inputs.len()),
            Some(1)
        );

        // Player 0's buffer must not contain player 1's input.
        let p0 = buffers.get(PlayerId::new(0)).unwrap_or(&EMPTY);
        assert!(p0.inputs.iter().all(|i| i.action != GameAction::Confirm));

        buffers.remove(PlayerId::new(0));
        assert_eq!(buffers.players().count(), 1);
    }

    #[test]
    fn test_player_combo_only_matches_owning_player() {
        let mut registry = ComboRegistry::default();
        registry.register(Combo::new(
            "special",
            vec![GameAction::Primary, GameAction::Secondary],
        ));

        let mut buffers = PlayerInputBuffers::new();

        let p0 = buffers.entry(PlayerId::new(0));
        p0.current_time = 0.0;
        p0.push(GameAction::Primary, true);
        p0.current_time = 0.1;
        p0.push(GameAction::Secondary, true);

        let p1 = buffers.entry(PlayerId::new(1));
        p1.current_time = 0.0;
        p1.push(GameAction::Primary, true);

        let p0 = buffers.get(PlayerId::new(0)).unwrap_or(&EMPTY);
        let p1 = buffers.get(PlayerId::new(1)).unwrap_or(&EMPTY);

        assert_eq!(registry.check_combos(p0), vec!["special".to_string()]);
        assert!(
            registry.check_combos(p1).is_empty(),
            "player 1 only entered half the sequence"
        );
    }
}
