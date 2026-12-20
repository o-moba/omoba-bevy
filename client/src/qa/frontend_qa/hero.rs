//! Isolated button smoke for favorite, face, cancel and timed presentation.
//! The last scene uses a synthetic roster and never claims live admission.
use super::*;
use crate::{
    face_picture::{FaceChoice, FacePicture},
    frontend::card::ProfileCard,
    qa::{TestIdPresses, offscreen},
};
use shared::HeroClass;

#[derive(Resource)]
struct HeroQa {
    directory: PathBuf,
    start: Instant,
    step: usize,
    frames: u32,
    reload: bool,
}

pub(super) fn register(app: &mut App, directory: PathBuf) {
    assert!(
        std::env::var("OMOBA_CLIENT_CONFIG_DIR").is_ok_and(|dir| !dir.is_empty()),
        "Hero QA requires an isolated preferences directory"
    );
    std::fs::create_dir_all(&directory).expect("create hero QA output");
    app.insert_resource(HeroQa {
        directory,
        start: Instant::now(),
        step: 0,
        frames: 0,
        reload: std::env::var("OMOBA_HERO_QA").as_deref() == Ok("reload"),
    })
    .insert_resource(ScreenDriverPaused(true))
    .insert_resource(bevy::winit::WinitSettings::continuous())
    .add_systems(PreUpdate, drive);
}

fn drive(
    mut qa: ResMut<HeroQa>,
    mut commands: Commands,
    mut controls: TestIdPresses,
    card: Res<ProfileCard>,
    face: Res<FacePicture>,
    screen: Res<State<AppScreen>>,
    mut next: ResMut<NextState<AppScreen>>,
    mut game: ResMut<crate::net::GameStateSnapshot>,
    surface: Option<Res<offscreen::Surface>>,
    mut exit: MessageWriter<AppExit>,
) {
    if qa.start.elapsed() > Duration::from_secs(85) || face.error_key().is_some() {
        error!("Hero QA stopped at step {} on {:?}", qa.step, screen.get());
        exit.write(AppExit::error());
        return;
    }
    // An intentionally disconnected transport can clear snapshots during capture.
    if matches!(qa.step, 16 | 17) {
        let mut fixture = super::party::prematch_fixture(5);
        fixture.ranked_stage = Some(shared::prematch::RankedDraftStage::Loadout);
        fixture.remaining_ms = 14_900;
        for player in &mut fixture.players {
            player.locked = true;
            player.avatar = Some(player.hero_class.default_avatar_slug().into());
        }
        game.your_id = fixture.players[1].player_id;
        game.prematch = Some(fixture);
    }
    qa.frames += 1;
    if qa.frames < 7 {
        return;
    }
    let done = |qa: &HeroQa, exit: &mut MessageWriter<AppExit>| {
        std::fs::write(
            qa.directory.join("passed.txt"),
            "Synthetic UI input, isolated preferences and simulated loadout.",
        )
        .unwrap();
        exit.write(AppExit::Success);
    };
    let mage = card.main_class == HeroClass::Mage && face.choice() == FaceChoice::Loop(2);
    if qa.reload {
        if mage && *screen.get() == AppScreen::Home {
            done(&qa, &mut exit);
        }
        return;
    }
    let step = qa.step;
    let mut capture = |name: &str| {
        let path = qa.directory.join(name);
        if qa.frames == 32 {
            commands
                .spawn(offscreen::screenshot(surface.as_deref().map(|s| &s.image)))
                .observe(save_to_disk(path.clone()));
        }
        qa.frames > 32 && path.is_file()
    };
    let advanced = match step {
        0 => controls.press("HomeFavorite"),
        1 => controls.press("ClassButton-mage"),
        2 => capture("favorite.png"),
        3 => controls.press("HeroSkill-0"),
        4 => capture("skill.png"),
        5 => controls.press("HeroSkill-0"),
        6 => controls.press("FindMatchButton"),
        7 if card.main_class == HeroClass::Mage => controls.press("HomeEditFace"),
        8 => controls.press("FaceLoop-2"),
        9 if mage => capture("expression.png"),
        10 => controls.press("CollectionBack"),
        11 if mage && *screen.get() == AppScreen::Home => capture("mage.png"),
        12 => controls.press("HomeFavorite"),
        13 => controls.press("ClassButton-ranger"),
        14 if face.choice() == FaceChoice::Loop(0) => controls.press("HeroSelectBack"),
        15 if mage && *screen.get() == AppScreen::Home => {
            next.set(AppScreen::Draft);
            true
        }
        16 => controls.press("DraftFace-3"),
        17 => capture("simulated-loadout.png") && face.choice() == FaceChoice::Loop(3),
        18 => {
            next.set(AppScreen::Home);
            true
        }
        19 if *screen.get() == AppScreen::Home && mage => {
            done(&qa, &mut exit);
            return;
        }
        _ => false,
    };
    if advanced {
        info!("Hero QA completed step {step}");
        qa.frames = 0;
        qa.step += 1;
    }
}
