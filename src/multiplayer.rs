//! Multiplayer input management.
//!
//! This module provides per-player input isolation, controller ownership,
//! and player assignment for local multiplayer games.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::actions::{ActionMap, ActionState, Actionlike, GameAction};

/// Player identifier (0-indexed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Reflect)]
pub struct PlayerId(pub u8);

impl PlayerId {
    /// Create a new player ID.
    #[must_use]
    pub const fn new(id: u8) -> Self {
        Self(id)
    }

    /// Get the ID value.
    #[must_use]
    pub const fn id(self) -> u8 {
        self.0
    }
}

/// Component marking an entity as belonging to a specific player.
#[derive(Debug, Clone, Copy, Component, Reflect)]
pub struct Player {
    /// Player identifier.
    pub id: PlayerId,
    /// Whether this player is active.
    pub active: bool,
}

impl Player {
    /// Create a new player.
    #[must_use]
    pub const fn new(id: u8) -> Self {
        Self {
            id: PlayerId(id),
            active: true,
        }
    }

    /// Create player 1.
    #[must_use]
    pub fn one() -> Self {
        Self::new(0)
    }

    /// Create player 2.
    #[must_use]
    pub fn two() -> Self {
        Self::new(1)
    }
}

/// Controller ownership - which player owns which gamepad.
#[derive(Debug, Clone, Resource)]
pub struct ControllerOwnership {
    /// Map of gamepad entities to player IDs.
    pub owners: HashMap<Entity, PlayerId>,
    /// Map of player IDs to gamepad entities.
    pub assignments: HashMap<PlayerId, Entity>,
    /// Whether to auto-assign new controllers.
    pub auto_assign: bool,
}

impl Default for ControllerOwnership {
    fn default() -> Self {
        Self {
            owners: HashMap::new(),
            assignments: HashMap::new(),
            auto_assign: true,
        }
    }
}

impl ControllerOwnership {
    /// Assign a gamepad to a player.
    pub fn assign(&mut self, gamepad: Entity, player: PlayerId) {
        // Remove previous assignment if exists
        if let Some(old_gamepad) = self.assignments.insert(player, gamepad) {
            self.owners.remove(&old_gamepad);
        }
        self.owners.insert(gamepad, player);
    }

    /// Unassign a gamepad.
    pub fn unassign_gamepad(&mut self, gamepad: Entity) {
        if let Some(player) = self.owners.remove(&gamepad) {
            self.assignments.remove(&player);
        }
    }

    /// Unassign a player.
    pub fn unassign_player(&mut self, player: PlayerId) {
        if let Some(gamepad) = self.assignments.remove(&player) {
            self.owners.remove(&gamepad);
        }
    }

    /// Get the player owning a gamepad.
    #[must_use]
    pub fn get_owner(&self, gamepad: Entity) -> Option<PlayerId> {
        self.owners.get(&gamepad).copied()
    }

    /// Get the gamepad assigned to a player.
    #[must_use]
    pub fn get_gamepad(&self, player: PlayerId) -> Option<Entity> {
        self.assignments.get(&player).copied()
    }

    /// Check if a gamepad is assigned.
    #[must_use]
    pub fn is_assigned(&self, gamepad: Entity) -> bool {
        self.owners.contains_key(&gamepad)
    }

    /// Get all unassigned gamepads.
    #[must_use]
    pub fn get_unassigned(&self, all_gamepads: &[Entity]) -> Vec<Entity> {
        all_gamepads
            .iter()
            .filter(|g| !self.is_assigned(**g))
            .copied()
            .collect()
    }
}

/// Remembers who held each disconnected gamepad, so it can go back to them.
///
/// Bevy keeps a gamepad's entity alive while it is disconnected, so the entity
/// identifies the pad when it returns.
#[derive(Debug, Clone, Default, Resource)]
pub struct DisconnectedControllers {
    /// Gamepad entity -> the player who held it when it disconnected.
    last_owners: HashMap<Entity, PlayerId>,
}

impl DisconnectedControllers {
    /// The player who held this gamepad when it disconnected.
    #[must_use]
    pub fn last_owner(&self, gamepad: Entity) -> Option<PlayerId> {
        self.last_owners.get(&gamepad).copied()
    }

    /// Whether this player had a gamepad that disconnected and has not returned.
    #[must_use]
    pub fn lost_gamepad(&self, player: PlayerId) -> bool {
        self.last_owners.values().any(|owner| *owner == player)
    }
}

