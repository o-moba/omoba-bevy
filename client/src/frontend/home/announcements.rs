//! Low-priority regional news, displayed only while Home has a free banner slot.
// i18n-strict
use super::*;
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use omoba_passport::{announcements::Announcement, web_account::WebAccountApi};
use shared::region::RegionId;
use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const REFRESH: Duration = Duration::from_secs(60);
const MAX_SEEN: usize = 128;

#[derive(Resource, Default)]
pub(super) struct News {
    items: Vec<Announcement>,
    seen: Vec<u64>,
    path: Option<PathBuf>,
    pending: Option<Receiver<Result<Vec<Announcement>, String>>>,
    last: Option<Instant>,
    fetched: Option<Instant>,
    pub(super) visible: Option<(u64, String)>,
}

impl News {
    fn load(&mut self, path: Option<PathBuf>) {
        self.seen = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .filter(|b| b.len() <= 4096)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        self.seen.truncate(MAX_SEEN);
        self.path = path;
    }

    pub(super) fn dismiss(&mut self, id: u64) {
        // A stale tap must never dismiss a replacement announcement.
        if self
            .visible
            .as_ref()
            .is_none_or(|(current, _)| *current != id)
        {
            return;
        }
        self.visible = None;
        self.seen.insert(0, id);
        self.seen.truncate(MAX_SEEN);
        if let Some(path) = &self.path
            && let Ok(data) = serde_json::to_vec(&self.seen)
            && let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent)
                .and_then(|()| crate::persistence::write_atomically(path, &data))
                .is_err()
        {
            warn!("Could not persist announcement dismissal");
        }
    }

    fn request(&mut self, region: RegionId, now: Instant) {
        if self.pending.is_some() || self.last.is_some_and(|at| now.duration_since(at) < REFRESH) {
            return;
        }
        if self.last.is_none() {
            self.load(crate::connection_profile::profile_file(&format!(
                "news-{}.json",
                region.key()
            )));
        }
        self.last = Some(now);
        let (tx, rx) = bounded(1);
        if std::thread::Builder::new()
            .spawn(move || {
                let _ =
                    tx.send(WebAccountApi::from_env().and_then(|api| api.announcements(region)));
            })
            .is_ok()
        {
            self.pending = Some(rx);
        }
    }

    fn poll(&mut self, now: Instant, unix: u64, locale: &str) {
        if let Some(reply) = self.pending.as_ref().map(Receiver::try_recv) {
            match reply {
                Err(TryRecvError::Empty) => (),
                Ok(Ok(items)) => {
                    self.items = items;
                    self.fetched = self.last;
                    self.pending = None;
                }
                _ => self.pending = None,
            }
        }
        if self
            .fetched
            .is_some_and(|at| now.duration_since(at) >= REFRESH * 2)
        {
            self.items.clear();
            self.fetched = None;
        }
        let current = self
            .items
            .iter()
            .find(|a| a.active(unix) && !self.seen.contains(&a.id))
            .map(|a| (a.id, a.message(locale)));
        if self.visible.as_ref().map(|(id, s)| (*id, s.as_str())) != current {
            self.visible = current.map(|(id, s)| (id, s.to_owned()));
        }
    }
}

pub(super) fn refresh(mut news: ResMut<News>) {
    let now = Instant::now();
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if !cfg!(test)
        && !automation_bypass()
        && let Some(region) = shared::region::active()
    {
        news.request(region.id, now);
    }
    news.poll(now, unix, crate::i18n::active().code());
}

