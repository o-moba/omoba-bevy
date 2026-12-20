//! Profile-local references to shared picture slots. No picture bytes or network state.
use super::*;
use crate::frontend::AppScreen;
use shared::HeroClass;
use std::collections::BTreeMap;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Look {
    pub(super) face: Option<FaceChoice>,
    skin: Option<String>,
}

#[derive(Default)]
pub(super) struct Looks {
    path: Option<PathBuf>,
    entries: BTreeMap<String, Look>,
    pub hero: Option<HeroClass>,
    temporary: Option<(HeroClass, FaceChoice)>,
}

impl Looks {
    fn load(path: Option<PathBuf>) -> Self {
        let entries = path
            .as_deref()
            .and_then(|p| read_limited(p, 64 * 1024).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            entries,
            ..default()
        }
    }
    pub(super) fn save(
        &mut self,
        hero: HeroClass,
        update: impl FnOnce(&mut Look),
    ) -> io::Result<()> {
        let path = self.path.as_ref().ok_or(io::ErrorKind::NotFound)?;
        let mut entries = self.entries.clone();
        update(entries.entry(hero.id().to_owned()).or_default());
        let bytes = serde_json::to_vec(&entries)?;
        fs::create_dir_all(path.parent().ok_or(io::ErrorKind::NotFound)?)?;
        let tmp = path.with_extension(format!(
            "{:016x}.tmp",
            getrandom::u64().map_err(|_| io::ErrorKind::Other)?
        ));
        let result = fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
        self.entries = entries;
        Ok(())
    }
    pub fn choice(&self) -> Option<FaceChoice> {
        let hero = self.hero?;
        self.temporary
            .filter(|(h, _)| *h == hero)
            .map(|(_, c)| c)
            .or_else(|| self.entries.get(hero.id())?.face)
    }
}

impl FacePicture {
    pub(crate) fn preferred_skin(&self, hero: HeroClass) -> Option<&str> {
        self.looks
            .entries
            .get(hero.id())?
            .skin
            .as_deref()
            .filter(|s| crate::team::combat_avatar_available(hero, s))
    }

    pub(crate) fn save_skin(&mut self, hero: HeroClass, skin: &str) -> bool {
        crate::team::combat_avatar_available(hero, skin)
            && self
                .looks
                .save(hero, |entry| entry.skin = Some(skin.to_owned()))
                .is_ok()
    }

    pub(crate) fn clear_preview(&mut self) {
        self.looks.temporary = None;
    }

    pub(crate) fn preview_loop(&mut self, hero: HeroClass, slot: u8) {
        if self.frames.contains_key(&slot) {
            self.looks.temporary = Some((hero, FaceChoice::Loop(slot)));
        }
    }

    pub(crate) fn remember_look(&mut self, hero: HeroClass, skin: &str) -> bool {
        if !crate::team::combat_avatar_available(hero, skin) {
            return false;
        }
        let temporary = self.looks.temporary.filter(|(h, _)| *h == hero);
        self.looks
            .save(hero, |entry| {
                entry.skin = Some(skin.to_owned());
                if let Some((_, choice)) = temporary {
                    entry.face = Some(choice);
                }
            })
            .is_ok()
    }
}

pub(super) fn bind(
    mut face: ResMut<FacePicture>,
    screen: Option<Res<State<AppScreen>>>,
    card: Option<Res<ProfileCard>>,
    selection: Option<Res<crate::team::TeamSelection>>,
    picker: Option<Res<crate::team::PracticePickerState>>,
    career: Option<Res<crate::career::CareerClient>>,
    game: Option<Res<crate::net::GameStateSnapshot>>,
    players: Query<&crate::net::NetworkHeroClass, With<crate::player::Player>>,
    mut scope: Local<Option<(shared::market::Market, Option<String>)>>,
) {
    let (Some(screen), Some(card)) = (screen, card) else {
        return;
    };
    let profile = career.as_ref().and_then(|c| c.public_profile_id.as_deref());
    let market = shared::region::market();
    if !scope
        .as_ref()
        .is_some_and(|(m, id)| *m == market && id.as_deref() == profile)
    {
        use std::hash::{Hash, Hasher};
        let suffix = profile
            .map(|id| {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                id.hash(&mut hasher);
                format!("{:016x}", hasher.finish())
            })
            .unwrap_or_else(|| "guest".to_owned());
        face.discard_pending = face.busy();
        face.looks = Looks::load(
            face.path
                .as_ref()
                .map(|path| path.with_file_name(format!("hero-looks-v1-{suffix}.json"))),
        );
        *scope = Some((market, profile.map(str::to_owned)));
    }
    let proposal = selection
        .as_ref()
        .map(|s| s.hero_class)
        .unwrap_or(card.main_class);
    let hero = match screen.get() {
        AppScreen::HeroSelect => picker.as_ref().and_then(|p| p.favorite).unwrap_or(proposal),
        AppScreen::Loading | AppScreen::Draft => game
            .as_ref()
            .and_then(|g| {
                g.prematch
                    .as_ref()?
                    .players
                    .iter()
                    .find(|p| p.player_id == g.your_id)
            })
            .map(|p| p.hero_class)
            .unwrap_or(proposal),
        AppScreen::InMatch | AppScreen::PostMatch => {
            players.single().map(|h| h.0).unwrap_or(proposal)
        }
        AppScreen::Searching => proposal,
        _ => {
            if face.looks.temporary.is_some() {
                face.looks.temporary = None;
            }
            card.main_class
        }
    };
    if face.looks.hero != Some(hero) {
        if face.looks.hero.is_some() && face.busy() {
            face.discard_pending = true;
        }
        face.looks.hero = Some(hero);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_black_and_animation_are_distinct_and_preview_never_writes() {
        let path =
            std::env::temp_dir().join(format!("omoba-looks-{}.json", getrandom::u64().unwrap()));
        let mut looks = Looks::load(Some(path.clone()));
        looks
            .save(HeroClass::Mage, |l| l.face = Some(FaceChoice::Black))
            .unwrap();
        looks
            .save(HeroClass::Ranger, |l| l.face = Some(FaceChoice::Loop(3)))
            .unwrap();
        looks.hero = Some(HeroClass::Mage);
        looks.temporary = Some((HeroClass::Mage, FaceChoice::Loop(1)));
        assert_eq!(looks.choice(), Some(FaceChoice::Loop(1)));
        looks.hero = Some(HeroClass::Ranger);
        assert_eq!(looks.choice(), Some(FaceChoice::Loop(3)));
        let mut restored = Looks::load(Some(path.clone()));
        restored.hero = Some(HeroClass::Mage);
        assert_eq!(restored.choice(), Some(FaceChoice::Black));
        restored.hero = Some(HeroClass::Cleric);
        assert_eq!(restored.choice(), None);
        fs::remove_file(path).unwrap();
    }
}
