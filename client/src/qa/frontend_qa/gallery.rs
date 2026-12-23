//! Opt-in local gallery → offline match → score smoke. A fresh preferences
//! directory keeps the favorite write away from the player's real card.
use super::*;
use crate::{frontend::card::ProfileCard, qa::offscreen};
use bevy::input::touch::{TouchInput, TouchPhase};
use shared::HeroClass;

#[derive(Resource)]
struct GalleryQa {
    directory: PathBuf,
    start: Instant,
    step: usize,
    frames: u32,
    shard: bool,
    tools: bool,
    requested: bool,
}

pub(super) fn register(app: &mut App, directory: PathBuf) {
    let prefs = directory.join("config");
    assert!(
        std::env::var_os("OMOBA_CLIENT_CONFIG_DIR").is_some_and(|dir| prefs.is_dir()
            && prefs.canonicalize().ok() == PathBuf::from(dir).canonicalize().ok())
            && !prefs.join("profile_card.json").exists()
            && !directory.join("home").with_extension("png").exists(),
        "The gallery smoke needs a fresh output folder with isolated preferences in config/"
    );
    std::fs::create_dir_all(&directory).unwrap();
    app.insert_resource(GalleryQa {
        directory,
        start: Instant::now(),
        step: if std::env::var("OMOBA_GALLERY_TERRACE").as_deref() == Ok("1") {
            100
        } else {
            0
        },
        frames: 0,
        requested: false,
        tools: false,
        shard: std::env::var("OMOBA_GALLERY_SHARD").as_deref() == Ok("1"),
    })
    .add_systems(PreUpdate, drive);
}

