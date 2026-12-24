//! Phone layouts, and a contour build's connection panel: the shell-free
//! profile selector (Dev, Local, Custom) opened from Home and the party lobby.
//!
//! A production build spawns no server or connection UI at all: no panel, no
//! SERVER button, no presets (`crate::connection_profile`). In a contour build
//! the panel saves a profile for the next start; nothing switches in the
//! running process, so an account link or a store cache never crosses
//! profiles.
// i18n-strict
use bevy::{
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
    window::PrimaryWindow,
};

use crate::{
    connection_profile::{
        ActiveConnection, ConnectionProfile, CustomEndpoints, MAX_FIELD_CHARS, ProfileId,
        validate_lobby,
    },
    i18n::{Localized, UiLabel, tr},
    mobile_controls::{MobileControls, MobileControlsSet},
    net::ClientSession,
    ui::{
        Activated, ModalId, ModalRoot, ScrollArea, TestId, UiActionAppExt,
        theme::{
            self as ui, ButtonKind, Form, TextStyle,
            metric::{self, PhoneText},
        },
        tokens::{TextRole, border, color, radius, space},
        widgets::{self as kit, ButtonStyle, controls, surfaces},
    },
};

pub(crate) struct MobileUiPlugin;

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MobileUiLayout;

impl Plugin for MobileUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MobileControls>();
        app.init_resource::<ServerEntry>()
            .add_ui_action::<PhoneAction>()
            .add_systems(Startup, setup_phone_ui)
            .add_systems(
                Update,
                phone_menu_actions
                    .after(MobileControlsSet::Layout)
                    .after(crate::ui::UiSet::Dispatch)
                    .before(crate::help_overlay::HelpOverlaySet::Input)
                    .in_set(crate::input_context::InputContextSet::Modal),
            )
            .add_systems(
                Update,
                (address_keyboard, sync_phone_ui, refresh_connection_panel)
                    .chain()
                    .after(phone_menu_actions),
            )
            .add_systems(
                Update,
                close_server_entry_on_back
                    .before(crate::pause_menu::PauseMenuSet::Close)
                    .in_set(crate::input_context::InputContextSet::Modal),
            )
            .add_systems(
                PostUpdate,
                adapt_phone_layout
                    .in_set(MobileUiLayout)
                    .before(bevy::ui::UiSystems::Layout)
                    .after(crate::i18n::I18nSystems::Relabel)
                    .before(crate::i18n::I18nSystems::Font),
            );
    }
}

/// The custom profile field the keyboard types into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum CustomField {
    #[default]
    Lobby,
    Registry,
}

/// The connection panel of a contour build (`ModalId::ServerEntry`): the
/// profile it shows, the custom fields, the confirmation step and the outcome
/// of the last choice. It never opens in a production build.
#[derive(Resource, Default)]
pub(crate) struct ServerEntry {
    pub open: bool,
    /// The profile the panel shows; the one that runs next when it opens.
    choice: Option<ProfileId>,
    lobby: String,
    registry: String,
    field: CustomField,
    /// The profile the confirmation step asks to switch to.
    confirming: Option<ConnectionProfile>,
    /// A `connection.error.*` key and the custom field it is about.
    error: Option<(&'static str, Option<CustomField>)>,
    /// A `connection.notice.*` key: the outcome of the last choice.
    notice: Option<&'static str>,
    keyboard: bool,
}

impl ServerEntry {
    /// Opens the panel on the profile that runs next, with the saved custom
    /// lobby and registry filled in. Nothing opens in a production build or
    /// while a join is committed.
    pub(crate) fn open_for(&mut self, session: &ClientSession, connection: &ActiveConnection) {
        if !connection.selectable() || session.join_in_flight() || session.has_committed_join() {
            return;
        }
        let custom = connection.custom.clone().unwrap_or_default();
        self.open = true;
        self.choice = Some(connection.next().id);
        self.lobby = custom.lobby;
        self.registry = custom.registry.unwrap_or_default();
        self.field = CustomField::Lobby;
        self.confirming = None;
        self.error = None;
        self.notice = None;
    }

    fn custom(&self) -> CustomEndpoints {
        CustomEndpoints {
            lobby: self.lobby.trim().to_owned(),
            registry: Some(self.registry.trim().to_owned()).filter(|registry| !registry.is_empty()),
        }
    }

    /// Whether typed text goes into a custom field.
    fn editing(&self) -> bool {
        self.open && self.choice == Some(ProfileId::Custom) && self.confirming.is_none()
    }

    fn field_text(&mut self) -> &mut String {
        match self.field {
            CustomField::Lobby => &mut self.lobby,
            CustomField::Registry => &mut self.registry,
        }
    }

    fn type_text(&mut self, typed: &str) {
        let field = self.field;
        edit_field(field, self.field_text(), typed);
        self.error = None;
        self.notice = None;
    }

    fn delete(&mut self) {
        self.field_text().pop();
        self.error = None;
        self.notice = None;
    }
}

/// Opens the connection panel (Home's and the lobby's connection buttons);
/// without the resource, with this process's connection.
pub(crate) fn open_connection_panel(
    entry: &mut ServerEntry,
    session: &ClientSession,
    connection: Option<&ActiveConnection>,
) {
    match connection {
        Some(connection) => entry.open_for(session, connection),
        None => entry.open_for(session, &ActiveConnection::current()),
    }
}

/// Whether this build shows connection UI, from the resource when it exists.
pub(crate) fn offers_connection(connection: Option<&ActiveConnection>) -> bool {
    connection.map_or_else(
        crate::connection_profile::selectable,
        ActiveConnection::selectable,
    )
}

/// Actions owned by the connection panel. Home and Lobby own its entry points.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PhoneAction {
    /// Show a profile in the connection panel.
    Profile(ProfileId),
    /// Type into a custom field.
    Field(CustomField),
    /// Use the shown profile: asks to confirm a switch.
    Use,
    /// Save the switch for the next start.
    Confirm,
    /// Leave the confirmation step.
    Back,
    /// Desktop: start a fresh game now, so the saved profile runs.
    Restart,
    Close,
    Key(char),
    Backspace,
    Keyboard,
}
#[derive(Component)]
struct ServerEntryRoot;
/// The typed text of a custom field (`text_input`'s value), written in place.
#[derive(Component)]
struct ConnectionFieldValue(CustomField);