pub(super) fn banner(
    parent: &mut ChildSpawnerCommands,
    id: u64,
    message: &str,
    phone: bool,
    mobile: bool,
    fit: f32,
) {
    let button = home_control_size(44.0, mobile, fit);
    parent
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(if phone { 84.0 } else { 162.0 - button }),
                left: Val::Px(if phone { 63.0 } else { HOME_INSET }),
                width: Val::Px(if phone { 252.0 } else { 380.0 }),
                height: Val::Px(80.0 + button),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                row_gap: Val::Px(4.0),
                border: UiRect::all(Val::Px(border::HAIRLINE)),
                border_radius: BorderRadius::all(Val::Px(radius::MD)),
                ..default()
            },
            BackgroundColor(theme::TILE_SELECTED),
            BorderColor::all(theme::GOLD),
            Name::new("HomeNews"),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(button),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(widgets::label(tr("home.news.title"), 14.0, theme::GOLD));
                    kit::spawn_button(
                        row,
                        Node {
                            width: Val::Px(94.0),
                            height: Val::Px(button),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        tr("home.news.dismiss"),
                        TextStyle::new(TextRole::Button).sized(Metric::new(13.0, 13.0)),
                        ButtonKind::Secondary,
                        None,
                        HomeAction::DismissNews(id),
                        "HomeDismissNews".into(),
                        (),
                    );
                });
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        min_height: Val::Px(0.0),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    crate::ui::ScrollArea::menu(28.0).hover_only().keyed(id),
                ))
                .with_children(|body| {
                    body.spawn((
                        widgets::label(message, 14.0, theme::IVORY),
                        TextLayout::new(Justify::Left, LineBreak::WordOrCharacter),
                        Node {
                            width: Val::Percent(100.0),
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Name::new("HomeNewsMessage"),
                    ));
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use omoba_passport::announcements::parse;

    fn reply(news: &mut News, now: Instant, data: &[u8]) {
        let (tx, rx) = bounded(1);
        tx.send(parse(data, RegionId::Ru).map_err(str::to_owned))
            .unwrap();
        news.last = Some(now);
        news.pending = Some(rx);
    }

    const ITEMS: &[u8] = br#"{"schema":1,"region":"ru","items":[
        {"id":11,"starts_at":50,"ends_at":60,"text":{"en":"First","ru":"RU"}},
        {"id":12,"starts_at":50,"ends_at":70,"text":{"en":"Next"}}
    ]}"#;

    #[test]
    fn schedules_language_changes_and_withdrawals_take_effect_in_place() {
        let mut news = News::default();
        let now = Instant::now();
        reply(&mut news, now, ITEMS);
        news.poll(now, 49, "en");
        assert!(news.visible.is_none());
        news.poll(now, 50, "en");
        assert_eq!(news.visible, Some((11, "First".into())));
        news.poll(now, 51, "ru");
        assert_eq!(news.visible, Some((11, "RU".into())));
        news.poll(now, 60, "ru");
        news.dismiss(11);
        assert_eq!(news.visible, Some((12, "Next".into())));
        reply(&mut news, now, br#"{"schema":1,"region":"ru","items":[]}"#);
        news.poll(now, 62, "ru");
        assert!(news.visible.is_none());
    }

    #[test]
    fn failures_do_not_block_home_or_retain_stale_news() {
        let mut news = News::default();
        let now = Instant::now();
        reply(&mut news, now, ITEMS);
        news.poll(now, 50, "en");
        reply(&mut news, now + REFRESH, b"unexpected data");
        news.poll(now + REFRESH, 51, "en");
        assert!(news.visible.is_some());
        news.poll(now + REFRESH * 2, 52, "en");
        assert!(news.visible.is_none());
    }

    #[test]
    fn dismissed_ids_survive_relaunch_without_storing_text() {
        let directory = std::env::temp_dir().join(format!("omoba-news-{}", std::process::id()));
        let path = directory.join("seen.json");
        let now = Instant::now();
        let mut news = News::default();
        news.load(Some(path.clone()));
        reply(&mut news, now, ITEMS);
        news.poll(now, 50, "en");
        news.dismiss(11);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[11]");
        let mut relaunched = News::default();
        relaunched.load(Some(path.clone()));
        reply(&mut relaunched, now, ITEMS);
        relaunched.poll(now, 51, "en");
        assert_eq!(relaunched.visible, Some((12, "Next".into())));
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }
}
