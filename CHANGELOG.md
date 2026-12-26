# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.0] - 2026-12-26

Adds an SDL3 backend for motion and touchpad data, and finishes features that were only partly built.
**This release has breaking changes**, listed under Changed and Removed.

### Added

- `sdl3` and `sdl3-static` features with `Sdl3MotionPlugin`, which reads gyroscope, accelerometer and
  touchpad data from real controllers (#78)
- `ActionState::held`, `pressed_duration` and `just_pressed_or_repeated`, and `ControllerConfig::stick_axis` (#82)
- `MotionConfig::turning` (#82)
- `RemappingSettings` to swap buttons on a conflict and to change the cancel button (#84)

### Fixed

- `swap_sticks`, `hold_threshold`, `repeat_delay`, `repeat_rate`, `gyro_sensitivity`, `gyro_deadzone`
  and `accel_sensitivity` now do something (#82)
- `ActionMap` saves and loads its bindings instead of writing nothing (#83)
- Input recording and playback are connected to `ActionState` (#85)

### Changed

- **Breaking:** `ActionMap<A>` is only serializable when `A` is, and its saved form changed. Loading
  requires all four kinds of binding (#83)
- **Breaking:** `RemapEvent` has a new `Swapped` variant (#84)
- **Breaking:** `RecordedInput`, `InputRecorder`, `InputPlayback` and `PlaybackCommand` take the action
  type, and `RecordedInput` has a new `dual_axis` field (#85)
- **Breaking:** `handle_debug_commands` only toggles the debugger. `handle_recording_commands` handles
  recording and playback (#85)
- **Breaking:** `handle_remap_input` takes `RemappingSettings`
- `dualsense` is now another name for `sdl3`, so it needs SDL3

### Removed

- **Breaking:** `NetworkInputConfig` and `NetworkInputPlugin`, which did nothing (#82)
- **Breaking:** the `DualSenseBackend` placeholder and the `dualsense-rs` dependency (#78)

## [0.7.2] - 2026-12-26

Fixes motion gestures being reported many times over. It only affects apps that supply gyroscope and
accelerometer data.

### Added

- `hardware_test` example: a guided test of a real controller that prints a report

### Fixed

- **Motion gestures**: a shake or flick is reported once instead of on every frame, a flick no longer
  counts as a shake, and turning the gamepad normally is no longer a shake (#86)

### Changed

- A flick is reported when the movement ends, about 0.15 seconds later than before, because until then
  it could still become a shake
- A shake needs about half a second of back-and-forth movement, and very soft shakes no longer count

## [0.7.1] - 2026-12-25

Fixes from an audit of 0.7.0, and corrects README claims that did not match the code. **If you use
combos, read the first item below before upgrading.**

### Changed

- **Combos are now entered in the order they are written.** They only matched in reverse before. If
  you reversed your sequences to make them work, turn them back around
- Touchpad swipes are reported once per touch, long presses once per press, and combos once per
  completed sequence
- `ControllerConfig::current_layout` now follows the gamepad in use. Set `forced_layout` to keep one
  layout, or `auto_detect_layout = false` to manage it yourself
- `TouchJoystick::angle` and its directions now treat dragging up as up, as documented. `axis` still
  uses screen coordinates, where positive Y is down
- Constant rumbles are sent to Bevy once instead of every frame. Starting or changing one also stops
  rumbles the app sent to that gamepad directly

### Fixed

- **Rumble**: strength no longer adds up across frames (#77), `vibration_enabled` and
  `vibration_intensity` are respected, and `Explosion` fades over its full duration
- **Combos**: the time window is enforced
- **Virtual keyboard**: one press types one character, and focus stays on the available keys
- **Remapping**: changing a button keeps the action's stick bindings
- **`SavedBindings`** now saves gamepad buttons; it always serialized to nothing
- **Layout detection**: the layout is detected, profile layouts are applied, and auto-updating icons
  change with it
- **Device detection**: pushing a stick switches to the gamepad, and mouse movement below
  `mouse_movement_threshold` is ignored
- **Virtual cursor**: an idle second gamepad no longer freezes it, and a click within one frame
  counts
- **Action modifiers**: release events report how long the action was held
- **Touchpad**: touching down is not a swipe, swipes at normal speed are detected, and `Tap` and
  `TwoFingerTap` are reported
- **Virtual axes and D-pads** respond to mouse buttons
- `apply_deadzone_2d` returns zero, not NaN, for a centred stick with no deadzone
- `StateMachinePlugin` sends one event per frame, for the transition that takes effect

### Documentation

- The README no longer describes features that are not implemented: reading motion and touchpad
  hardware, DualSense HID support, connected input recording and playback, and rollback
- The controller support table is corrected for the M30, SN30 Pro, Stadia, and HORI pads, and notes
  that rumble does not work on macOS or the web

### Dependencies

- Bevy's `serialize` feature is now enabled, so `SavedBindings` can save gamepad buttons

## [0.7.0] - 2026-12-24

Fixes input timing, shared keyboards, and gamepad reconnection, and lets custom action types have
their own bindings. See the
[0.6 → 0.7 migration guide](docs/dev/0.6_TO_0.7_MIGRATION.md).

### Breaking Changes

- **`ControllerLayout` has two new variants**, `Arcade` and `Genesis`, so exhaustive matches need
  new arms. `ControllerModel::default_layout` returns `Arcade` for the HORI Fighting Commander
  (was `PlayStation`) and `Genesis` for the 8BitDo M30 (was `Nintendo`), and
  `ControllerLayout::from_name` recognises both (#66)
- **`ControllerConfig` has a new public field**, `axis_release_margin`, so struct literals need it
  or `..Default::default()`. Files saved without it still load (#74)
- **Some public systems need more resources** when registered without `ControllerPlugin`:
  `ControllerConfig`, `PlayerDeviceSettings`, and `DisconnectedControllers`. The migration guide
  lists them

### Added

- **`ActionMap<A>` and `PlayerActionMap<A>` are generic over the action type**, defaulting to
  `GameAction`. The 0.6.0 notes claimed this for `ActionMap`, but only `ActionState` was generic.
  Add `ActionlikePlugin::<A>` to have a custom `Actionlike` type read from its bindings into
  `ActionState<A>` and `PlayerActionState<A>`. `Actionlike::default_bindings` supplies the
  starting bindings, and `ActionMap::empty` creates a map with none (#65)
- **`PlayerDeviceSettings`** chooses the devices each player is read from: `Auto` (the default,
  same as before), `Gamepad`, `Keyboard`, or `Both`. Use `Both` to let a player with a gamepad
  also use their keyboard bindings (#72)
- **`ControllerConfig::axis_release_margin`**, default 0.15. An axis binding now releases that far
  below the threshold that pressed it, so a stick resting near the threshold presses once
  instead of repeatedly. Set it to 0.0 for the old behaviour (#74)
- **`ControllerLayout::Arcade` and `ControllerLayout::Genesis`** for pads without a face button
  diamond (#66)

### Changed

- Players with a `PlayerActionMap` override are read from the keyboard even when no gamepad is
  assigned, so two players can share one keyboard. The global `ActionState` then combines the
  players' input with the global bindings (#71)

### Fixed

- **Input is seen in the frame it arrives.** The `Detection` and `Actions` system sets now run
  after Bevy's `InputSystems`; before, actions were one frame late (#69)
- **Presses shorter than a frame are no longer lost.** Such a tap sets both `just_pressed` and
  `just_released`, with `pressed` false, as Bevy's `ButtonInput` does (#70)
- **A reconnected gamepad goes back to the player who had it** if their slot is free. Other
  gamepads go to a player who lost one before a slot that never had one. A gamepad that drops
  and returns within one frame no longer ends up unassigned (#73)
- **Controller models are detected from USB vendor and product IDs**, with the name as a
  fallback. `DetectedController` now carries the real IDs (#64)
- Several systems writing one action in the same frame no longer produce false edges. A held
  chord reported `just_pressed` every frame, as did a key bound globally while a gamepad was
  assigned
- An idle virtual axis or D-pad no longer releases an action that a raw binding is holding
- A player whose gamepad is unplugged while others are connected no longer keeps their last
  pressed actions

### Security

- **`serde_json` 1.0.157 or later is now required**, which fixes RUSTSEC-2026-0649,
  RUSTSEC-2026-0650, and RUSTSEC-2026-0659. The `networking` module uses it to parse JSON from
  other players
- Updated `github/codeql-action` to 4.39.7, which fixes a token exposure in this repository's CI
  (GHSA-r4rr-x8p7-qv2x). The published crate was not affected (#68)

## [0.6.0] - 2026-12-09

### Added

- **Eight previously-orphaned modules are now compiled and exported.** `virtual_input`,
  `testing`, `conditions`, `chords`, `state_machine`, `networking`, `touch_joystick`, and
  `build_helpers` existed on disk but had no `pub mod` declaration in `src/lib.rs`, so they were
  never compiled, could not be imported, and had no Cargo feature. They are now declared modules
  with prelude re-exports, and `ControllerPlugin` registers their types and systems
- **`ActionState<A>` and `ActionMap<A>` are generic over the action type**, defaulting to
  `GameAction`, so every existing call site compiles unchanged. Custom action types implementing
  `Actionlike` can now drive their own `ActionState` instead of being locked to `GameAction`
- **`ActionState` gains signed and dual-axis value channels.** `signed_value` and `dual_axis`
  are new accessors backed by `set_signed_value` / `set_dual_axis`. `value` keeps its existing
  0.0–1.0 clamp, so negative composites are no longer unrepresentable
- **`VirtualAxisBindings` and `VirtualDPadBindings` resources.** Bind a `VirtualAxis` or
  `VirtualDPad` to a `GameAction` and `update_action_state` layers the composite on top of the
  raw bindings, writing `signed_value` / `dual_axis` respectively
- **`ChordBindings` and `ChordStrategy` resources**, plus the `update_chord_actions` system.
  Register `ChordBinding`s, and the system resolves clashes with the configured `ClashStrategy`
  and applies the winners to `ActionState`
- **`StateMachinePlugin<S, A>` now actually drives transitions.** The previous
  `StateMachinePlugin` registered no systems. `process_state_machine::<S, A>` evaluates
  `InputStateMachine` against `ActionState<A>` each frame, writes `NextState<S>`, and emits
  `StateTransitionEvent<S>`. It runs in `PreUpdate` so transitions apply in the same frame
- **`MockInput` now forwards gamepad state.** `sync_mock_input_to_bevy` previously dropped
  gamepad buttons and axes entirely. It now spawns a `Gamepad` component, mirrors buttons and all
  `GamepadAxis` values into it, and forwards mouse motion/scroll into `AccumulatedMouseMotion` /
  `AccumulatedMouseScroll`. The system runs `.after(InputSystems)` so Bevy's per-frame input
  rebuild does not wipe mocked presses
- **`impl Actionlike for GameAction`**, delegating to the existing inherent methods so
  `display_name()` / `is_remappable()` / `is_required()` call sites are unchanged
- **Per-player input state for couch co-op.** `PlayerActionState<A>` and `PlayerActionMap`
  (keyed by `PlayerId`, held in `src/multiplayer.rs`) scope action state and bindings to a
  single player. `update_player_action_state` reads each player from their
  `ControllerOwnership`-assigned gamepad only, so one player pressing Confirm no longer fires it
  for everyone. The global `ActionState` is rebuilt as the union of every player's state, so
  existing single-player `Res<ActionState>` code keeps working
- **`PlayerInputBuffers`**, plus `update_player_input_buffers` and `detect_player_combos`.
  Each player's combo sequence is buffered separately and `ComboDetected` gained a
  `player: Option<PlayerId>` field identifying who performed it
- **`PlayerChordBindings`.** Per-player chord bindings that fall back to the global
  `ChordBindings` for players without overrides. `ButtonChord::is_pressed_on` evaluates a chord
  against one specific gamepad, and `update_player_chord_actions` scopes evaluation to each
  player's own pad — a chord cannot be completed by another player's controller
- **`PlayerVirtualAxisBindings` and `PlayerVirtualDPadBindings`.** Per-player virtual composites
  that fall back to the global bindings, applied in `update_player_action_state`

### Fixed

- **`StateCondition` now evaluates instead of always returning `true`.** `InputCondition::in_state`
  and `not_in_state` stored an always-true closure and discarded the expected state. They now
  read `State<S>` from the world and compare against the expected value, returning `false` when
  the state resource is absent
- **`ResourceCondition::check` no longer panics** on an unregistered resource type. It previously
  called `get_resource_id(...).unwrap()`
- **`StateTransitionEvent<S>` derives `Message` rather than `Event`**, matching Bevy 0.20's
  Events → Messages rename, and is registered with `App::add_message`
- **`InputBuffer::default()` no longer produces a buffer that can never match a combo.**
  `InputBuffer` derived `Default`, which set `window` to `Duration::ZERO`; every `push` then
  ran `clean_old_inputs` with a zero-width cutoff and immediately dropped anything not pushed in
  the same instant, so any multi-frame combo silently failed to match. `InputBuffer` now has a
  manual `Default` using a 500 ms window, matching `Combo`'s default
- **`update_action_state` no longer ORs every connected gamepad into one global state.** With
  four controllers attached, any player's press satisfied every player's action query. Assigned
  pads now route through `PlayerActionState`; the global resource is the union of those states
- **`bsn!` example scenes**: Use the `~` template form for `LetterSpacing` in the examples and
  integration tests. `bsn!` expands a bare constructor to
  `<T as FromTemplate>::Template::Variant(..)`, and for a type that relies on the blanket
  `FromTemplate` impl rust-analyzer cannot resolve that projection and reports a spurious
  `E0107` ("this enum takes 0 generic arguments but 1 generic argument was supplied"). The `~`
  prefix selects the `Template` codegen path instead. `cargo` is unaffected either way — the
  bare form compiles and produces the same component — so this only clears the editor
  diagnostic

### Security

- **`networking` is now compiled and exported, which changes the crate's trust surface.**
  `deserialize_diffs` accepts arbitrary bytes and returns `ActionDiff`s with no authentication,
  authorization, or size limit. `NetworkedInput::receive_diffs` accepts an unbounded iterator.
  Treat both as untrusted input and gate them behind an authenticated transport — see the
  updated [Security Considerations](SECURITY.md#input-validation)
- **`testing` (`MockInput`, `MockInputPlugin`) is now exported.** It injects synthetic input that
  bypasses hardware entirely; do not register `MockInputPlugin` in a shipping build
- **Per-player input does not authenticate player identity.** `PlayerActionState`,
  `PlayerInputBuffers`, and `PlayerChordBindings` resolve ownership from the local
  `ControllerOwnership` resource. In multiplayer, verify a client's claimed `PlayerId` matches
  the one you assigned before applying its input

## [0.5.0] - 2026-10-26

### Breaking Changes

- **`VirtualKeyboard::cursor` is now a grapheme-cluster index** instead of a byte offset into
  `VirtualKeyboard::buffer`. This fixes a panic on non-ASCII input, but code that reads or writes
  `cursor` directly must be updated — see the
  [migration recipe](docs/dev/0.4_TO_0.5_MIGRATION.md#virtual-keyboard-the-cursor-is-now-a-grapheme-index).
  Code that only uses `add_char`, `backspace`, `cursor_left`, `cursor_right`, and `clear` is
  unaffected
- **`VirtualKeyboard::max_length` is now counted in grapheme clusters** rather than bytes, to match
  `EditableText::max_characters`. A buffer of multi-byte characters can now reach the configured
  length sooner than it did before

### Added

- **`ControllerConfig` is now a Bevy `SettingsGroup`**: `ControllerConfig` derives
  `bevy::settings::SettingsGroup` and is registered with `ReflectSettingsGroup`, so it can be
  persisted to disk with Bevy's `SettingsPlugin` (TOML at `{preferences_dir}/{app_id}/settings.toml`,
  with atomic writes and a browser local-storage fallback). `ControllerPlugin::with_settings(app_id)`
  adds the `SettingsPlugin` for you, and `ControllerPlugin::with_settings_app_name(app_id)` sets the
  app id on an existing plugin value
- **`ControllerPlugin::settings_app_name`**: new public field on the plugin, `Option<String>`
- **`VirtualKeyboard::grapheme_count`**: new public method returning the length of the input buffer
  in grapheme clusters

### Changed

- **Controller config persistence**: the crate's hand-rolled JSON persistence is deprecated in favour
  of Bevy's `SettingsPlugin`. `ControllerConfig::load_or_default`, `load_from_file`, `save_default`,
  `save_to_file`, and `default_config_path` are now `#[deprecated]` and will be removed in 0.6.0 —
  see the
  [migration recipe](docs/dev/0.4_TO_0.5_MIGRATION.md#controller-config-persistence--bevy-settingsplugin).
  The JSON file written by the old helpers is not migrated automatically
- **`ControllerConfig::current_layout` is not persisted**: it is runtime state rather than a user
  preference, so it is excluded from the settings file (`#[reflect(ignore)]`). `forced_layout` *is*
  persisted
- **Examples now use Bevy's `bsn!` scene notation**: `basic_input.rs`, `config_persistence.rs`,
  `controller_database.rs`, `controller_icons.rs`, `remapping.rs`, and `virtual_cursor.rs` build
  their UI with `commands.spawn_scene(bsn! { ... })` instead of `commands.spawn((...))` and
  `.with_children(...)`. Visual output is unchanged. `remapping.rs` attaches its button observer with
  `on(...)` instead of `.observe(...)`, and `controller_icons.rs` / `remapping.rs` express their
  repeated sub-trees as scene functions
- **`ButtonIcon` and `GameAction` implement `Default`**: required for the types to be used in `bsn!`
  scenes, where components must be `Clone + Default`. `ButtonIcon::default()` is `FaceDown` and
  `GameAction::default()` is `Confirm`
- **`VirtualKeyboard::cursor` is now a grapheme-cluster index** instead of a byte offset, and
  `VirtualKeyboard::max_length` is counted in grapheme clusters to match
  `EditableText::max_characters`. The buffer is now edited with `unicode-segmentation`, which matches
  the grapheme model Bevy's `EditableText` uses
- **README**: Refreshed for Bevy 0.20 / bevy_archie 0.4.x. The Rust badge now reads 1.97.1+, the Bevy
  badge reads 0.20, and the branch-policy note and version-compatibility table list `main` as Bevy
  0.20.x with `bevy-0.19` and `bevy-0.18` as the maintenance branches
- **README**: Corrected code samples that no longer compiled against the current API —
  `ActionMap::bind` is now `bind_gamepad` (with `GamepadButton`, not `GamepadButtonType`),
  `ControllerConfig::force_layout` is `forced_layout`, `ControllerConfig::load_or_default` returns
  `Self` rather than a `Result`, `ControllerIconAssets::get_icon` takes
  `(ButtonIcon, ControllerLayout, IconSize, &AssetServer)`, and Bevy 0.20's `MessageReader` replaces
  `EventReader`
- **README**: Removed the `Actionlike` trait bullet — no such trait exists in the crate — and added a
  Cargo feature table, the `ControllerIconDisplay` auto-update pattern, the undocumented
  `controller_database.rs` example, and links to the Joypad OS documentation
- **README**: Fixed the controller support matrix to match `ControllerModel::default_layout` and the
  `supports_gyro` / `supports_touchpad` / `supports_adaptive_triggers` data (added Switch 2 GameCube;
  corrected the 8BitDo M30 layout), and removed broken links to `docs/TEST_COVERAGE.md` and
  `LICENSE-APACHE`

### Fixed

- **`VirtualKeyboard` panicked on non-ASCII input**: the input buffer was byte-indexed, so typing a
  multi-byte character (an accented letter, an emoji) and then another character tripped
  `String`'s char-boundary assertion and crashed the app. Backspace also deleted a single byte
  rather than a character. The buffer and cursor are now grapheme-cluster aware, covered by six new
  regression tests including ZWJ emoji sequences

### Internal

- **`unicode-segmentation` 1.13**: added as a dependency for grapheme-cluster aware text editing in
  the virtual keyboard
- **Virtual keyboard `EditableText` investigation**: the decision to keep `VirtualKeyboard` as the
  editing source of truth rather than migrating onto Bevy's `EditableText` is recorded in
  [`docs/dev/VIRTUAL_KEYBOARD_EDITABLE_TEXT.md`](docs/dev/VIRTUAL_KEYBOARD_EDITABLE_TEXT.md)

## [0.4.1] - 2026-10-25

### Changed

- **`dirs` 7.0**: Bump `dirs` 6.0 → 7.0. This is a semver-major bump on a direct dependency, but it is
  behaviourally inert for this crate. The only breaking change in `dirs` 7 is one line in
  `src/win.rs`, where `preference_dir()` now resolves to `known_folder_roaming_app_data()`
  instead of `known_folder_local_app_data()`. This crate calls only `dirs::config_dir()`, whose
  implementation and signature (`-> Option<PathBuf>`) are byte-identical between the two
  versions, and the dependency list is unchanged. The upstream project also moved from GitHub to
  Codeberg, which is the substance of the major bump

### Internal

- **CI action updates**: `actions/cache` v5.0.5 → v6.1.0, `actions/checkout` v7.0.0 → v7.0.1,
  `github/codeql-action` v4.36.2 → v4.38.1, `gitleaks/gitleaks-action` v2.0.8 → v3.0.0,
  `ossf/scorecard-action` v2.4.3 → v2.4.4, `softprops/action-gh-release` v3.0.1 → v3.0.3. No
  change to the library or to the public API

## [0.4.0] - 2026-10-25

### Changed

- **Bevy 0.20**: Upgrade `bevy` dependency 0.19 → `0.20` (stable, `0.20.0`, released 2026-10-08). The library API is unchanged — only examples were updated for Bevy 0.20's new APIs
- **MSRV**: Raised to Rust 1.97.1 from 1.96, to match Bevy 0.20.0 final (the `0.20.0-rc.1` pre-release still allowed 1.96). The MSRV CI job pin moves with it
- **Example typography**: `FontSource::SansSerif` / `FontSource::Monospace` enum variants are gone in Bevy 0.20 — examples now use the `FontSource::sans_serif()` / `FontSource::monospace()` constructors (system-discoverable, no fonts vendored)
- **Example UI**: `remapping.rs` migrated from the deprecated `Button` + `Interaction` query pattern to `bevy::ui_widgets::Button` + a per-entity `On<Activate>` observer
- **Incidental lint fix**: `examples/steam_touchpad.rs` — four `(x + 1.0) * 0.5` patterns replaced with `f32::midpoint(x, 1.0)` for the Rust 1.98 `clippy::manual_midpoint` lint. `f32::midpoint` is also the form that cannot overflow

### Fixed

- **`cargo deny` CI**: `cargo deny check --config deny.toml <check>` passed `--config` as a
  subcommand argument, which cargo-deny rejects (`unexpected argument '--config' found`) — the
  `Cargo Deny` job had been failing on every push. `deny.toml` is auto-discovered from the
  project root, so the flag was redundant; the invocations are now `cargo deny check <check>`
- **`cargo audit` CI**: the `Security Audit` job keeps its own `--ignore` list in
  `security.yml` rather than reading `deny.toml`, and had drifted — it still ignored
  `RUSTSEC-2024-0436` (`paste`, no longer in the dependency tree) and lacked the two
  advisories that do apply. Both tools now ignore the same two advisories, which are
  documented in `deny.toml` with the dependency chain that causes them and the condition
  that clears each one
- **CI clippy coverage**: the clippy step ran without `--all-targets`, so it checked only the
  library and silently skipped every `#[cfg(test)]` module and the `tests/` integration crate.
  Lints there — including stale `#[expect(clippy::float_cmp)]` attributes that no longer match
  anything — passed CI and then surfaced in the editor. Both the gating clippy step and the
  SARIF step now pass `--all-targets`

### Branching

- `main` is now the Bevy 0.20.x line (the migration landed via PR #51). `bevy-0.19` (Bevy
  0.19.x maintenance, cut from `main` at v0.3.0) and `bevy-0.18` (Bevy 0.18.x maintenance) are
  the maintenance branches. `bevy-0.20` remains as a merged, historical branch
- A `release/<version>` branch is used to stage each release: release-prep commits land
  there, and the branch is squash-merged into `main` with a `chore: bump version to <version>`
  subject, which is what the auto-tag workflow gates on

## [0.3.0] - 2026-06-25

### Changed

- **Bevy 0.19**: Upgrade `bevy` dependency 0.18 → 0.19 with all required API updates; `TextFont { font_size: N }` literals updated to the new `FontSize::Px(N)` form
- **`dirs` 6.0**: Bump `dirs` 5.0 → 6.0
- **Example typography**: Replace default font handle with semantic `FontSource` variants (`SansSerif`, `Monospace`, `BOLD`/`SEMIBOLD` weights) and `LetterSpacing::Px` on titles
- **MSRV**: Raised to Rust 1.96 to match Bevy 0.19 requirements
- **Branch policy**: `main` now tracks Bevy 0.19.x; `bevy-0.18` is the maintenance branch; `bevy-0.17` retired

### CI

- Pin all GitHub Actions to immutable commit SHAs (supply-chain hardening)
- Add `gitleaks` secret-scanning workflow (all branches, full history)
- Add OSSF Scorecard supply-chain scoring workflow
- Add `verify-ci` gate to `release.yml` — polls CI status before publishing
- Overhaul `codeql.yml`: `build-mode: none`, `security-extended` queries, `timeout-minutes: 30`
- Add cargo cache to cross-platform CI job
- Simplify `dependabot-auto-merge.yml` with `concurrency` group and `permissions: read-all`

## [0.2.4] - 2026-04-20

### Fixed

- **Windows asset paths**: Normalize backslash separators in controller icon paths on Windows
- **DualSense clippy**: Fix `map_unwrap_or` lint in DualSense motion state check

### Changed

- **Rust toolchain**: Switch to `stable` channel (from pinned `1.95.0`) for local dev and CI
- **CI toolchain alignment**: Ensure `rustfmt` and `clippy` components install on the active toolchain

### Removed

- Stray backup file (`src/motion/dualsense.rs.bak2`) excluded from crate distribution

## [0.2.3] - 2026-04-03

> **Note:** `v0.2.3` was tagged on `main` but never published to crates.io. Changes are included in `0.2.4`.

## [0.2.2] - 2026-03-12

### Added

- **Clippy SARIF scanning**: Clippy results now upload to GitHub Code Scanning via SARIF format
- **CodeQL on both branches**: Extended CodeQL analysis to scan `main` and `bevy-0.17`

### Removed

- **`sync-branches` workflow**: No longer needed after branch restructure — `main` (Bevy 0.18) and `bevy-0.17` are independent codebases

## [0.2.1] - 2026-03-12

### Changed

- **Branch restructure**: `main` now targets Bevy 0.18; Bevy 0.17 support continues on the [`bevy-0.17`](https://github.com/greysquirr3l/bevy-archie/tree/bevy-0.17) branch

### Fixed

- Fixed CI MSRV toolchain from 1.93 to 1.94 to match `rust-version` in Cargo.toml
- Updated README to reflect branch restructure and version compatibility table

## [0.2.0] - 2026-03-07

### Changed

- **MSRV Upgraded to Rust 1.94.0** (from 1.93)
  - Leverages `LazyLock::force_mut` for safer lazy state initialization in controller detection
  - Uses stabilized `Peekable::next_if_map` for more ergonomic input buffer peeking in state machines
  - Stable `impl TryFrom<char> for usize` for safer key mapping conversions
  - TOML v1.1 support enables future multiline string configurations in Cargo.toml
  - Enhanced closure lifetime handling improves correctness for input callback internals
  - Unicode 17.0 support provides updated character categorization for text input
  - Stable Cargo config include key allows better organization of build-time icon configurations

## [0.2.0-beta.4] - 2026-01-23

### Added

- **Actionlike Trait**: New trait for defining custom action types, inspired by leafwing-input-manager
  - Implement `Actionlike` on your own enum types for type-safe action handling
  - Automatic reflection support via Bevy's `Reflect` trait
- **Virtual Input Composites** (`src/virtual_input.rs`): Combine multiple inputs into unified axes
  - `VirtualAxis` - Combine two buttons into a -1.0 to 1.0 axis
  - `VirtualDPad` - Combine four buttons into a 2D vector
  - `VirtualDPad3D` - Combine six buttons into a 3D vector
  - `VirtualButton` - Combine multiple buttons with OR/AND logic
- **Button Chords & Combos** (`src/chords.rs`): Advanced chord and combo detection
  - `ButtonChord` - Detect simultaneous button presses
  - `ClashStrategy` - Configure how overlapping chords are resolved
  - `ModifierKey` - Shift/Ctrl/Alt modifier support for keyboard
  - Configurable timing windows for chord detection
- **Input Mocking for Tests** (`src/testing.rs`): Comprehensive testing utilities
  - `MockInput` - Builder pattern for simulating input states
  - `MockInputPlugin` - Drop-in plugin for test environments
  - `MockInputSequence` - Script input sequences for automated testing
- **Touch Joystick** (`src/touch_joystick.rs`): Mobile-style virtual joysticks
  - Configurable dead zones and sensitivity
  - Fixed or floating anchor modes
  - Multi-touch support for dual-stick layouts
- **Conditional Input Bindings** (`src/conditions.rs`): Context-aware action triggering
  - `InputCondition` trait with `Always`, `InState`, `WhenResource`, `Custom` variants
  - Chain conditions with `and()`, `or()`, `negated()` methods
  - State-based binding activation (menu vs gameplay)
- **Network Input Synchronization** (`src/networking.rs`): Multiplayer input sync
  - `ActionDiff` - Efficient delta encoding for input state changes
  - `ActionDiffBuffer` - Rollback-friendly input history
  - Serialization helpers for netcode integration
- **Build Script Helpers** (`src/build_helpers.rs`): Asset pipeline utilities
  - `ControllerIconConfig` - Configure icon asset discovery
  - `generate_icon_manifest()` - Generate icon manifests at build time
  - Platform-specific asset organization
- **Input State Machine** (`src/state_machine.rs`): FSM for input-driven state transitions
  - `InputStateMachine` - Define states and transitions based on actions
  - `StateMachineBuilder` - Fluent API for state machine construction
  - Automatic transition detection and state change events

### Fixed

- Fixed 47+ clippy pedantic warnings across all new modules
- Added `#[must_use]` attributes to all builder methods and pure functions
- Implemented `std::ops::Not` trait for `InputCondition` (use `!condition` instead of `condition.not()`)
- Added proper `# Errors` and `# Panics` documentation sections

## [0.2.0-beta.3] - 2026-01-23

### Added

- **Enhanced Controller Database**: Expanded VID/PID detection database with 30+ controller entries
  - PlayStation 3 DualShock 3 controllers (wired and Bluetooth)
  - Nintendo Switch 2 Pro Controller and GameCube-style controller
  - 8BitDo M30 and SN30 Pro controllers
  - HORI Fighting Commander and HORIPAD series
  - Additional Amazon Luna controller VIDs
- **Motion Sensor Calibration**: Hardware-accurate calibration constants for motion sensors
  - DualSense (PS5): ±2000°/s gyro, ±4g accelerometer at 16-bit resolution
  - DualShock 4 (PS4): ±2000°/s gyro, ±4g accelerometer at 16-bit resolution
  - DualShock 3 (PS3): ±500°/s gyro, ±2g accelerometer at 10-bit resolution
  - Nintendo Switch: ±2000°/s gyro, ±8g accelerometer at 16-bit resolution
- **Touchpad Resolution Constants**: Precise touchpad dimensions for coordinate normalization
  - DualShock 4: 1920×943 pixels
  - DualSense: 1920×1080 pixels
  - Steam Controller/Deck: 32767×32767 (16-bit range)
- **Hardware Constants Module** (`src/constants.rs`): Analog stick and trigger conventions
  - Standard 8-bit conventions (0-255 range, 128 center)
  - Normalization/denormalization helpers
  - Configurable deadzone application
- **Connection Type Detection**: `ConnectionType` enum and `connection_type_hint()` method
- **Controller Quirks System**: `ControllerQuirk` enum for handling device-specific behaviors
- **New Example**: `controller_database.rs` demonstrating enhanced detection capabilities

## [0.2.0-beta.2] - 2026-01-22

### Added

- Amazon Luna controller detection and support
  - Automatically detected via controller name containing "luna" or "amazon"
  - Uses Xbox-style button layout (A/B/X/Y, LB/RB, LT/RT)
  - SDL GameControllerDB mappings available for all platforms

## [0.1.3] - 2026-01-16

### Added

- Hardware integration examples:
  - `ps5_dualsense_motion.rs` - DualSense gyro/touchpad via HID
  - `switch_pro_gyro.rs` - Switch Pro Controller gyro via SDL2
  - `steam_touchpad.rs` - Steam Deck/Controller touchpad via Steam Input API
- Motion backend abstraction system (`src/motion/`):
  - `MotionBackend` trait for platform-specific implementations
  - `DualSenseBackend` implementation using `dualsense-rs` crate
  - Stub backend for platforms without motion support
- New Cargo features:
  - `motion-backends` - Enable motion backend abstractions
  - `dualsense` - Enable DualSense HID support via `dualsense-rs`
- Documentation:
  - `docs/HARDWARE_INTEGRATION_GUIDE.md` - Comprehensive hardware integration guide
  - `examples/README.md` - Examples documentation with feature matrix
  - `CONTRIBUTING.md` - Contribution guidelines
  - `CONTRIBUTORS.md` - Maintainer attribution
  - `VERSIONING.md` - Branch strategy and versioning documentation
- CI/CD infrastructure:
  - GitHub Actions workflows (CI, security audit, release, CodeQL)
  - Dependabot configuration with auto-merge for patches
  - Multi-branch support for Bevy version maintenance (0.17, 0.18)

### Changed

- Dependabot now ignores Bevy minor/major updates (requires manual migration)
- CI workflows run on `main`, `bevy-0.17`, and `bevy-0.18` branches
- Repository metadata updated with correct URLs and documentation links

## [0.1.2] - 2026-01-16

### Fixed

- Fixed compilation errors in examples due to Bevy 0.17 API changes
- Updated `ChildBuilder` references to `ChildSpawnerCommands` in all examples
- Fixed `MessageWriter.send()` calls to use `.write()` method
- Fixed `ControllerConfig::load()` to use `load_from_file()` in config_persistence example
- Resolved Camera2d initialization in examples
- Added `StartRemapEvent` to prelude exports

### Added

- Dependency check configuration with `deny.toml` for CI
- Security audit configuration with `.cargo/audit.toml`
- License allowlist including MIT, Apache-2.0, BSD-\*, ISC, Zlib, MIT-0, CC0-1.0, Unicode-3.0, MPL-2.0
- Advisory ignore for RUSTSEC-2024-0436 (unmaintained paste crate from Bevy dependencies)

## [0.1.1] - 2026-01-15

### Added

- Initial release of bevy-archie controller support library
- Core input device detection (mouse, keyboard, gamepad)
- Action mapping system with customizable bindings
- Controller icon system with automatic layout detection
- Support for Xbox, PlayStation, Nintendo, Steam, and Stadia controllers
- Controller remapping at runtime
- Virtual keyboard for controller text input
- Virtual cursor for gamepad-controlled mouse navigation
- Configuration persistence to JSON files
- Per-stick sensitivity and inversion settings
- Configurable deadzone support
- Haptic feedback system with rumble patterns (Constant, Pulse, Explosion, DamageTap, HeavyImpact, Engine, Heartbeat)
- Input buffering and combo detection system
- Action modifiers (Tap, Hold, DoubleTap, LongPress, Released)
- Multiplayer support with player-to-controller assignment
- Controller profiles with automatic detection
- Gyroscope and accelerometer support (placeholder - platform-specific implementation required)
- PlayStation touchpad support with multi-touch and gesture detection
- Input debugging tools with visualization
- Input recording and playback for automated testing
- Comprehensive documentation and examples

### Changed

- Migrated from Bevy 0.16 Event system to Bevy 0.17 Message system
- All event types now use `Message` trait
- `EventReader`/`EventWriter` replaced with `MessageReader`/`MessageWriter`

### Fixed

- 162 clippy pedantic warnings resolved
- Improved API design with `#[must_use]` attributes on 56+ methods
- Refactored `VirtualCursorState` to use enum instead of multiple booleans
- Optimized query iteration patterns
- Fixed documentation with proper backticks for product names

### Dependencies

- bevy = "0.17.3"
- serde = "1.0"
- serde_json = "1.0"
- dirs = "5.0"

## [0.1.0] - 2026-01-15

### Added

- Initial project structure
- Core plugin architecture
- Basic input detection
- Action system foundation

---

## Version History

### Version Numbering

This project follows [Semantic Versioning](https://semver.org/):

- **MAJOR** version for incompatible API changes
- **MINOR** version for backwards-compatible functionality additions
- **PATCH** version for backwards-compatible bug fixes

### Compatibility

- **Bevy 0.20.x**: Current version (0.8.x)
- Older Bevy versions are maintained on the `bevy-0.19` and `bevy-0.18` branches

### Deprecated Features

- `ControllerConfig::load_or_default`, `load_from_file`, `save_default`, `save_to_file`, and
  `default_config_path` — use Bevy's `SettingsPlugin` instead. Still present in `0.7.0`; the
  removal has not shipped yet.

### Removed Features

None yet.

---

## Contributing

When contributing, please:

1. Add entries to the `[Unreleased]` section
2. Use the categories: Added, Changed, Deprecated, Removed, Fixed, Security
3. Keep entries concise and user-focused
4. Link to relevant issues/PRs where applicable
5. Update this changelog in the same PR as the changes

## Release Process

1. Create a `release/<version>` branch from `main`
2. Update version in `Cargo.toml`
3. Move `[Unreleased]` changes to new version section
4. Update version comparison links
5. Squash-merge the release branch into `main` with the subject
   `chore: bump version to <version>` — the auto-tag workflow gates on `main`'s HEAD
   subject, so a plain merge commit will not trigger the tag
6. The auto-tag workflow pushes `v<version>`, and the Release workflow publishes to
   crates.io and creates the GitHub Release
7. Publish to crates.io (when ready)

---

[0.8.0]: https://github.com/greysquirr3l/bevy-archie/compare/v0.7.2..v0.8.0
[0.7.2]: https://github.com/greysquirr3l/bevy-archie/compare/v0.7.1..v0.7.2
[0.7.1]: https://github.com/greysquirr3l/bevy-archie/compare/v0.7.0..v0.7.1
[0.7.0]: https://github.com/greysquirr3l/bevy-archie/compare/v0.6.0..v0.7.0
[0.6.0]: https://github.com/greysquirr3l/bevy-archie/compare/v0.5.0..v0.6.0
[0.5.0]: https://github.com/greysquirr3l/bevy-archie/compare/v0.4.1..v0.5.0
[0.4.1]: https://github.com/greysquirr3l/bevy-archie/compare/v0.4.0..v0.4.1
[0.4.0]: https://github.com/greysquirr3l/bevy-archie/compare/v0.3.0..v0.4.0
[0.3.0]: https://github.com/greysquirr3l/bevy-archie/compare/v0.2.4..v0.3.0
[0.2.4]: https://github.com/greysquirr3l/bevy-archie/compare/v0.2.3..v0.2.4
[0.2.3]: https://github.com/greysquirr3l/bevy-archie/compare/v0.2.2..v0.2.3
[0.2.2]: https://github.com/greysquirr3l/bevy-archie/compare/v0.2.1..v0.2.2
[0.2.1]: https://github.com/greysquirr3l/bevy-archie/compare/v0.2.0..v0.2.1
[0.2.0]: https://github.com/greysquirr3l/bevy-archie/compare/v0.2.0-beta.4..v0.2.0
[0.1.3]: https://github.com/greysquirr3l/bevy-archie/releases/tag/v0.1.3
[0.1.2]: https://github.com/greysquirr3l/bevy-archie/releases/tag/v0.1.2
[0.1.1]: https://github.com/greysquirr3l/bevy-archie/releases/tag/v0.1.1
[0.1.0]: https://github.com/greysquirr3l/bevy-archie/releases/tag/v0.1.0