fn drive(
    mut qa: ResMut<GalleryQa>,
    mut commands: Commands,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    (mut touch, mut presses, platform): (
        MessageWriter<TouchInput>,
        crate::qa::TestIdPresses,
        Res<crate::ui::UiPlatform>,
    ),
    card: Res<ProfileCard>,
    screen: Res<State<AppScreen>>,
    surface: Option<Res<offscreen::Surface>>,
    mut exit: MessageWriter<AppExit>,
    score: Res<crate::edge_hud::ScoreboardState>,
    help: Res<crate::help_overlay::HelpOverlayVisible>,
    game: Res<crate::net::GameStateSnapshot>,
    shop: Res<crate::shop::ShopState>,
    pause: Res<crate::pause_menu::PauseMenuState>,
    tab: Res<crate::pause_menu::SelectedSettingsTab>,
    nodes: Query<(crate::qa::QaName, &ComputedNode, &UiGlobalTransform)>,
    (labels, player): (
        Query<(&Name, &Text)>,
        Query<Entity, With<crate::player::Player>>,
    ),
) {
    if qa.start.elapsed() > Duration::from_secs(120) {
        error!(
            "Gallery check stopped at step {} on {:?}",
            qa.step,
            screen.get()
        );
        exit.write(AppExit::error());
        return;
    }
    qa.frames += 1;
    if qa.frames < 9 {
        return;
    }
    if *screen.get() == AppScreen::InMatch && help.0 {
        error!("First-match coaching covered the field");
        exit.write(AppExit::error());
        return;
    }
    let step = qa.step;
    let shard = qa.shard;
    if step == 40 {
        qa.tools = nodes.iter().any(|(id, n, _)| {
            id.as_str() == "PauseMenuPracticeButton" && n.size().min_element() > 0.
        });
    }
    let tools = qa.tools;
    let overview_available = nodes
        .iter()
        .any(|(id, n, _)| id.as_str() == "PracticeOverview" && n.size().min_element() > 0.);
    // Hit the painted center on two different frames. A synthetic action by ID
    // would also fire for a clipped tile or a button behind another control.
    let frame = qa.frames;
    let adaptive = std::env::var("OMOBA_GALLERY_ART").as_deref() == Ok("1");
    let mut tap = |wanted: &str| {
        let Ok((window, win)) = windows.single() else {
            return false;
        };
        let Some((_, _, transform)) = nodes
            .iter()
            .find(|(id, node, _)| id.as_str() == wanted && node.size().min_element() > 0.)
        else {
            return false;
        };
        let position = transform.translation / win.scale_factor();
        assert!(
            win.size().cmpge(position).all() && position.cmpge(Vec2::ZERO).all(),
            "Offscreen target {wanted}"
        );
        // A desktop uses the standard QA action dispatcher after the same bounds check.
        if !platform.is_mobile() {
            return presses.press(wanted);
        }
        let down = frame == 9;
        touch.write(TouchInput {
            window,
            id: 801 + step as u64,
            phase: if down {
                TouchPhase::Started
            } else {
                TouchPhase::Ended
            },
            position,
            force: None,
        });
        !down
    };
    // Show a live lane in the art comparison. Only the isolated offline
    // session receives a regular click-to-move destination.
    if adaptive
        && step == 35
        && frame == 9
        && !score.open
        && let Ok(hero) = player.single()
    {
        commands
            .entity(hero)
            .insert(crate::player::MovementTarget { target: Vec3::ZERO });
    }
    let mut capture = |tag: &str| {
        let path = qa.directory.join(format!("{tag}.png"));
        if qa.frames >= 36 && !qa.requested {
            qa.requested = true;
            let mut boxes = Vec::new();
            for (id, node, t) in &nodes {
                if node.size().min_element() > 0.
                    && (id.as_str().starts_with("ClassButton-")
                        || id.as_str().starts_with("Practice")
                        || id.as_str().starts_with("Home")
                        || matches!(
                            id.as_str(),
                            "PhoneScoreRibbon"
                                | "MatchScoreStrip"
                                | "MatchClockText"
                                | "MatchKdaText"
                                | "MatchScoreButton"
                        )
                        || id.as_str().starts_with("Scoreboard")
                        || id.as_str().starts_with("Shop")
                        || id.as_str() == "CareerEntryActions"
                        || id.as_str().starts_with("PauseMenu")
                        || id.as_str().starts_with("Settings")
                        || id.as_str() == "BackButton"
                        || id.as_str().starts_with("CollectionTile-")
                        || matches!(
                            id.as_str(),
                            "FindMatchButton" | "SaveFavorite" | "HeroSkill-0"
                        ))
                {
                    boxes.push((
                        id.as_str().to_owned(),
                        Rect::from_center_size(
                            t.translation,
                            node.size() * t.to_scale_angle_translation().0.abs(),
                        ),
                    ));
                    info!(
                        "gallery {tag} {} {:?} {:?}",
                        id.as_str(),
                        node.size(),
                        t.translation
                    );
                }
            }
            let bounds = |key: &str| boxes.iter().find(|(name, _)| name == key).unwrap().1;
            let contains =
                |a: Rect, b: Rect| a.inflate(1.).contains(b.min) && a.inflate(1.).contains(b.max);
            if matches!(tag, "favorite" | "overview" | "last") {
                let roster = bounds("PracticeRoster");
                let mut cards: Vec<_> = boxes
                    .iter()
                    .filter(|(name, rect)| {
                        name.starts_with("ClassButton-") && contains(roster, *rect)
                    })
                    .collect();
                cards.sort_by_key(|(_, rect)| (rect.min.y as i32, rect.min.x as i32));
                assert!(
                    !cards.is_empty()
                        && cards
                            .iter()
                            .all(|(_, rect)| rect.size().min_element() >= 43.)
                );
                for row in cards.chunk_by(|a, b| (a.1.min.y - b.1.min.y).abs() <= 1.) {
                    assert!((row[0].1.min.x - roster.min.x).abs() <= 1.);
                    assert!((row.last().unwrap().1.max.x - roster.max.x).abs() <= 1.);
                }
                if tag == "overview" {
                    assert_eq!(cards.len(), HeroClass::ALL.len());
                }
                if tag == "last" {
                    assert!(contains(roster, bounds("ClassButton-adventurer")));
                }
            }
            if tag == "home" || tag == "selected" {
                for key in [
                    "HomeHeroesLabel",
                    "HomeCollectionLabel",
                    "HomePartyLabel",
                    "HomeHistoryLabel",
                    "HomeModeName",
                ] {
                    let (_, text) = labels
                        .iter()
                        .find(|(name, _)| name.as_str() == key)
                        .unwrap();
                    assert!(
                        !text.0.trim().is_empty() && !text.0.contains('…'),
                        "Missing or shortened Home label {key}: {}",
                        text.0
                    );
                    let owner = if key == "HomeModeName" {
                        "HomeModePicker"
                    } else {
                        key.trim_end_matches("Label")
                    };
                    assert!(
                        contains(bounds(owner), bounds(key)),
                        "{key} exceeds its control"
                    );
                }
                let frame = bounds("HomeBackdrop");
                let mut occupied: Vec<(&str, Rect)> = vec![];
                for id in [
                    "HomeHeroes",
                    "HomeCollection",
                    "HomeParty",
                    "HomeHistory",
                    "HomeAccount",
                    "HomeEditFace",
                    "HomeCustomizeCard",
                    "HomeRatingProfile",
                    "HomeFavorite",
                    "HomeModePicker",
                    "HomePlay",
                ] {
                    let r = bounds(id);
                    assert!(contains(frame, r), "{id} outside Home bounds {r:?}");
                    assert!(
                        r.size().min_element() >= 43.,
                        "{id} has a small hit area {r:?}"
                    );
                    for (other, b) in &occupied {
                        assert!(r.intersect(*b).is_empty(), "{other} overlaps {id}");
                    }
                    occupied.push((id, r));
                }
            }
            if tag == "field" && platform.is_mobile() {
                let ribbon = bounds("PhoneScoreRibbon");
                assert!(contains(bounds("MatchScoreStrip"), ribbon));
                for part in ["MatchClockText", "MatchKdaText"] {
                    assert!(contains(ribbon, bounds(part)));
                }
            }
            if tag == "shop" {
                assert!(bounds("ShopCards").max.x <= bounds("ShopEquipment").min.x);
                assert!(contains(bounds("ShopPanel"), bounds("ShopInventory")));
                assert!(bounds("ShopCloseButton").height() >= 43.);
                // Off-screen rows need the same clearance after a scroll.
                let mut checked = 0;
                for (id, text) in &boxes {
                    if let Some(code) = id.strip_prefix("ShopDetails-") {
                        let tile = bounds(&format!("ShopBuy-{code}"));
                        assert!(
                            contains(tile, *text) && text.max.y <= tile.max.y - 3.,
                            "{id} spills out of the product card: {text:?} / {tile:?}"
                        );
                        checked += 1;
                    }
                }
                assert_eq!(checked, shared::shop::items().len());
            }
            if tag == "menu" {
                let body = bounds("PauseMenuMainSection");
                assert!(contains(body, bounds("PauseMenuShortcuts")));
                assert!(contains(body, bounds("CareerEntryActions")));
                for id in [
                    "PauseMenuLeavePracticeButton",
                    "PauseMenuResumeButton",
                    "PauseMenuCloseButton",
                ] {
                    assert!(contains(bounds("PauseMenuPanel"), bounds(id)));
                    assert!(bounds(id).height() >= 43.);
                }
            }
            if tag == "tools" {
                let back = bounds("PauseMenuPracticeBackButton");
                assert!(contains(bounds("PauseMenuPanel"), back));
                assert!(
                    back.height() >= 43. && back.min.y >= bounds("PauseMenuPracticeSection").max.y
                );
            }
            if matches!(tag, "score" | "info") {
                assert!(
                    !nodes
                        .iter()
                        .any(|(id, node, _)| id.as_str() == "UiToastText" && node.size().y > 0.)
                );
                let panel = bounds("ScoreboardPanel");
                assert!(contains(bounds("ScoreboardRoot"), panel));
                for id in ["ScoreboardGreenRows", "ScoreboardBlueRows"] {
                    let rows = bounds(id);
                    if tag == "info" {
                        let note = bounds("ScoreboardDetail");
                        assert!(contains(panel, note) && note.max.y <= rows.min.y);
                    }
                    assert!(contains(panel, rows));
                    assert_eq!(
                        boxes
                            .iter()
                            .filter(
                                |(name, rect)| name == "ScoreboardPlayer" && contains(rows, *rect)
                            )
                            .count(),
                        if shard { 3 } else { 5 }
                    );
                }
            }
            commands
                .spawn(offscreen::screenshot(surface.as_deref().map(|s| &s.image)))
                .observe(save_to_disk(path.clone()));
        }
        qa.requested && path.is_file()
    };
    // Short independent tour. Touch each available wardrobe tab and open
    // local chat without sending a message or changing a profile.
    let advanced = match step {
        100 if *screen.get() == AppScreen::Home => tap("HomeCollection"),
        101 => tap("CollectionIncluded"),
        102 => capture("collection-included"),
        103 => tap("CollectionWeapons"),
        104 => capture("weapons"),
        105 => tap("CollectionFace"),
        106 => capture("face"),
        107..=108
            if !nodes
                .iter()
                .any(|(id, _, _)| id.as_str() == "CollectionStudio") =>
        {
            true
        }
        107 => tap("CollectionStudio"),
        108 => capture("avatar-studio"),
        109 => tap("CollectionBack"),
        110 if *screen.get() == AppScreen::Home => tap("HomeModePicker"),
        111 => tap("HomeOfflinePractice"),
        112 if *screen.get() == AppScreen::Home => tap("HomePlay"),
        113 if *screen.get() == AppScreen::HeroSelect => tap("FindMatchButton"),
        114 if *screen.get() == AppScreen::InMatch => tap("SocialOpenChat"),
        115 if nodes.iter().any(|(id, _, _)| id.as_str() == "SocialClose") => {
            capture("offline-local-chat")
        }
        116 => tap("SocialKeyboard"),
        117 if nodes
            .iter()
            .any(|(id, _, _)| id.as_str() == "SocialChatLog") =>
        {
            capture("chat-log")
        }
        118 => tap("SocialClose"),
        119 => tap("MatchMenuButton"),
        120 if pause.open => tap("SettingsButton"),
        121 if pause.in_settings => tap("SettingsTabLanguage"),
        122 if tab.0 == crate::pause_menu::SettingsTab::Language => capture("settings-language"),
        123 => tap("BackButton"),
        124 if pause.open && !pause.in_settings => tap("PauseMenuResumeButton"),
        0 if *screen.get() == AppScreen::Home => capture("home"),
        1 => tap("HomeHeroes"),
        2 => capture("saved"),
        3 => tap("ClassButton-mage"),
        4 => capture("favorite"),
        5..=17 if adaptive => true,
        5 => tap("HeroSkill-0"),
        6 => capture("ability"),
        7 => tap("PracticeRole-Support"),
        8 => capture("filter"),
        9 => tap("PracticeShowAll"),
        10..=12 if !overview_available => true,
        10 => tap("PracticeOverview"),
        11 => capture("overview"),
        12 => tap("PracticeOverview"),
        13 => tap("PracticeMore"),
        14 => tap("PracticeMore"),
        15 => capture("last"),
        16 => tap("HeroSelectBack"),
        17 if *screen.get() == AppScreen::Home && card.main_class == HeroClass::default() => {
            tap("HomeFavorite")
        }
        18 => tap("ClassButton-mage"),
        19 => tap("SaveFavorite"),
        20..=25 if adaptive && *screen.get() == AppScreen::Home => true,
        20 if *screen.get() == AppScreen::Home && card.main_class == HeroClass::Mage => {
            tap("HomeCollection")
        }
        21 => capture("collection"),
        22 => tap("CollectionBack"),
        23 => tap("HomeModePicker"),
        24 => capture("modes"),
        25 => tap(if shard {
            "HomeAram"
        } else {
            "HomeOfflinePractice"
        }),
        26 if *screen.get() == AppScreen::Home => capture("selected"),
        27 => tap("HomePlay"),
        28 if *screen.get() == AppScreen::HeroSelect => capture("practice"),
        29 => tap("FindMatchButton"),
        30 if *screen.get() == AppScreen::InMatch
            && game
                .scoreboard
                .as_ref()
                .is_some_and(|b| b.players.len() == if shard { 6 } else { 10 }) =>
        {
            tap("MatchScoreButton")
        }
        31 if score.open => capture("score"),
        32 => tap("ScoreboardInfoButton"),
        33 => capture("info"),
        34 => tap("ScoreboardCloseButton"),
        // Use match time so device frame rate does not determine the location.
        35 if !score.open
            && (!adaptive
                || game
                    .scoreboard
                    .as_ref()
                    .is_some_and(|b| b.elapsed_secs >= 19)) =>
        {
            capture("field")
        }
        36..=50 if adaptive => true,
        36 => tap("GoldShopButton"),
        37 if shop.open => capture("shop"),
        38 => tap("ShopCloseButton"),
        39 if !shop.open => tap("MatchMenuButton"),
        40 if pause.open => capture("menu"),
        41..=43 if !tools => true,
        41 => tap("PauseMenuPracticeButton"),
        42 => capture("tools"),
        43 => tap("PauseMenuPracticeBackButton"),
        44 => tap("SettingsButton"),
        45 if pause.in_settings => tap("SettingsTabHud"),
        46 if tab.0 == crate::pause_menu::SettingsTab::Hud => capture("hud-settings"),
        47 => tap("SettingsTabCamera"),
        48 if tab.0 == crate::pause_menu::SettingsTab::Camera => capture("camera-settings"),
        49 => tap("BackButton"),
        50 if pause.open && !pause.in_settings => tap("PauseMenuResumeButton"),
        51 | 125 if !pause.open && !score.open && *screen.get() == AppScreen::InMatch => {
            std::fs::write(
                qa.directory.join("passed.txt"),
                "Gallery and local match checks passed.",
            )
            .unwrap();
            exit.write(AppExit::Success);
            return;
        }
        _ => false,
    };
    if advanced {
        qa.step += 1;
        qa.frames = 0;
        qa.requested = false;
        info!("Gallery step {}", qa.step);
    }
}