fn setup_phone_ui(mut commands: Commands, connection: Option<Res<ActiveConnection>>) {
    if offers_connection(connection.as_deref()) {
        // The panel itself is rebuilt by `refresh_connection_panel` while open.
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                display: Display::None,
                ..default()
            },
            ZIndex(150),
            ServerEntryRoot,
            ModalRoot(ModalId::ServerEntry),
            Name::new("ServerEntryRoot"),
        ));
    }
}

/// Keeps the characters a lobby address (`host:port`, `[v6]:port`) or, in the
/// registry field, an origin URL can contain, up to the field limit.
fn edit_field(field: CustomField, text: &mut String, typed: &str) {
    for ch in typed.chars() {
        let allowed = ch.is_ascii_alphanumeric()
            || matches!(ch, '.' | ':' | '-' | '[' | ']')
            || (field == CustomField::Registry && ch == '/');
        if allowed && text.chars().count() < MAX_FIELD_CHARS {
            text.push(ch);
        }
    }
}

fn phone_menu_actions(
    mut activated: MessageReader<Activated<PhoneAction>>,
    mut entry: ResMut<ServerEntry>,
    mut connection: Option<ResMut<ActiveConnection>>,
    mut exit: MessageWriter<AppExit>,
) {
    for &Activated { action, .. } in activated.read() {
        match action {
            PhoneAction::Close => {
                entry.open = false;
                entry.keyboard = false;
            }
            PhoneAction::Keyboard => entry.keyboard = !entry.keyboard,
            PhoneAction::Key(ch) if entry.editing() => entry.type_text(&ch.to_string()),
            PhoneAction::Backspace if entry.editing() => entry.delete(),
            action if entry.open => {
                if let Some(connection) = connection.as_deref_mut() {
                    if let Some(exit_now) = panel_action(&mut entry, connection, action) {
                        exit.write(exit_now);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The panel's steps: show a profile, use it (the running one cancels a saved
/// switch at once; another asks to confirm), confirm (saved for the next
/// start), restart (desktop). Returns the exit a successful restart needs.
fn panel_action(
    entry: &mut ServerEntry,
    connection: &mut ActiveConnection,
    action: PhoneAction,
) -> Option<AppExit> {
    match action {
        PhoneAction::Profile(id) => {
            entry.choice = Some(id);
            entry.confirming = None;
            entry.error = None;
            entry.notice = None;
        }
        PhoneAction::Field(field) => entry.field = field,
        PhoneAction::Use => {
            entry.error = None;
            entry.notice = None;
            let id = entry.choice.unwrap_or(connection.next().id);
            match connection.candidate(id, &entry.custom()) {
                Err(error) => {
                    let field = (id == ProfileId::Custom).then(|| {
                        if validate_lobby(connection.contour.as_deref(), &entry.lobby).is_err() {
                            CustomField::Lobby
                        } else {
                            CustomField::Registry
                        }
                    });
                    entry.error = Some((error.key(), field));
                }
                Ok(profile) if profile == *connection.next() => {
                    entry.notice = Some(if connection.pending.is_some() {
                        "connection.notice.saved"
                    } else {
                        "connection.notice.current"
                    });
                }
                Ok(profile) if profile == connection.profile => save(entry, connection, profile),
                Ok(profile) => entry.confirming = Some(profile),
            }
        }
        PhoneAction::Confirm => {
            if let Some(profile) = entry.confirming.take() {
                save(entry, connection, profile);
            }
        }
        PhoneAction::Back => entry.confirming = None,
        PhoneAction::Restart if connection.pending.is_some() && crate::platform::CAN_RELAUNCH => {
            match crate::platform::relaunch() {
                Ok(()) => return Some(AppExit::Success),
                Err(_) => entry.error = Some(("connection.error.restart", None)),
            }
        }
        _ => {}
    }
    None
}

/// Saves `profile` for the next start; the running profile cancels a saved switch.
fn save(entry: &mut ServerEntry, connection: &mut ActiveConnection, profile: ConnectionProfile) {
    let cancels = profile == connection.profile;
    match connection.choose(profile) {
        Ok(()) => {
            entry.notice = Some(if cancels {
                "connection.notice.kept"
            } else {
                "connection.notice.saved"
            });
        }
        Err(_) => entry.error = Some(("connection.error.save", None)),
    }
}

/// The frontmost editor consumes keyboard/gamepad back before the pause menu:
/// it leaves the confirmation step first, then closes.
pub(crate) fn close_server_entry_on_back(
    mut back: crate::ui::BackInput,
    mut entry: ResMut<ServerEntry>,
) {
    if entry.open && back.just_pressed() {
        if entry.confirming.is_some() {
            entry.confirming = None;
        } else {
            entry.open = false;
        }
        back.consume();
    }
}

pub(crate) fn address_keyboard(
    mut entry: ResMut<ServerEntry>,
    mut input: MessageReader<KeyboardInput>,
    mut ime: MessageReader<Ime>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut owned_ime: Local<bool>,
) {
    // A closed connection panel must not disable another desktop field's IME.
    if (entry.open || *owned_ime)
        && let Ok(mut window) = windows.single_mut()
    {
        let enabled = entry.open && entry.keyboard;
        if window.ime_enabled != enabled {
            window.ime_enabled = enabled;
        }
    }
    *owned_ime = entry.open;
    for event in ime.read() {
        if entry.editing()
            && let Ime::Commit { value, .. } = event
        {
            entry.type_text(value);
        }
    }
    for event in input.read() {
        if !entry.editing() || !event.state.is_pressed() {
            continue;
        }
        match &event.logical_key {
            Key::Backspace => entry.delete(),
            Key::Tab => {
                entry.field = match entry.field {
                    CustomField::Lobby => CustomField::Registry,
                    CustomField::Registry => CustomField::Lobby,
                };
            }
            Key::Escape | Key::Enter => {}
            _ => {
                let text = event.text.as_deref().or_else(|| match &event.logical_key {
                    Key::Character(text) => Some(text.as_str()),
                    _ => None,
                });
                if let Some(text) = text {
                    entry.type_text(text);
                }
            }
        }
    }
}

fn sync_phone_ui(
    mobile: Res<MobileControls>,
    entry: Res<ServerEntry>,
    mut overlay: Query<&mut Node, With<ServerEntryRoot>>,
    mut values: Query<(&ConnectionFieldValue, &mut Text)>,
) {
    for mut node in &mut overlay {
        let display = if entry.open && (!mobile.enabled || mobile.landscape) {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (ConnectionFieldValue(field), mut text) in &mut values {
        let value = match field {
            CustomField::Lobby => &entry.lobby,
            CustomField::Registry => &entry.registry,
        };
        if text.0 != *value {
            text.0.clone_from(value);
        }
    }
}

/// What the connection panel shows; it is rebuilt when this changes (typed
/// text is written in place by [`sync_phone_ui`]).
#[derive(Clone, Debug, PartialEq)]
struct PanelView {
    choice: ProfileId,
    choices: &'static [ProfileId],
    field: CustomField,
    confirming: Option<ConnectionProfile>,
    error: Option<(&'static str, Option<CustomField>)>,
    notice: Option<&'static str>,
    running: ConnectionProfile,
    next: ConnectionProfile,
    /// The built-in profile the panel describes; none for custom.
    shown: Option<ConnectionProfile>,
    /// Desktop with a saved switch: offer to restart now.
    restart: bool,
    /// Phone on the custom profile: the numeric keypad.
    keypad: bool,
    form: Form,
    locale: u32,
}

fn panel_view(
    entry: &ServerEntry,
    connection: &ActiveConnection,
    phone: bool,
    locale: u32,
) -> PanelView {
    let choice = entry.choice.unwrap_or(connection.next().id);
    PanelView {
        choice,
        choices: connection.choices(),
        field: entry.field,
        confirming: entry.confirming.clone(),
        error: entry.error,
        notice: entry.notice,
        running: connection.profile.clone(),
        next: connection.next().clone(),
        shown: if choice == ProfileId::Custom {
            None
        } else {
            connection
                .candidate(choice, &CustomEndpoints::default())
                .ok()
        },
        restart: connection.pending.is_some() && crate::platform::CAN_RELAUNCH,
        keypad: phone && choice == ProfileId::Custom,
        form: Form::of(phone),
        locale,
    }
}

/// Spawns the panel when it opens and rebuilds it when what it shows changes.
fn refresh_connection_panel(
    mut commands: Commands,
    entry: Res<ServerEntry>,
    connection: Option<Res<ActiveConnection>>,
    mobile: Res<MobileControls>,
    locale: Option<Res<crate::i18n::Locale>>,
    roots: Query<Entity, With<ServerEntryRoot>>,
    mut shown: Local<Option<PanelView>>,
) {
    let Ok(root) = roots.single() else {
        return;
    };
    let generation = locale.as_deref().map_or(0, crate::i18n::Locale::generation);
    let view = connection
        .as_deref()
        .filter(|_| entry.open)
        .map(|connection| panel_view(&entry, connection, mobile.enabled, generation));
    if *shown == view {
        return;
    }
    // Only a fresh open plays the kit's open animation.
    let animate = shown.is_none();
    commands.entity(root).despawn_related::<Children>();
    if let Some(view) = &view {
        commands
            .entity(root)
            .with_children(|root| spawn_connection_panel(root, view, animate));
    }
    *shown = view;
}

/// A caption line in `ink`.
fn caption<L: UiLabel>(text: L, ink: Color) -> impl Bundle {
    (
        text.into_text(),
        ui::styled_text(TextStyle::keep_case(TextRole::Caption)),
        TextColor(ink),
    )
}

fn profile_name(profile: &ConnectionProfile) -> &'static str {
    tr(profile.id.label_key())
}

/// The connection panel, a kit modal over its scrim: the profiles this build
/// offers, what the shown one points at (or the custom fields), and the
/// use → confirm → saved steps.
fn spawn_connection_panel(root: &mut ChildSpawnerCommands, view: &PanelView, animate: bool) {
    let panel = surfaces::modal(
        root,
        Localized::new("connection.title"),
        PhoneAction::Close,
        view.form,
        "ServerEntry",
    );
    let mut commands = root.commands();
    if !animate {
        commands.entity(panel).insert((
            surfaces::PanelOpen { elapsed: f32::MAX },
            UiTransform::IDENTITY,
        ));
    }
    commands.entity(panel).with_children(|panel| {
        panel
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(space::S12),
                    max_height: Val::Vh(68.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                ScrollArea::menu(48.0),
                Name::new("ConnectionBody"),
            ))
            .with_children(|body| {
                body.spawn(caption(
                    Localized::new("connection.hint"),
                    color::TEXT_SECONDARY,
                ));
                body.spawn((
                    caption(
                        Localized::with_args(
                            "connection.running",
                            [
                                ("profile", &profile_name(&view.running)),
                                ("lobby", &view.running.lobby),
                            ],
                        ),
                        color::TEXT_PRIMARY,
                    ),
                    Name::new("ConnectionRunning"),
                ));
                if view.next != view.running {
                    body.spawn((
                        caption(
                            Localized::with_args(
                                "connection.pending",
                                [("profile", &profile_name(&view.next))],
                            ),
                            color::TEXT_GOLD,
                        ),
                        Name::new("ConnectionPending"),
                    ));
                }
                body.spawn((
                    Node {
                        column_gap: Val::Px(space::S8),
                        row_gap: Val::Px(space::S8),
                        flex_wrap: FlexWrap::Wrap,
                        ..default()
                    },
                    Name::new("ConnectionProfiles"),
                ))
                .with_children(|row| {
                    for id in view.choices {
                        kit::screen_tile(
                            row,
                            Localized::new(id.label_key()),
                            *id == view.choice,
                            PhoneAction::Profile(*id),
                            id.test_id(),
                        );
                    }
                });
                match &view.shown {
                    Some(profile) => spawn_details(body, profile),
                    None => spawn_custom_fields(body, view),
                }
                if let Some((key, _)) = view.error {
                    body.spawn((
                        caption(Localized::new(key), color::TEXT_DANGER),
                        Name::new("ConnectionError"),
                    ));
                }
                if let Some(key) = view.notice {
                    body.spawn((
                        caption(
                            Localized::with_args(key, [("profile", &profile_name(&view.next))]),
                            color::TEXT_GOLD,
                        ),
                        Name::new("ConnectionNotice"),
                    ));
                    if view.next != view.running && !view.restart {
                        body.spawn(caption(
                            Localized::new("connection.notice.reopen"),
                            color::TEXT_SECONDARY,
                        ));
                    }
                }
                spawn_actions(body, view);
            });
    });
}

/// Where a built-in profile points: lobby, registry, market, Studio, passport.
fn spawn_details(body: &mut ChildSpawnerCommands, profile: &ConnectionProfile) {
    for (key, value) in detail_rows(profile, crate::account_region::features().ekza) {
        body.spawn(caption(
            Localized::with_args(key, [("value", &value)]),
            color::TEXT_SECONDARY,
        ));
    }
}

/// The detail lines (dictionary key, value) of `profile`; a build without
/// Ekza has only its lobby to show.
fn detail_rows(profile: &ConnectionProfile, ekza: bool) -> Vec<(&'static str, String)> {
    let mut rows = vec![("connection.detail.lobby", profile.lobby.clone())];
    if !ekza {
        return rows;
    }
    let passport = if profile.passport_closed() {
        tr("connection.passport.closed").to_owned()
    } else {
        profile.passport.clone()
    };
    rows.extend([
        ("connection.detail.registry", profile.registry.clone()),
        ("connection.detail.market", profile.market.clone()),
        ("connection.detail.studio", profile.studio.clone()),
        ("connection.detail.passport", passport),
    ]);
    rows
}

/// The custom lobby and registry fields (kit text inputs; the selected one is
/// typed into), and on a phone the numeric keypad.
fn spawn_custom_fields(body: &mut ChildSpawnerCommands, view: &PanelView) {
    for (field, label, placeholder, id) in [
        (
            CustomField::Lobby,
            "connection.custom.lobby",
            "connection.custom.lobby_hint",
            "ConnectionLobbyField",
        ),
        (
            CustomField::Registry,
            "connection.custom.registry",
            "connection.custom.registry_hint",
            "ConnectionRegistryField",
        ),
    ] {
        body.spawn(caption(Localized::new(label), color::TEXT_SECONDARY));
        let input = controls::text_input(
            body,
            Localized::new(placeholder),
            None,
            ConnectionFieldValue(field),
            PhoneAction::Field(field),
            id,
        );
        let error = view.error.is_some_and(|(_, at)| at == Some(field));
        body.commands().entity(input).insert((
            ButtonStyle {
                kind: ButtonKind::Tile,
                selected: view.field == field,
            },
            controls::InputError(error),
        ));
    }
    body.spawn(caption(
        Localized::new("connection.custom.rest"),
        color::TEXT_SECONDARY,
    ));
    if !view.keypad {
        return;
    }
    // A numeric keypad also works when an Android IME does not deliver
    // composed text to NativeActivity. Host names use the normal keyboard.
    body.spawn((
        Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(space::S4),
            row_gap: Val::Px(space::S4),
            ..default()
        },
        Name::new("ServerKeypad"),
    ))
    .with_children(|keys| {
        for key in "1234567890.:".chars() {
            key_button(
                keys,
                key.to_string(),
                PhoneAction::Key(key),
                format!("ServerKey-{key}"),
            );
        }
        key_button(
            keys,
            Localized::new("connection.key.delete"),
            PhoneAction::Backspace,
            "ServerBackspace".to_owned(),
        );
        key_button(
            keys,
            Localized::new("connection.key.keyboard"),
            PhoneAction::Keyboard,
            "ServerKeyboardButton".to_owned(),
        );
    });
}

/// One keypad key: a kit tile at the touch minimum.
fn key_button(
    parent: &mut ChildSpawnerCommands,
    label: impl UiLabel,
    action: PhoneAction,
    id: String,
) {
    kit::spawn_button(
        parent,
        Node {
            min_width: Val::Px(metric::TOUCH_MIN),
            height: Val::Px(metric::TOUCH_MIN),
            padding: UiRect::horizontal(Val::Px(space::S8)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(border::HAIRLINE)),
            border_radius: BorderRadius::all(Val::Px(radius::MD)),
            ..default()
        },
        label,
        TextStyle::keep_case(TextRole::Label),
        ButtonKind::Tile,
        None,
        action,
        TestId::new(id),
        (),
    );
}

/// Use (or, in the confirmation step, switch / back) and, on desktop with a
/// saved switch, restart now.
fn spawn_actions(body: &mut ChildSpawnerCommands, view: &PanelView) {
    if let Some(target) = &view.confirming {
        body.spawn((
            caption(
                Localized::with_args(
                    "connection.confirm",
                    [("profile", &profile_name(target)), ("lobby", &target.lobby)],
                ),
                color::TEXT_PRIMARY,
            ),
            Name::new("ConnectionConfirmText"),
        ));
    }
    body.spawn(Node {
        column_gap: Val::Px(space::S8),
        row_gap: Val::Px(space::S8),
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        if view.confirming.is_some() {
            kit::screen_button(
                row,
                Localized::new("connection.switch"),
                ButtonKind::Primary,
                PhoneAction::Confirm,
                "ConnectionConfirm",
            );
            kit::screen_button(
                row,
                Localized::new("connection.back"),
                ButtonKind::Secondary,
                PhoneAction::Back,
                "ConnectionBack",
            );
            return;
        }
        kit::screen_button(
            row,
            Localized::with_args(
                "connection.use",
                [("profile", &tr(view.choice.label_key()))],
            ),
            ButtonKind::Primary,
            PhoneAction::Use,
            "ConnectionUse",
        );
        if view.restart {
            kit::screen_button(
                row,
                Localized::new("connection.restart"),
                ButtonKind::Secondary,
                PhoneAction::Restart,
                "ConnectionRestart",
            );
        }
    });
}

#[derive(Component)]
struct PhoneFontSize(f32);

/// Opt in at the node's spawn site. Screen-owned pickers and unmarked
/// controls never inherit geometry through a test ID or a debug name.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PhoneLayout {
    HelpBody,
    ShopPanel,
    ShopCards,
    ShopEquipment,
    ShopFooter,
    ShopClose,
    ShopBuy,
    ShopSummary,
    PausePanel,
    Result,
    Connection,
    Retry,
}

impl PhoneLayout {
    fn text_family(self) -> Option<PhoneText> {
        match self {
            Self::ShopBuy => Some(PhoneText::ShopCard),
            Self::ShopPanel => Some(PhoneText::Shop),
            Self::ShopSummary => Some(PhoneText::ShopSummary),
            Self::PausePanel => Some(PhoneText::Pause),
            Self::Result => Some(PhoneText::Result),
            _ => None,
        }
    }
}

fn absolute(node: &mut Node, left: f32, top: f32, width: f32, height: Option<f32>) {
    node.position_type = PositionType::Absolute;
    node.left = Val::Px(left);
    node.top = Val::Px(top);
    node.right = Val::Auto;
    node.bottom = Val::Auto;
    node.width = Val::Px(width);
    node.max_width = Val::Px(width);
    if let Some(height) = height {
        node.height = Val::Px(height);
    }
}

fn adapt_phone_layout(
    mut commands: Commands,
    mobile: Res<MobileControls>,
    mut nodes: Query<(Entity, Ref<PhoneLayout>, &mut Node, Has<ScrollArea>)>,
    mut fonts: Query<
        (
            Entity,
            &mut TextFont,
            Option<&PhoneFontSize>,
            Option<Ref<ChildOf>>,
        ),
        Without<TextStyle>,
    >,
    parents: Query<&ChildOf>,
    roles: Query<&PhoneLayout>,
    mut previous: Local<Option<crate::ui::viewport::Viewport>>,
) {
    if !mobile.enabled || !mobile.landscape {
        *previous = None;
        return;
    }
    // HUD and phone overlays use unscaled window units.
    let metrics = crate::ui::viewport::Viewport {
        size: mobile.viewport,
        safe: mobile.safe,
    };
    let resized = *previous != Some(metrics);
    let left = metrics.safe.left;
    let top = metrics.safe.top;
    let bottom = metrics.safe.bottom;
    let Vec2 {
        x: width,
        y: height,
    } = metrics.available();
    for (entity, role, mut node, scroll) in &mut nodes {
        if !resized && !role.is_changed() && !node.is_changed() {
            continue;
        }
        match *role {
            PhoneLayout::HelpBody => {
                // The fixed 44 px dismiss row stays above the scrolling cards.
                node.max_height = Val::Px((height - 82.0).max(120.0));
                node.min_height = Val::Px(0.0);
                node.flex_shrink = 1.0;
                node.overflow = Overflow::scroll_y();
                if !scroll {
                    commands.entity(entity).insert(ScrollArea::phone_panel());
                }
            }
            PhoneLayout::ShopPanel => {
                // Center inside the asymmetric safe area while the backdrop
                // continues to cover the entire viewport.
                node.top = Val::Px((top - bottom) * 0.5);
                node.width = Val::Px(width);
                node.max_width = Val::Px(width);
                node.max_height = Val::Px(height);
                node.padding = UiRect::all(Val::Px(8.0));
                node.row_gap = Val::Px(3.0);
            }
            PhoneLayout::ShopCards => {
                node.max_height = Val::Px((height - 70.).max(90.));
                node.min_height = Val::Px(0.0);
                node.flex_shrink = 1.0;
                node.column_gap = Val::Px(6.0);
                node.row_gap = Val::Px(4.0);
                node.overflow = Overflow::scroll_y();
                if !scroll {
                    commands.entity(entity).insert(ScrollArea::phone_panel());
                }
            }
            PhoneLayout::ShopEquipment => {
                node.padding = UiRect::all(Val::Px(7.));
                node.row_gap = Val::Px(7.);
                node.width = Val::Px((width * 0.28).clamp(167., 260.));
            }
            PhoneLayout::ShopFooter => node.display = Display::None,
            PhoneLayout::ShopClose => {
                node.min_height = Val::Px(metric::TOUCH_MIN);
                node.padding = UiRect::axes(Val::Px(10.0), Val::Px(5.0));
            }
            PhoneLayout::Result => {
                node.width = Val::Px(width.min(metric::PHONE_RESULT_W));
                node.max_width = Val::Px(width);
                node.padding = UiRect::all(Val::Px(16.0));
            }
            PhoneLayout::Connection => {
                let class_width = metric::phone_class_column(width);
                let grid_width = (width - class_width - 20.).max(0.);
                absolute(
                    &mut node,
                    left + class_width + 20.0,
                    top + 53.0,
                    grid_width.min(400.0),
                    None,
                );
                node.padding = UiRect::all(Val::Px(8.0));
            }
            PhoneLayout::Retry => node.height = Val::Px(metric::TOUCH_MIN),
            // Text scopes only. Pause owns its full panel layout.
            PhoneLayout::ShopSummary | PhoneLayout::PausePanel => {}
            PhoneLayout::ShopBuy => {
                let (card_width, card_height) = metric::phone_shop_card(width);
                node.width = Val::Percent(card_width);
                // The price, upgrade credit and reason can wrap independently.
                // Let the taller card set the row height before scrolling.
                node.height = Val::Auto;
                node.min_height = Val::Px(card_height);
                node.padding = UiRect::all(Val::Px(if width < 650.0 { 6.0 } else { 7.0 }));
                node.row_gap = Val::Px(if width < 650.0 { 2.0 } else { 3.0 });
            }
        }
    }

    // Only unstyled labels need the legacy size policy. Resolve the nearest
    // typed scope on insertion, reparenting, font changes or a new viewport.
    for (entity, mut font, base, parent) in &mut fonts {
        if !resized && !font.is_changed() && !parent.is_some_and(|p| p.is_changed()) {
            continue;
        }
        let family = std::iter::once(entity)
            .chain(parents.iter_ancestors(entity))
            .find_map(|id| roles.get(id).ok()?.text_family());
        let Some(family) = family else {
            if let Some(base) = base {
                font.font_size = base.0.into();
                commands.entity(entity).remove::<PhoneFontSize>();
            }
            continue;
        };
        let bevy::text::FontSize::Px(size) = font.font_size else {
            continue;
        };
        let original = base.map_or(size, |base| base.0);
        if base.is_none() {
            commands.entity(entity).insert(PhoneFontSize(original));
        }
        let wanted = metric::phone_font(family, original, width);
        if size != wanted {
            font.font_size = wanted.into();
        }
    }
    *previous = Some(metrics);
}

#[cfg(test)]
pub(crate) fn add_pause_layout_test_systems(app: &mut App) {
    app.add_systems(
        PostUpdate,
        adapt_phone_layout.before(bevy::ui::UiSystems::Layout),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{UiAction, test_id::NodeKey};
    use bevy::input::touch::{TouchInput, TouchPhase};

    fn scratch_selection(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let directory = std::env::temp_dir().join(format!(
            "omoba-connection-panel-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        directory.join(crate::connection_profile::SELECTION_FILE)
    }

    #[test]
    fn connection_details_name_ekza_endpoints_only_in_an_ekza_build() {
        use shared::market::Market;
        let profile =
            crate::connection_profile::ActiveConnection::for_contour(Some("dev"), None).profile;
        let keys = |market: Market| -> Vec<&str> {
            detail_rows(&profile, market.default_features().ekza)
                .into_iter()
                .map(|(key, _)| key)
                .collect()
        };
        assert_eq!(
            keys(Market::Global),
            [
                "connection.detail.lobby",
                "connection.detail.registry",
                "connection.detail.market",
                "connection.detail.studio",
                "connection.detail.passport"
            ]
        );
        for market in [Market::Ru, Market::Cn] {
            assert_eq!(keys(market), ["connection.detail.lobby"]);
        }
    }

    fn press(app: &mut App, action: PhoneAction) {
        app.world_mut().write_message(Activated {
            action,
            source: Entity::PLACEHOLDER,
        });
        app.update();
    }

    fn actions_app(connection: ActiveConnection) -> App {
        let mut app = App::new();
        app.init_resource::<MobileControls>()
            .insert_resource(connection)
            .init_resource::<ClientSession>()
            .init_resource::<ServerEntry>()
            .init_resource::<crate::pause_menu::PauseMenuState>()
            .init_resource::<crate::help_overlay::HelpOverlayVisible>()
            .add_message::<Activated<PhoneAction>>()
            .add_message::<crate::net::SessionUiCommand>()
            .add_message::<AppExit>()
            .add_systems(Update, phone_menu_actions);
        app
    }

    /// The panel saves a profile for the next start: it never reconnects this
    /// process, refuses production, and choosing the running profile cancels.
    #[test]
    fn obsolete_server_actions_never_change_the_account_route_or_create_a_config() {
        for contour in [None, Some("dev")] {
            let path = scratch_selection("no-player-config");
            let original = ActiveConnection::for_contour(contour, Some(path.clone()));
            let mut app = actions_app(original.clone());
            for action in [
                PhoneAction::Profile(ProfileId::Local),
                PhoneAction::Use,
                PhoneAction::Confirm,
            ] {
                press(&mut app, action);
            }
            assert!(!app.world().resource::<ServerEntry>().open);
            assert_eq!(
                app.world().resource::<ActiveConnection>().profile,
                original.profile
            );
            assert!(!path.exists());
            assert!(
                app.world()
                    .resource::<Messages<crate::net::SessionUiCommand>>()
                    .is_empty()
            );
            std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn production_builds_never_open_the_panel() {
        let mut entry = ServerEntry::default();
        open_connection_panel(
            &mut entry,
            &ClientSession::default(),
            Some(&ActiveConnection::for_contour(None, None)),
        );
        assert!(!entry.open);
        entry.open_for(
            &ClientSession::default(),
            &ActiveConnection::for_contour(None, None),
        );
        assert!(!entry.open);
    }

    /// Every server or connection control a build might show, by name.
    fn connection_ui(app: &mut App) -> Vec<String> {
        let mut names: Vec<String> = app
            .world_mut()
            .query::<NodeKey>()
            .iter(app.world())
            .map(|key| key.as_str().to_owned())
            .filter(|name| {
                name.starts_with("Server")
                    || name.starts_with("Connection")
                    || name.contains("ServerButton")
                    || name.contains("Preset")
            })
            .collect();
        names.sort();
        names
    }

    fn phone_ui_app(phone: bool, connection: ActiveConnection) -> App {
        let mut app = App::new();
        let mut mobile = MobileControls::default();
        mobile.enabled = phone;
        mobile.landscape = true;
        mobile.viewport = Vec2::new(844.0, 390.0);
        app.insert_resource(mobile)
            .insert_resource(connection)
            .init_resource::<ClientSession>()
            .init_resource::<ServerEntry>()
            .add_systems(Startup, setup_phone_ui)
            .add_systems(Update, (sync_phone_ui, refresh_connection_panel).chain());
        app
    }

    #[test]
    fn production_builds_spawn_no_server_or_connection_ui_on_desktop_or_phone() {
        for phone in [false, true] {
            let mut app = phone_ui_app(phone, ActiveConnection::for_contour(None, None));
            app.update();
            app.world_mut().resource_mut::<ServerEntry>().open = true;
            app.update();
            assert_eq!(
                connection_ui(&mut app),
                Vec::<String>::new(),
                "phone {phone}"
            );
            assert!(
                !app.world_mut()
                    .query::<&ModalRoot>()
                    .iter(app.world())
                    .any(|root| root.0 == ModalId::ServerEntry)
            );
            assert!(
                app.world_mut()
                    .query::<&UiAction<PhoneAction>>()
                    .iter(app.world())
                    .next()
                    .is_none()
            );
        }
    }

    #[test]
    fn no_player_build_exposes_raw_server_configuration_even_for_forced_open_state() {
        for contour in [None, Some("dev")] {
            for phone in [false, true] {
                let connection = ActiveConnection::for_contour(contour, None);
                let mut app = phone_ui_app(phone, connection.clone());
                app.update();
                app.world_mut()
                    .resource_mut::<ServerEntry>()
                    .open_for(&ClientSession::default(), &connection);
                app.update();
                assert!(connection_ui(&mut app).is_empty());
            }
        }
    }

    #[test]
    fn obsolete_custom_server_preferences_cannot_restore_a_configuration_panel() {
        let path = scratch_selection("obsolete-switch");
        let mut connection = ActiveConnection::for_contour(Some("dev"), Some(path.clone()));
        connection
            .choose(
                connection
                    .candidate(ProfileId::Local, &Default::default())
                    .unwrap(),
            )
            .unwrap();
        let mut app = phone_ui_app(false, connection.clone());
        app.update();
        app.world_mut()
            .resource_mut::<ServerEntry>()
            .open_for(&ClientSession::default(), &connection);
        app.update();
        assert!(connection_ui(&mut app).is_empty());
        assert!(!app.world().resource::<ServerEntry>().open);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    /// A gamepad back over the server entry closes the entry only; the pause
    /// menu under it stays open until the next back.
    #[test]
    fn escape_closes_only_the_frontmost_server_editor() {
        for pause_open in [false, true] {
            let mut app = App::new();
            app.init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<ServerEntry>()
                .init_resource::<crate::pause_menu::PauseMenuState>()
                .add_systems(
                    Update,
                    (
                        close_server_entry_on_back,
                        crate::pause_menu::toggle_pause_menu,
                    )
                        .chain(),
                );
            app.world_mut()
                .resource_mut::<crate::pause_menu::PauseMenuState>()
                .open = pause_open;
            app.world_mut().resource_mut::<ServerEntry>().open = true;
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::Escape);
            app.update();
            assert!(!app.world().resource::<ServerEntry>().open);
            assert_eq!(
                app.world()
                    .resource::<crate::pause_menu::PauseMenuState>()
                    .open,
                pause_open
            );
            assert!(
                !app.world()
                    .resource::<ButtonInput<KeyCode>>()
                    .just_pressed(KeyCode::Escape)
            );
        }
    }

    #[test]
    fn pad_back_closes_the_server_entry_before_the_pause_menu_under_it() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<crate::ui::BackPress>()
            .init_resource::<ServerEntry>()
            .init_resource::<crate::pause_menu::PauseMenuState>()
            .add_systems(
                Update,
                (
                    close_server_entry_on_back,
                    crate::pause_menu::toggle_pause_menu,
                )
                    .chain(),
            );
        app.world_mut()
            .resource_mut::<crate::pause_menu::PauseMenuState>()
            .open = true;
        app.world_mut().resource_mut::<ServerEntry>().open = true;
        let pad_back = |app: &mut App| {
            app.world_mut()
                .resource_mut::<crate::ui::BackPress>()
                .press();
            app.update();
        };
        pad_back(&mut app);
        assert!(!app.world().resource::<ServerEntry>().open);
        assert!(
            app.world()
                .resource::<crate::pause_menu::PauseMenuState>()
                .open
        );
        pad_back(&mut app);
        assert!(
            !app.world()
                .resource::<crate::pause_menu::PauseMenuState>()
                .open
        );
    }

    /// The phone panels (help, shop, pause sections, career body) scroll
    /// through `ui::scroll` with the `mobile_ui` feel: window pixels, the
    /// first finger owns the drag, a short tap does not scroll.
    #[test]
    fn touch_scroll_uses_window_pixels_and_owns_drag_through_release() {
        for (dpi, ui_scale) in [(1.0, 1.0), (2.0, 1.0), (2.0, 0.75)] {
            let mut app = App::new();
            let mut mobile = MobileControls::default();
            mobile.enabled = true;
            mobile.focused = true;
            mobile.landscape = true;
            app.insert_resource(mobile)
                .add_message::<TouchInput>()
                .add_systems(Update, crate::ui::scroll::scroll_areas);
            let mut window = Window::default();
            window.resolution.set_scale_factor_override(Some(dpi));
            let window = app.world_mut().spawn((window, PrimaryWindow)).id();
            let combined = dpi * ui_scale;
            let panel = app
                .world_mut()
                .spawn((
                    ScrollArea::phone_panel(),
                    Name::new("HelpBody"),
                    ComputedNode {
                        size: Vec2::new(400.0, 200.0) * combined,
                        content_size: Vec2::new(400.0, 800.0) * combined,
                        inverse_scale_factor: 1.0 / combined,
                        ..default()
                    },
                    UiGlobalTransform::from(bevy::math::Affine2::from_translation(
                        Vec2::new(500.0, 400.0) * dpi,
                    )),
                ))
                .id();
            let event = |id, phase, position| TouchInput {
                id,
                phase,
                position,
                window,
                force: None,
            };
            // Batched events are normal on a busy mobile frame. An unrelated
            // second finger cannot steal this panel's captured pointer.
            for e in [
                event(1, TouchPhase::Started, Vec2::new(500.0, 440.0)),
                event(2, TouchPhase::Moved, Vec2::new(500.0, 200.0)),
                event(1, TouchPhase::Moved, Vec2::new(500.0, 340.0)),
                event(1, TouchPhase::Ended, Vec2::new(500.0, 340.0)),
            ] {
                app.world_mut().write_message(e);
            }
            app.update();
            assert!(
                (app.world().get::<ScrollPosition>(panel).unwrap().y - 100.0 / ui_scale).abs()
                    < 0.01
            );
            // Short taps don't scroll.
            app.world_mut()
                .write_message(event(3, TouchPhase::Started, Vec2::new(500.0, 400.0)));
            app.world_mut()
                .write_message(event(3, TouchPhase::Ended, Vec2::new(500.0, 397.0)));
            app.update();
            assert!(
                (app.world().get::<ScrollPosition>(panel).unwrap().y - 100.0 / ui_scale).abs()
                    < 0.01
            );
            // A hidden panel cannot take or keep a drag.
            app.world_mut()
                .entity_mut(panel)
                .insert(InheritedVisibility::HIDDEN);
            for e in [
                event(4, TouchPhase::Started, Vec2::new(500.0, 440.0)),
                event(4, TouchPhase::Moved, Vec2::new(500.0, 340.0)),
            ] {
                app.world_mut().write_message(e);
            }
            app.update();
            assert!(
                (app.world().get::<ScrollPosition>(panel).unwrap().y - 100.0 / ui_scale).abs()
                    < 0.01
            );
        }
    }

    #[test]
    fn only_opted_in_help_and_shop_panels_become_phone_scroll_areas() {
        let mut app = App::new();
        let mut mobile = MobileControls::default();
        mobile.enabled = true;
        mobile.landscape = true;
        mobile.viewport = Vec2::new(844.0, 390.0);
        app.insert_resource(mobile)
            .insert_resource(ActiveConnection::for_contour(Some("dev"), None))
            .init_resource::<ClientSession>()
            .add_systems(Startup, setup_phone_ui)
            .add_systems(PostUpdate, adapt_phone_layout);
        for (role, name) in [
            (PhoneLayout::HelpBody, "guide"),
            (PhoneLayout::ShopCards, "items"),
        ] {
            app.world_mut()
                .spawn((Node::default(), role, Name::new(name)));
        }
        // A matching name on a different screen is not an opt-in.
        app.world_mut()
            .spawn((Node::default(), Name::new("ShopCards")));
        app.update();
        app.update();
        let mut areas = app.world_mut().query::<(&Name, &ScrollArea)>();
        let mut found: Vec<_> = areas
            .iter(app.world())
            .map(|(name, area)| {
                assert_eq!(*area, ScrollArea::phone_panel());
                name.as_str().to_owned()
            })
            .collect();
        found.sort();
        assert_eq!(found, ["guide", "items"]);
        let mut roots = app.world_mut().query::<(&Name, &ModalRoot)>();
        assert!(!roots.iter(app.world()).any(
            |(name, root)| name.as_str() == "ServerEntryRoot" && root.0 == ModalId::ServerEntry
        ));
    }

    #[test]
    fn closed_server_editor_does_not_change_another_fields_ime() {
        let mut app = App::new();
        app.init_resource::<ServerEntry>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_systems(Update, address_keyboard);
        let window = app
            .world_mut()
            .spawn((
                Window {
                    ime_enabled: true,
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        app.update();
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
    }

    #[test]
    fn typed_phone_geometry_and_fonts_update_only_when_needed() {
        let mut app = App::new();
        let mut mobile = MobileControls::default();
        mobile.enabled = true;
        mobile.viewport = Vec2::new(791., 360.);
        app.insert_resource(mobile)
            .init_resource::<ClientSession>()
            .add_systems(PostUpdate, adapt_phone_layout);
        let shop = app
            .world_mut()
            .spawn((Node::default(), PhoneLayout::ShopPanel))
            .id();
        let tile = app
            .world_mut()
            .spawn((Node::default(), PhoneLayout::ShopBuy, ChildOf(shop)))
            .id();
        let title = app
            .world_mut()
            .spawn((Text::new("Item"), ui::text(20.), ChildOf(tile)))
            .id();
        let unrelated = app
            .world_mut()
            .spawn((Node::default(), TestId::new("ShopBuy-test")))
            .id();
        app.update();
        let node = |app: &App, id| app.world().get::<Node>(id).unwrap().width;
        let font = |app: &App| app.world().get::<TextFont>(title).unwrap().font_size;
        assert_eq!(node(&app, tile), Val::Percent(48.));
        assert_eq!(node(&app, unrelated), Val::Auto);
        assert_eq!(font(&app), 18.0.into());
        let before = app
            .world()
            .entity(tile)
            .get_ref::<Node>()
            .unwrap()
            .last_changed();
        app.update();
        assert_eq!(
            before,
            app.world()
                .entity(tile)
                .get_ref::<Node>()
                .unwrap()
                .last_changed()
        );
        app.world_mut().resource_mut::<MobileControls>().viewport.x = 565.;
        app.update();
        assert_eq!(node(&app, tile), Val::Percent(100.));
        assert_eq!(font(&app), 15.0.into());
        app.world_mut().entity_mut(title).insert(ChildOf(shop));
        app.update();
        assert_eq!(font(&app), 18.0.into());
        app.world_mut().entity_mut(title).insert(ChildOf(unrelated));
        app.update();
        assert_eq!(font(&app), 20.0.into());
    }

    #[test]
    fn screen_owned_headers_create_no_hidden_duplicate_controls() {
        let mut app = phone_ui_app(true, ActiveConnection::for_contour(None, None));
        app.update();
        assert!(
            app.world_mut()
                .query::<&UiAction<PhoneAction>>()
                .iter(app.world())
                .next()
                .is_none()
        );
    }

    #[test]
    fn phone_copy_follows_the_language_and_leaves_other_modules_text_alone() {
        if crate::i18n::testing::isolated(
            "mobile_ui::tests::phone_copy_follows_the_language_and_leaves_other_modules_text_alone",
        ) {
            return;
        }
        use crate::i18n::{I18nPlugin, Locale, LocaleId, Localized};
        let mut app = App::new();
        let mut mobile = MobileControls::default();
        mobile.enabled = true;
        mobile.landscape = true;
        mobile.viewport = Vec2::new(844.0, 390.0);
        app.add_plugins(I18nPlugin::default())
            .insert_resource(mobile)
            .init_resource::<ClientSession>()
            .init_resource::<ServerEntry>()
            .add_systems(Startup, setup_phone_ui)
            .add_systems(Update, sync_phone_ui)
            .add_systems(PostUpdate, adapt_phone_layout);
        let world = app.world_mut();
        let dismiss = world
            .spawn((
                Localized::new("help.phone.dismiss").into_text(),
                Name::new("RenamedDismiss"),
            ))
            .id();
        let others: Vec<(Entity, &str)> = [
            ("ClassSelectTitle", "01  Class"),
            ("ShopSummary", "Gold 40 · click an item to buy"),
            ("MatchStatusText", "Select a foe · P shop · F1 help"),
            ("GameStateLabel", "Escape: settings or exit game."),
            ("ShopDescription-vitality_gem", "+120 maximum HP"),
        ]
        .into_iter()
        .map(|(name, text)| (world.spawn((Text::new(text), Name::new(name))).id(), text))
        .collect();
        let read =
            |app: &mut App, entity: Entity| app.world().get::<Text>(entity).unwrap().0.clone();
        app.update();
        assert_eq!(
            read(&mut app, dismiss),
            crate::i18n::tr("help.phone.dismiss")
        );
        let zh = LocaleId::parse("zh-Hans").unwrap();
        app.world_mut().resource_mut::<Locale>().set(zh);
        app.update();
        assert_eq!(read(&mut app, dismiss), "知道了，开始游戏");
        for (entity, text) in others {
            assert_eq!(read(&mut app, entity), text);
        }
    }

    #[test]
    fn custom_fields_keep_address_characters_within_the_limit() {
        let mut lobby = String::new();
        edit_field(CustomField::Lobby, &mut lobby, "192.168.1.20:4000\n\t/;💥");
        assert_eq!(lobby, "192.168.1.20:4000");
        assert!(crate::persistence::validate_game_server_addr(&lobby).is_some());
        lobby.clear();
        edit_field(CustomField::Lobby, &mut lobby, "beta-server.example:4000");
        assert!(crate::persistence::validate_game_server_addr(&lobby).is_some());
        lobby.clear();
        edit_field(CustomField::Lobby, &mut lobby, "[2001:db8::1]:4000");
        assert!(crate::persistence::validate_game_server_addr(&lobby).is_some());
        edit_field(CustomField::Lobby, &mut lobby, &"a".repeat(300));
        assert_eq!(lobby.chars().count(), MAX_FIELD_CHARS);
        let mut registry = String::new();
        edit_field(
            CustomField::Registry,
            &mut registry,
            "https://registry.lan.example:8443/ ?#",
        );
        assert_eq!(registry, "https://registry.lan.example:8443/");
    }
}