/// Which devices a player is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Reflect)]
pub enum PlayerDevices {
    /// The player's gamepad if they have one. Otherwise keyboard and mouse, if they
    /// have a [`PlayerActionMap`] override.
    #[default]
    Auto,
    /// Only the player's gamepad.
    Gamepad,
    /// Only keyboard and mouse, even if the player has a gamepad.
    Keyboard,
    /// The player's gamepad together with keyboard and mouse.
    Both,
}

/// Per-player [`PlayerDevices`], keyed by [`PlayerId`].
///
/// Players without an entry use [`PlayerDevices::Auto`]. A player set to read the
/// keyboard uses their [`PlayerActionMap`] override, or the global [`ActionMap`] if
/// they have none.
///
/// ```rust,no_run
/// # use bevy::prelude::*;
/// # use bevy_archie::prelude::*;
/// fn setup(mut devices: ResMut<PlayerDeviceSettings>) {
///     // Player 1 can use the keyboard while their gamepad is plugged in.
///     devices.set(PlayerId::new(0), PlayerDevices::Both);
/// }
/// ```
#[derive(Debug, Clone, Default, Resource)]
pub struct PlayerDeviceSettings {
    /// Player -> devices, for players that differ from the default.
    devices: HashMap<PlayerId, PlayerDevices>,
}

impl PlayerDeviceSettings {
    /// The devices a player is read from.
    #[must_use]
    pub fn get(&self, player: PlayerId) -> PlayerDevices {
        self.devices.get(&player).copied().unwrap_or_default()
    }

    /// Set the devices a player is read from.
    pub fn set(&mut self, player: PlayerId, devices: PlayerDevices) -> &mut Self {
        self.devices.insert(player, devices);
        self
    }
}

/// Event fired when a controller is assigned to a player.
#[derive(Debug, Clone, Message)]
pub struct ControllerAssigned {
    /// The gamepad entity.
    pub gamepad: Entity,
    /// The player it was assigned to.
    pub player: PlayerId,
}

/// Event fired when a controller is unassigned.
#[derive(Debug, Clone, Message)]
pub struct ControllerUnassigned {
    /// The gamepad entity.
    pub gamepad: Entity,
    /// The player it was assigned to.
    pub player: PlayerId,
}

/// Request to assign a controller to a player.
#[derive(Debug, Clone, Message)]
pub struct AssignControllerRequest {
    /// The gamepad to assign.
    pub gamepad: Entity,
    /// The player to assign to.
    pub player: PlayerId,
}

/// System to handle controller assignment requests.
pub fn handle_assignment_requests(
    mut requests: MessageReader<AssignControllerRequest>,
    mut ownership: ResMut<ControllerOwnership>,
    mut assigned_events: MessageWriter<ControllerAssigned>,
) {
    for request in requests.read() {
        ownership.assign(request.gamepad, request.player);
        assigned_events.write(ControllerAssigned {
            gamepad: request.gamepad,
            player: request.player,
        });
    }
}

/// System to auto-assign new gamepads to players.
///
/// A gamepad that reconnects goes back to the player who had it, if that slot is
/// still free. Any other gamepad goes to a player whose own gamepad disconnected, then
/// to the lowest slot that never had one.
pub fn auto_assign_controllers(
    mut ownership: ResMut<ControllerOwnership>,
    mut disconnected: ResMut<DisconnectedControllers>,
    gamepads: Query<Entity, Added<Gamepad>>,
    mut assigned_events: MessageWriter<ControllerAssigned>,
) {
    if !ownership.auto_assign {
        return;
    }

    let mut unplaced = Vec::new();

    // Returning gamepads first, so a new one cannot take a slot from them.
    for gamepad in &gamepads {
        if ownership.is_assigned(gamepad) {
            disconnected.last_owners.remove(&gamepad);
            continue;
        }

        match disconnected.last_owners.remove(&gamepad) {
            Some(player) if ownership.get_gamepad(player).is_none() => {
                ownership.assign(gamepad, player);
                assigned_events.write(ControllerAssigned { gamepad, player });
            }
            _ => unplaced.push(gamepad),
        }
    }

    for gamepad in unplaced {
        // Player slots 0-3 for 4 players. `min_by_key` keeps the lowest on a tie.
        let slot = (0..4)
            .map(PlayerId)
            .filter(|player| ownership.get_gamepad(*player).is_none())
            .min_by_key(|player| !disconnected.lost_gamepad(*player));

        if let Some(player) = slot {
            ownership.assign(gamepad, player);
            assigned_events.write(ControllerAssigned { gamepad, player });
        }
    }
}

