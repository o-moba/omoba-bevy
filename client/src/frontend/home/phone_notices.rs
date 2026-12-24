//! Exercise the actual Home tree at the HTML canvas size. A banner moves
//! navigation from one column to two and must leave both rows usable.
use super::*;
use crate::{
    career::protection::ProtectPrompt,
    net::{directory::DirectoryNotice, recovery},
    ui::test_id::harness,
    update::ClientUpdate,
};
use bevy::{
    camera::{ComputedCameraValues, RenderTargetInfo},
    window::PrimaryWindow,
};

const VIEW: Vec2 = Vec2::new(791., 360.);

fn home() -> App {
    let mut session = ClientSession::default();
    session.set_state_for_test(ClientConnectionState::Connected);
    session.server_contract = Some(shared::compatibility::ReleaseContract::current());
    let update = ClientUpdate::for_test(Some("https://portal.example"), || Ok(vec![]));
    let mut app = super::tests::update_home(update, session);
    app.add_plugins((
        MinimalPlugins,
        bevy::asset::AssetPlugin::default(),
        bevy::image::ImagePlugin::default(),
        bevy::text::TextPlugin,
        bevy::transform::TransformPlugin,
        bevy::input::InputPlugin,
        bevy::ui::UiPlugin,
        bevy::camera::visibility::VisibilityPlugin,
        bevy::picking::PickingPlugin,
        bevy::picking::InteractionPlugin,
    ))
    .init_resource::<Assets<bevy::mesh::Mesh>>()
    .init_resource::<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>()
    .init_resource::<Assets<TextureAtlasLayout>>()
    .init_resource::<News>()
    .init_resource::<ModeMenu>()
    .insert_resource(crate::ui::UiPlatform(crate::platform::UiProfile::Mobile));
    app.world_mut().spawn((
        Window {
            resolution: (VIEW.x as u32, VIEW.y as u32).into(),
            ..default()
        },
        PrimaryWindow,
    ));
    app.world_mut().spawn((
        Camera2d,
        Camera {
            computed: ComputedCameraValues {
                target_info: Some(RenderTargetInfo {
                    physical_size: VIEW.as_uvec2(),
                    scale_factor: 1.,
                }),
                ..default()
            },
            ..default()
        },
    ));
    app.finish();
    app.cleanup();
    app
}

fn bounds(app: &mut App, key: &str) -> Rect {
    let world = app.world_mut();
    let entity = harness::find(world, key)
        .or_else(|| {
            world
                .query::<(Entity, &Name)>()
                .iter(world)
                .find(|(_, name)| name.as_str() == key)
                .map(|(e, _)| e)
        })
        .unwrap_or_else(|| panic!("missing {key}"));
    let node = world.get::<ComputedNode>(entity).unwrap();
    let pos = world.get::<UiGlobalTransform>(entity).unwrap();
    Rect::from_center_size(
        pos.translation,
        node.size() * pos.to_scale_angle_translation().0.abs(),
    )
}

fn check(app: &mut App, banner: Option<&str>, extra: &[&str]) {
    for _ in 0..4 {
        app.update();
    }
    let mut occupied = Vec::new();
    let nav = bounds(app, "HomeNavigation");
    let notice = banner.map(|key| (key, bounds(app, key)));
    if let Some((key, area)) = notice {
        assert!(
            area.max.y <= nav.min.y + 1.,
            "{key} {area:?} overlaps navigation {nav:?}"
        );
        assert!(
            bounds(app, "HomeRatingProfile").max.y <= area.min.y + 1.,
            "{key} overlaps profile"
        );
    }
    for id in [
        "HomeHeroes",
        "HomeCollection",
        "HomeHistory",
        "HomeParty",
        "HomeFavorite",
        "HomeEditFace",
        "HomeCustomizeCard",
        "HomeRatingProfile",
        "HomeAccount",
    ]
    .into_iter()
    .chain(extra.iter().copied())
    {
        let rect = bounds(app, id);
        assert!(
            rect.min.cmpge(Vec2::ZERO).all() && rect.max.cmple(VIEW).all(),
            "{banner:?} {id} outside Home {rect:?}"
        );
        assert!(
            rect.size().min_element() + 0.01 >= theme::metric::TOUCH_MIN,
            "{banner:?} {id} too small {rect:?}"
        );
        for (other, area) in &occupied {
            assert!(
                rect.intersect(*area).is_empty(),
                "{banner:?} {id} overlaps {other}"
            );
        }
        occupied.push((id, rect));
    }
    for link in ["HomeHeroes", "HomeCollection", "HomeHistory", "HomeParty"] {
        let rect = bounds(app, link);
        let label = bounds(app, &format!("{link}Label"));
        assert!(
            nav.inflate(1.).contains(rect.min) && nav.inflate(1.).contains(rect.max),
            "{banner:?} {link} wraps out of navigation"
        );
        assert!(
            rect.inflate(1.).contains(label.min) && rect.inflate(1.).contains(label.max),
            "{banner:?} {link} clipped label {label:?} in {rect:?}"
        );
    }
}

