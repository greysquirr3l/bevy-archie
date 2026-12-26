# Versioning and Branch Strategy

bevy\_archie follows [Semantic Versioning](https://semver.org/) and maintains compatibility branches for different Bevy versions.

## Branch Strategy

| Branch      | Bevy Version | Status             | Crate Version |
| ----------- | ------------ | ------------------ | ------------- |
| `main`      | 0.20.x       | Active Development | 0.8.x         |
| `bevy-0.19` | 0.19.x       | Maintenance mirror | 0.3.x         |
| `bevy-0.18` | 0.18.x       | Maintenance mirror | 0.2.x         |

## Deprecation Notice

Bevy 0.17 support (crate `0.1.x`) is end-of-life. The `bevy-0.17` branch has been retired; the final 0.1.x releases remain on [crates.io](https://crates.io/crates/bevy_archie/versions) for existing consumers.

- New development should target Bevy 0.20 (`main`, crate `0.8.x`)
- Bevy 0.19 maintenance-only patches target `bevy-0.19` (crate `0.3.x`)
- Bevy 0.18 maintenance-only patches target `bevy-0.18` (crate `0.2.x`)

### Branch Lifecycle

1. **main** - Always tracks the latest stable Bevy version we fully support
2. **bevy-X.Y** - Created when a new Bevy version releases, for migration work
3. Once migration is complete and stable, the version branch merges to `main`
4. The previous version branch enters maintenance mode (security/critical fixes only)

## Version Mapping

| bevy\_archie | Bevy   | Rust    | Notes          |
| ------------ | ------ | ------- | -------------- |
| 0.8.x        | 0.20.x | 1.97.1+ | Current stable |
| 0.7.x        | 0.20.x | 1.97.1+ | Maintenance    |
| 0.6.x        | 0.20.x | 1.97.1+ | Maintenance    |
| 0.5.x        | 0.20.x | 1.97.1+ | Maintenance    |
| 0.3.x        | 0.19.x | 1.96+   | Maintenance    |
| 0.2.x        | 0.18.x | 1.95+   | Maintenance    |

## Upgrade Path

### From bevy\_archie 0.7 to 0.8 (Bevy 0.20)

- Add a `RemapEvent::Swapped` arm to exhaustive matches
- Remove `NetworkInputPlugin` and `NetworkInputConfig`; they had no effect
- Replace `DualSenseBackend` with `Sdl3MotionPlugin`
- Bindings you saved by serializing `ActionMap` directly held nothing. `SavedBindings` files still load
- If you changed `swap_sticks` or the `MotionConfig` values, they now take effect

### From bevy\_archie 0.7.1 to 0.7.2 (Bevy 0.20)

No code changes are needed. If your app supplies motion data:

- Each shake or flick is reported once. Remove any code that ignored the repeats
- Flicks are reported when the movement ends, and very soft shakes no longer count

### From bevy\_archie 0.7.0 to 0.7.1 (Bevy 0.20)

No code changes are needed to compile, but some behaviour changes:

- Combos match in the order they are written. If you reversed your sequences to make them work in
  0.7.0 or earlier, turn them back around
- `ControllerConfig::current_layout` follows the gamepad in use. Set `forced_layout` to keep one
- Combos, long presses, and touchpad swipes are reported once instead of repeating
- See the [changelog](CHANGELOG.md) for the full list

### From bevy\_archie 0.6.x to 0.7.x (Bevy 0.20)

Key changes in 0.7.x:

- `ControllerLayout` gains `Arcade` and `Genesis`, and `ControllerConfig` gains
  `axis_release_margin`
- Input is seen in the frame it arrives, and presses shorter than a frame are reported
- `ActionMap` and `PlayerActionMap` are generic over the action type
- See the [0.6 → 0.7 migration guide](docs/dev/0.6_TO_0.7_MIGRATION.md) for the full recipe

### From bevy\_archie 0.4.x to 0.5.x (Bevy 0.20)

Key changes in 0.5.x:

- `ControllerConfig` is now a Bevy `SettingsGroup` and is persisted with `SettingsPlugin`. The
  crate's own JSON helpers are deprecated and will be removed in a future release
- The virtual keyboard buffer and cursor are now grapheme-cluster aware instead of byte-indexed
- See the [0.4 → 0.5 migration guide](docs/dev/0.4_TO_0.5_MIGRATION.md) for the full recipe

### From bevy\_archie 0.3.x (Bevy 0.19) to 0.4.x (Bevy 0.20)

Key changes in 0.4.x:

- Updated to Bevy 0.20 APIs
- See the upstream [Bevy 0.19 → 0.20 migration guide](https://bevy.org/learn/migration-guides/0-19-to-0-20/) for details
- See this repo's [Bevy 0.19 → 0.20 notes](docs/dev/BEVY_0.19_TO_0.20_MIGRATION.md)

### From bevy\_archie 0.1.x (Bevy 0.17) to 0.2.x (Bevy 0.18)

See [Migration Guide](docs/dev/BEVY_0.17_TO_0.18_MIGRATION.md) for detailed instructions.

Key changes in 0.2.x:

- Updated to Bevy 0.18 APIs
- Active feature development and fixes
- 0.17 support moving to end-of-support after deprecation window

## Dependency Management

Dependabot is configured to:

- **Allow** patch updates for Bevy (0.17.1 → 0.17.2)
- **Ignore** minor/major Bevy updates (requires manual migration)
- **Auto-merge** patch updates for non-Bevy dependencies

This ensures stability while keeping dependencies secure.

## Release Process

### Patch Releases (0.5.0 → 0.5.1)

- Bug fixes and security updates
- No breaking changes
- Released from maintenance branches as needed

### Minor Releases (0.4.x → 0.5.0)

- New features and Bevy version support
- May contain breaking changes
- Released when migration to a new Bevy version is complete

### Creating a Release

```bash
# Ensure version in Cargo.toml matches
git tag v0.5.0
git push origin v0.5.0
```

The release workflow automatically:

1. Verifies version matches tag
2. Publishes to crates.io
3. Creates GitHub release with changelog

## Supporting Multiple Bevy Versions

Users can select their Bevy version in `Cargo.toml`:

```toml
# For Bevy 0.20
[dependencies]
bevy_archie = "0.8"

# For Bevy 0.19
[dependencies]
bevy_archie = "0.3"

# For Bevy 0.18
[dependencies]
bevy_archie = "0.2"
```

## Contributing

When contributing, target the appropriate branch:

- New features and standard fixes → `main`
- Bevy 0.19 maintenance-only patches → `bevy-0.19`
- Bevy 0.18 maintenance-only patches → `bevy-0.18`