/// System to handle gamepad disconnections.
pub fn handle_controller_disconnections(
    mut ownership: ResMut<ControllerOwnership>,
    mut disconnected: ResMut<DisconnectedControllers>,
    mut removed_gamepads: RemovedComponents<Gamepad>,
    mut unassigned_events: MessageWriter<ControllerUnassigned>,
) {
    for gamepad in removed_gamepads.read() {
        if let Some(player) = ownership.get_owner(gamepad) {
            ownership.unassign_gamepad(gamepad);
            disconnected.last_owners.insert(gamepad, player);
            unassigned_events.write(ControllerUnassigned { gamepad, player });
        }
    }
}

/// Per-player action state, keyed by [`PlayerId`].
///
/// A player with an assigned gamepad gets an [`ActionState`] built only from
/// that gamepad, so two players pressing the same button no longer bleed into
/// one another. A player without a gamepad falls back to keyboard and mouse if they
/// have a [`PlayerActionMap`] override. [`PlayerDeviceSettings`] can change either.
///
/// The global [`ActionState`] resource remains the
/// union of every player's state, so single-player code keeps working.
///
/// ```rust,no_run
/// # use bevy::prelude::*;
/// # use bevy_archie::prelude::*;
/// fn jump(p1: Res<PlayerActionState>) {
///     if p1.pressed(PlayerId::new(0), GameAction::Confirm) {
///         // only player 1 jumped
///     }
/// }
/// ```
#[derive(Resource, Debug, Clone)]
pub struct PlayerActionState<A: Actionlike = GameAction> {
    /// Per-player action state.
    states: HashMap<PlayerId, ActionState<A>>,
}

impl<A: Actionlike> Default for PlayerActionState<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Actionlike> PlayerActionState<A> {
    /// Create an empty per-player map.
    #[must_use]
    pub fn new() -> Self {
        Self {
            states: HashMap::new(),
        }
    }

    /// Get a player's action state, if that player has one.
    #[must_use]
    pub fn get(&self, player: PlayerId) -> Option<&ActionState<A>> {
        self.states.get(&player)
    }

    /// Get a player's action state mutably, if that player has one.
    pub fn get_mut(&mut self, player: PlayerId) -> Option<&mut ActionState<A>> {
        self.states.get_mut(&player)
    }

    /// Get a player's action state, inserting an empty one if absent.
    pub fn entry(&mut self, player: PlayerId) -> &mut ActionState<A> {
        self.states.entry(player).or_default()
    }

    /// Every player that currently has action state.
    pub fn players(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.states.keys().copied()
    }

    /// Every player's action state.
    pub(crate) fn states_mut(&mut self) -> impl Iterator<Item = &mut ActionState<A>> {
        self.states.values_mut()
    }

    /// Remove a player's action state.
    pub fn remove(&mut self, player: PlayerId) -> Option<ActionState<A>> {
        self.states.remove(&player)
    }

    /// Remove every player's action state.
    pub fn clear(&mut self) -> &mut Self {
        self.states.clear();
        self
    }

    /// Keep only the players for which `keep` returns true.
    pub(crate) fn retain(&mut self, keep: impl Fn(PlayerId) -> bool) {
        self.states.retain(|player, _| keep(*player));
    }

    /// Whether a player has action state.
    #[must_use]
    pub fn contains(&self, player: PlayerId) -> bool {
        self.states.contains_key(&player)
    }

    /// Check if an action is pressed for a player.
    #[must_use]
    pub fn pressed(&self, player: PlayerId, action: A) -> bool {
        self.get(player).is_some_and(|state| state.pressed(action))
    }

    /// Check if a player has held an action for at least
    /// [`ControllerConfig::hold_threshold`](crate::config::ControllerConfig::hold_threshold).
    #[must_use]
    pub fn held(&self, player: PlayerId, action: A) -> bool {
        self.get(player).is_some_and(|state| state.held(action))
    }

    /// Check if an action was just pressed, or repeats because a player is holding it. See
    /// [`ActionState::just_pressed_or_repeated`].
    #[must_use]
    pub fn just_pressed_or_repeated(&self, player: PlayerId, action: A) -> bool {
        self.get(player)
            .is_some_and(|state| state.just_pressed_or_repeated(action))
    }

    /// Check if an action was just pressed this frame for a player.
    #[must_use]
    pub fn just_pressed(&self, player: PlayerId, action: A) -> bool {
        self.get(player)
            .is_some_and(|state| state.just_pressed(action))
    }

    /// Check if an action was just released this frame for a player.
    #[must_use]
    pub fn just_released(&self, player: PlayerId, action: A) -> bool {
        self.get(player)
            .is_some_and(|state| state.just_released(action))
    }

