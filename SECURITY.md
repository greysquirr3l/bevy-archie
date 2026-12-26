# Security Policy

## Supported Versions

We release patches for security vulnerabilities. Currently supported versions:

| Version | Supported          |
| ------- | ------------------ |
| 0.8.x   | :white_check_mark: |
| 0.7.x   | :white_check_mark: |
| 0.6.x   | :white_check_mark: |
| 0.5.x   | :white_check_mark: |
| 0.4.x   | :white_check_mark: |

## Reporting a Vulnerability

We take the security of bevy-archie seriously. If you believe you have found a security vulnerability, please report it to us as described below.

**Please do not report security vulnerabilities through public GitHub issues.**

Instead, please report them via email to the repository owner at the email associated with the GitHub account [@greysquirr3l](https://github.com/greysquirr3l).

You should receive a response within 48 hours. If for some reason you do not, please follow up via email to ensure we received your original message.

Please include the requested information listed below (as much as you can provide) to help us better understand the nature and scope of the possible issue:

* Type of issue (e.g. buffer overflow, injection, cross-site scripting, etc.)
* Full paths of source file(s) related to the manifestation of the issue
* The location of the affected source code (tag/branch/commit or direct URL)
* Any special configuration required to reproduce the issue
* Step-by-step instructions to reproduce the issue
* Proof-of-concept or exploit code (if possible)
* Impact of the issue, including how an attacker might exploit the issue

This information will help us triage your report more quickly.

## Preferred Languages

We prefer all communications to be in English.

## Policy

We follow the principle of [Responsible Disclosure](https://en.wikipedia.org/wiki/Responsible_disclosure).

## Security Considerations

### Input Validation

This library processes controller input from hardware devices. While the library itself does not execute arbitrary code from input data, users should be aware that:

* Controller input is read through Bevy's gamepad abstraction layer
* Configuration files are loaded from TOML, via Bevy's `SettingsPlugin`, and should be validated before use
* `SavedBindings` can be loaded from a file your app chooses. Treat that file as user-editable: it can
  bind any gamepad button to any action
* A saved `ActionMap`, `PlayerActionMap`, or input recording is also user-editable. Loading rejects
  axis thresholds outside 0 to 1, but does not limit how large a file is
* The `sdl3` features run the SDL3 C library, which reads controllers directly. Keep it up to date:
  `sdl3` uses the copy installed on the system
* The `networking` module serializes and deserializes action diffs as JSON
  (`serialize_diffs` / `deserialize_diffs`). These helpers are transport-agnostic and are **not**
  authenticated, encrypted, or size-limited by this library. Treat every byte passed to
  `deserialize_diffs` as untrusted: authenticate and authorize the sender at the transport layer,
  enforce a maximum payload size before deserializing, and never trust an `ActionDiff` you did not
  verify. A peer that can write to your input stream can drive any action in your game
* `ActionDiffBuffer` is bounded by `max_size` so a local peer cannot grow it without limit, but
  `NetworkedInput::receive_diffs` accepts an unbounded iterator — bound it before calling
* Controller names and USB vendor/product IDs are reported by the device and can be spoofed. Use
  `DetectedController` to choose layouts and profiles, not to decide whether to trust a device
* The `testing` module (`MockInput`, `MockInputPlugin`) injects synthetic input that bypasses
  hardware entirely. Do not register `MockInputPlugin` in a shipping build: any code path that can
  reach it can drive player actions without a physical controller

### Data Privacy

* Controller configurations may be saved to disk in platform-specific directories
* No telemetry or analytics data is collected by this library
* Users should be aware that saved configurations may contain gameplay preferences

### Dependencies

This project depends on:

* Bevy Engine (0.20.x) - A data-driven game engine
* serde/serde_json - For configuration serialization
* unicode-segmentation - For grapheme-cluster aware text editing
* dirs - For platform-specific directory paths

The `dirs` dependency is used only by the deprecated `ControllerConfig` JSON helpers
(`load_from_file`, `save_to_file`, and their defaults), which will be removed in a future release.
New code should use Bevy's `SettingsPlugin` instead — see the
[migration recipe](docs/dev/0.4_TO_0.5_MIGRATION.md#controller-config-persistence--bevy-settingsplugin).

We monitor our dependencies for security advisories through:

* GitHub Dependabot
* cargo-audit
* Regular dependency updates

### Best Practices

When using this library:

1. Validate user-provided configuration files before loading
2. Implement rate limiting if allowing users to save configurations frequently
3. Sanitize file paths if allowing custom configuration locations
4. Use the library's safe APIs and avoid `unsafe` code blocks where possible
5. In multiplayer, replicate *intent* through an authenticated transport rather than relying on
   `networking`'s JSON helpers for trust. Validate every received `ActionDiff` against the sending
   player's authority before applying it
6. When using per-player input (`PlayerActionState`, `PlayerInputBuffers`,
   `PlayerChordBindings`), verify that the `PlayerId` a client claims matches the one your
   `ControllerOwnership` assigned to it. The library resolves ownership from the local
   `ControllerOwnership` resource and does not authenticate remote player identity

## Acknowledgments

We appreciate the security research community and will acknowledge researchers who responsibly disclose vulnerabilities (with permission).
