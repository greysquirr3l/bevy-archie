//! Main controller plugin.
//!
//! This module provides the main plugin that ties together all
//! controller support functionality.

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::settings::SettingsPlugin;

/// The main controller support plugin.
///
/// Add this plugin to your app to enable controller support:
///
/// ```rust,no_run
/// use bevy::prelude::*;
/// use bevy_archie::prelude::*;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(ControllerPlugin::default())
///     .run();
/// ```
///
/// Use [`ControllerPlugin::with_settings`] to also persist
/// [`ControllerConfig`](crate::config::ControllerConfig) to disk with Bevy's `SettingsPlugin`.
#[derive(Debug, Clone, Default)]
pub struct ControllerPlugin {
    /// Base path for controller icon assets.
    pub icon_base_path: Option<String>,

    /// Application name used to persist [`ControllerConfig`](crate::config::ControllerConfig)
    /// to disk with Bevy's [`SettingsPlugin`].
    ///
    /// When set, the plugin adds `SettingsPlugin::new(name)` to the app. The settings file
    /// is written to `{preferences_dir}/{name}/settings.toml`.
    pub settings_app_name: Option<String>,
}

impl ControllerPlugin {
    /// Create a new controller plugin with custom icon path.
    pub fn with_icon_path(icon_path: impl Into<String>) -> Self {
        Self {
            icon_base_path: Some(icon_path.into()),
            settings_app_name: None,
        }
    }

    /// Create a new controller plugin that persists [`ControllerConfig`](crate::config::ControllerConfig)
    /// to disk using Bevy's `SettingsPlugin`.
    ///
    /// The application name determines where the settings file lives:
    /// `{preferences_dir}/{app_name}/settings.toml`.
    ///
    /// ```rust,no_run
    /// use bevy::prelude::*;
    /// use bevy_archie::prelude::*;
    ///
    /// App::new()
    ///     .add_plugins(DefaultPlugins)
    ///     .add_plugins(ControllerPlugin::with_settings("com.example.mygame"))
    ///     .run();
    /// ```
    pub fn with_settings(app_name: impl Into<String>) -> Self {
        Self {
            icon_base_path: None,
            settings_app_name: Some(app_name.into()),
        }
    }

    /// Set the application name used for settings persistence.
    ///
    /// Composes with the other constructors:
    /// `ControllerPlugin::with_icon_path("icons/x").with_settings_app_name("com.example.app")`.
    #[must_use]
    pub fn with_settings_app_name(mut self, app_name: impl Into<String>) -> Self {
        self.settings_app_name = Some(app_name.into());
        self
    }
}

impl Plugin for ControllerPlugin {
    fn build(&self, app: &mut App) {
        configure_system_sets(app);

        // Register core types
        crate::config::register_config_types(app);
        crate::detection::register_detection_types(app);
        crate::actions::register_action_types(app);
        crate::icons::register_icon_types(app);
        crate::virtual_cursor::register_virtual_cursor_types(app);

        // Register new feature types
        crate::haptics::register_haptics_types(app);
        crate::input_buffer::register_input_buffer_types(app);
        crate::multiplayer::register_multiplayer_types(app);
        crate::gyro::register_gyro_types(app);
        crate::touchpad::register_touchpad_types(app);
        crate::action_modifiers::register_action_modifier_types(app);
        crate::profiles::register_profile_types(app);
        crate::debug::register_debug_types(app);
        crate::chords::register_chord_types(app);
        crate::virtual_input::register_virtual_input_types(app);

        // Set up icon path if provided
        if let Some(path) = &self.icon_base_path {
            app.insert_resource(crate::icons::ControllerIconAssets::new(path.clone()));
        }

        // Persist `ControllerConfig` through Bevy's `SettingsPlugin` if requested.
        // This is added after the config resource is registered so the loaded
        // settings are applied on top of the registered defaults.
        if let Some(app_name) = &self.settings_app_name {
            app.add_plugins(SettingsPlugin::new(app_name));
        }

        // Add core systems
        crate::detection::add_detection_systems(app);
        crate::actions::add_action_systems(app);
        crate::icons::add_icon_systems(app);
        crate::virtual_cursor::add_virtual_cursor_systems(app);

        // Add new feature systems
        crate::haptics::add_haptics_systems(app);
        crate::input_buffer::add_input_buffer_systems(app);
        crate::multiplayer::add_multiplayer_systems(app);
        crate::gyro::add_gyro_systems(app);
        crate::touchpad::add_touchpad_systems(app);
        crate::action_modifiers::add_action_modifier_systems(app);
        crate::profiles::add_profile_systems(app);
        crate::debug::add_debug_systems(app);

        // Add newly wired module systems
        crate::chords::add_chord_systems(app);
        app.add_plugins(crate::conditions::ConditionsPlugin);
        app.add_plugins(crate::touch_joystick::TouchJoystickPlugin);

        // Add feature-gated systems
        #[cfg(feature = "remapping")]
        crate::remapping::add_remapping_systems(app);

        #[cfg(feature = "virtual_keyboard")]
        crate::virtual_keyboard::add_virtual_keyboard_systems(app);
    }
}

/// Order the [`PreUpdate`] sets after Bevy has filled its input resources, so input is
/// seen in the frame it arrives.
pub(crate) fn configure_system_sets(app: &mut App) {
    app.configure_sets(
        PreUpdate,
        (ControllerSystemSet::Detection, ControllerSystemSet::Actions)
            .chain()
            .after(InputSystems),
    );
}

/// System set for controller input processing.
///
/// `Detection` and `Actions` run in [`PreUpdate`], after Bevy's [`InputSystems`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, SystemSet)]
pub enum ControllerSystemSet {
    /// Device detection runs first.
    Detection,
    /// Action state updates.
    Actions,
    /// UI updates based on input state.
    UI,
}