    /// Get the analog value (0.0 - 1.0) of an action for a player.
    #[must_use]
    pub fn value(&self, player: PlayerId, action: A) -> f32 {
        self.get(player).map_or(0.0, |state| state.value(action))
    }

    /// Get the signed value (-1.0 - 1.0) of an action for a player.
    #[must_use]
    pub fn signed_value(&self, player: PlayerId, action: A) -> f32 {
        self.get(player)
            .map_or(0.0, |state| state.signed_value(action))
    }

    /// Get the 2D composite value of an action for a player.
    #[must_use]
    pub fn dual_axis(&self, player: PlayerId, action: A) -> Vec2 {
        self.get(player)
            .map_or(Vec2::ZERO, |state| state.dual_axis(action))
    }
}

/// Per-player action bindings, keyed by [`PlayerId`].
///
/// Falls back to the global [`ActionMap`] for any
/// player without an override, so only the bindings a player actually rebinds
/// need an entry here.
///
/// It can be saved with serde under the same conditions as [`ActionMap`].
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "A: Serialize", deserialize = "A: Deserialize<'de>"))]
pub struct PlayerActionMap<A: Actionlike = GameAction> {
    /// Per-player binding overrides.
    #[serde(with = "saved_players")]
    maps: HashMap<PlayerId, ActionMap<A>>,
}

/// Saves players as a list of entries, because formats such as JSON only allow strings as
/// map keys.
mod saved_players {
    use super::{ActionMap, Actionlike, HashMap, PlayerId};
    use serde::de::{Deserialize, Deserializer, Error};
    use serde::ser::{Serialize, Serializer};

    pub(super) fn serialize<A, S>(
        maps: &HashMap<PlayerId, ActionMap<A>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        A: Actionlike + Serialize,
        S: Serializer,
    {
        let mut entries: Vec<_> = maps
            .iter()
            .map(|(player, map)| (player.id(), map))
            .collect();
        entries.sort_by_key(|(player, _)| *player);
        entries.serialize(serializer)
    }

    pub(super) fn deserialize<'de, A, D>(
        deserializer: D,
    ) -> Result<HashMap<PlayerId, ActionMap<A>>, D::Error>
    where
        A: Actionlike + Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let mut maps = HashMap::new();
        for (player, map) in Vec::<(u8, ActionMap<A>)>::deserialize(deserializer)? {
            if maps.insert(PlayerId::new(player), map).is_some() {
                return Err(D::Error::custom(format!("player {player} is listed twice")));
            }
        }
        Ok(maps)
    }
}

// `Default` and `new` exist for `GameAction` only, so that code which does not name
// the action type still infers it. Other action types use `empty`.
impl Default for PlayerActionMap {
    fn default() -> Self {
        Self::empty()
    }
}

impl PlayerActionMap {
    /// Create an empty override set.
    #[must_use]
    pub fn new() -> Self {
        Self::empty()
    }
}

impl<A: Actionlike> PlayerActionMap<A> {
    /// Create an empty override set for any action type.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            maps: HashMap::new(),
        }
    }

    /// Get a player's binding overrides, if any.
    #[must_use]
    pub fn get(&self, player: PlayerId) -> Option<&ActionMap<A>> {
        self.maps.get(&player)
    }

    /// Get a player's binding overrides, inserting [`Actionlike::default_bindings`] if
    /// absent.
    pub fn entry(&mut self, player: PlayerId) -> &mut ActionMap<A> {
        self.maps.entry(player).or_insert_with(A::default_bindings)
    }

    /// Whether a player has binding overrides.
    #[must_use]
    pub fn contains(&self, player: PlayerId) -> bool {
        self.maps.contains_key(&player)
    }

    /// Remove a player's binding overrides.
    pub fn remove(&mut self, player: PlayerId) -> Option<ActionMap<A>> {
        self.maps.remove(&player)
    }

    /// Remove all overrides.
    pub fn clear(&mut self) -> &mut Self {
        self.maps.clear();
        self
    }
}

/// Plugin for registering multiplayer types.
pub(crate) fn register_multiplayer_types(app: &mut App) {
    app.register_type::<PlayerId>()
        .register_type::<Player>()
        .register_type::<PlayerDevices>()
        .init_resource::<DisconnectedControllers>()
        .init_resource::<PlayerDeviceSettings>()
        .init_resource::<ControllerOwnership>()
        .init_resource::<PlayerActionState>()
        .init_resource::<PlayerActionMap>()
        .add_message::<ControllerAssigned>()
        .add_message::<ControllerUnassigned>()
        .add_message::<AssignControllerRequest>();
}