#[test]
fn news_invites_and_optional_updates_give_each_other_the_same_slot() {
    let mut app = home();
    app.world_mut().resource_mut::<News>().visible = Some((
        71,
        "Regional maintenance is scheduled after the current round.".into(),
    ));
    app.world_mut()
        .resource_mut::<ClientUpdate>()
        .publish_for_test("999.0.0");
    app.world_mut()
        .resource_mut::<crate::party::PartyClient>()
        .view
        .invites
        .push(shared::party::PartyInvite {
            party_id: 1,
            from_player_id: 2,
            from_nickname: "ZephyrOfTheNorthernHills".into(),
            expires_in_secs: 40,
        });
    check(
        &mut app,
        Some("HomePartyInvite"),
        &[
            "HomeAcceptInvite",
            "HomeDeclineInvite",
            "HomeModePicker",
            "HomePlay",
        ],
    );
    assert!(harness::find(app.world_mut(), "HomeUpdateGet").is_none());
    app.world_mut()
        .resource_mut::<crate::party::PartyClient>()
        .view
        .invites
        .clear();
    check(
        &mut app,
        Some("HomeUpdateBanner"),
        &[
            "HomeUpdateGet",
            "HomeUpdateLater",
            "HomeModePicker",
            "HomePlay",
        ],
    );
    harness::press(app.world_mut(), "HomeUpdateLater");
    check(
        &mut app,
        Some("HomeNews"),
        &["HomeDismissNews", "HomeModePicker", "HomePlay"],
    );
    harness::press(app.world_mut(), "HomeDismissNews");
    check(&mut app, None, &["HomeModePicker", "HomePlay"]);
    assert!(harness::find(app.world_mut(), "HomeDismissNews").is_none());
}

#[test]
fn required_update_and_maintenance_leave_local_play_reachable() {
    let mut app = home();
    app.world_mut()
        .resource_mut::<ClientSession>()
        .directory_notice = Some(DirectoryNotice::Maintenance);
    check(
        &mut app,
        Some("HomeAdmissionNotice"),
        &["HomeDirectoryRetry", "HomeModePicker", "HomePlay"],
    );
    app.world_mut()
        .resource_mut::<ClientSession>()
        .directory_notice = None;
    app.world_mut()
        .resource_mut::<ClientUpdate>()
        .require_for_test("999.0.0");
    check(
        &mut app,
        Some("HomeUpdateRequired"),
        &["HomeUpdate", "HomeModePicker"],
    );
    harness::press(app.world_mut(), "HomeModePicker");
    for _ in 0..3 {
        app.update();
    }
    for key in ["HomeOfflinePractice", "HomeAram"] {
        let id = harness::find(app.world_mut(), key).unwrap();
        assert!(!app.world().get::<Pressable>(id).unwrap().disabled);
    }
    harness::press(app.world_mut(), "HomeOfflinePractice");
    app.update();
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppScreen>>().get(),
        AppScreen::HeroSelect
    );
}

#[test]
fn profile_protection_and_resume_keep_their_own_touch_targets() {
    let mut app = home();
    let mut profile = shared::career::ProfileSummary::new("a".repeat(64), "Player".into());
    profile.matches_played = 1;
    app.insert_resource(ProtectPrompt::at(None));
    let mut career = app.world_mut().resource_mut::<CareerClient>();
    career.view.profile = Some(profile);
    career.protection.status = Some(default());
    check(
        &mut app,
        Some("HomeProtectBanner"),
        &[
            "HomeProtect",
            "HomeProtectLater",
            "HomePlay",
            "HomeModePicker",
        ],
    );
    app.insert_resource(recovery::ResumeMatchState {
        saved: Some(recovery::saved_resume()),
    });
    check(
        &mut app,
        Some("HomeProtectBanner"),
        &["HomeProtect", "HomeProtectLater", "HomePlay"],
    );
    assert!(harness::find(app.world_mut(), "HomeModePicker").is_none());
}