/// Add multiplayer systems to the app.
pub(crate) fn add_multiplayer_systems(app: &mut App) {
    app.add_systems(
        Update,
        // Disconnections first: a pad that dropped and returned since the last frame
        // is both removed and added, and must end up assigned.
        (
            handle_controller_disconnections,
            handle_assignment_requests,
            auto_assign_controllers,
        )
            .chain(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_id_new() {
        let id = PlayerId::new(3);
        assert_eq!(id.id(), 3);
    }

    #[test]
    fn test_player_new() {
        let player = Player::new(2);
        assert_eq!(player.id.id(), 2);
        assert!(player.active);
    }

    #[test]
    fn test_player_one_two() {
        let p1 = Player::one();
        let p2 = Player::two();

        assert_eq!(p1.id.id(), 0);
        assert_eq!(p2.id.id(), 1);
        assert!(p1.active);
        assert!(p2.active);
    }

    #[test]
    fn test_controller_ownership_default() {
        let ownership = ControllerOwnership::default();
        assert_eq!(ownership.owners.len(), 0);
        assert_eq!(ownership.assignments.len(), 0);
        assert!(ownership.auto_assign);
    }

    #[test]
    fn test_controller_ownership_assign() {
        let mut ownership = ControllerOwnership::default();
        let gamepad = Entity::from_bits(100);
        let player = PlayerId::new(0);

        ownership.assign(gamepad, player);

        assert_eq!(ownership.get_owner(gamepad), Some(player));
        assert_eq!(ownership.get_gamepad(player), Some(gamepad));
    }

    #[test]
    fn test_controller_ownership_reassign() {
        let mut ownership = ControllerOwnership::default();
        let gamepad1 = Entity::from_bits(100);
        let gamepad2 = Entity::from_bits(200);
        let player = PlayerId::new(0);

        ownership.assign(gamepad1, player);
        ownership.assign(gamepad2, player);

        // Player should now have gamepad2
        assert_eq!(ownership.get_gamepad(player), Some(gamepad2));
        // gamepad1 should no longer be assigned
        assert_eq!(ownership.get_owner(gamepad1), None);
    }

    #[test]
    fn test_controller_ownership_unassign_gamepad() {
        let mut ownership = ControllerOwnership::default();
        let gamepad = Entity::from_bits(100);
        let player = PlayerId::new(0);

        ownership.assign(gamepad, player);
        ownership.unassign_gamepad(gamepad);

        assert_eq!(ownership.get_owner(gamepad), None);
        assert_eq!(ownership.get_gamepad(player), None);
    }

    #[test]
    fn test_controller_ownership_unassign_player() {
        let mut ownership = ControllerOwnership::default();
        let gamepad = Entity::from_bits(100);
        let player = PlayerId::new(0);

        ownership.assign(gamepad, player);
        ownership.unassign_player(player);

        assert_eq!(ownership.get_owner(gamepad), None);
        assert_eq!(ownership.get_gamepad(player), None);
    }

    #[test]
    fn test_controller_ownership_get_methods() {
        let mut ownership = ControllerOwnership::default();
        let gamepad = Entity::from_bits(123);
        let player = PlayerId::new(1);

        ownership.assign(gamepad, player);

        assert_eq!(ownership.get_owner(gamepad), Some(player));
        assert_eq!(ownership.get_gamepad(player), Some(gamepad));

        // Test non-existent queries
        let other_gamepad = Entity::from_bits(999);
        let other_player = PlayerId::new(99);
        assert_eq!(ownership.get_owner(other_gamepad), None);
        assert_eq!(ownership.get_gamepad(other_player), None);
    }

    #[test]
    fn test_controller_assigned_event() {
        let gamepad = Entity::from_bits(50);
        let player = PlayerId::new(2);
        let event = ControllerAssigned { gamepad, player };

        assert_eq!(event.gamepad, gamepad);
        assert_eq!(event.player, player);
    }

    #[test]
    fn test_controller_unassigned_event() {
        let gamepad = Entity::from_bits(50);
        let player = PlayerId::new(2);
        let event = ControllerUnassigned { gamepad, player };

        assert_eq!(event.gamepad, gamepad);
        assert_eq!(event.player, player);
    }

    #[test]
    fn test_assign_controller_request() {
        let gamepad = Entity::from_bits(75);
        let player = PlayerId::new(3);
        let request = AssignControllerRequest { gamepad, player };

        assert_eq!(request.gamepad, gamepad);
        assert_eq!(request.player, player);
    }
}
