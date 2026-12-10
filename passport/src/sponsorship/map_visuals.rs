//! Reviewed visual replacements for the authored Verdant map.
use super::{MAX_STALE, REFRESH, client, digest, fetch, install_asset, model, origin};
use reqwest::{Url, blocking::Client};
use serde::Deserialize;
use shared::map_creator;
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, mpsc},
    time::Instant,
};

pub type Models = BTreeMap<String, String>;
type Bindings = BTreeMap<String, Rendition>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Rendition {
    sha: String,
    size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema_version: u32,
    bindings: Vec<Binding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Binding {
    requirement_id: String,
    sha256: String,
    size_bytes: u64,
}

fn parse(bytes: &[u8]) -> Option<Bindings> {
    let manifest: Manifest = serde_json::from_slice(bytes).ok()?;
    if manifest.schema_version != 1 || manifest.bindings.len() > 64 {
        return None;
    }
    let mut bindings = BTreeMap::new();
    for binding in manifest.bindings {
        // A newer game may author additional targets on the same map.
        let Some(target) = map_creator::target(&binding.requirement_id) else {
            continue;
        };
        if !digest(&binding.sha256)
            || !(1..=model::MAX_BYTES as u64).contains(&binding.size_bytes)
            || bindings
                .insert(
                    target.instance_key.clone(),
                    Rendition {
                        sha: binding.sha256,
                        size: binding.size_bytes,
                    },
                )
                .is_some()
        {
            return None;
        }
    }
    Some(bindings)
}

fn install(
    client: &Client,
    base: &Url,
    root: &Path,
    rendition: &Rendition,
) -> Result<String, String> {
    let url = base
        .join(&format!("/v1/studio/assets/{}/rendition", rendition.sha))
        .map_err(|error| error.to_string())?;
    install_asset(
        client,
        url,
        root,
        "map-visuals",
        &rendition.sha,
        rendition.size,
    )
    .map(|(path, _)| path)
}

enum ResultMessage {
    Manifest(Instant, Result<Bindings, String>),
    Model(Rendition, Result<String, String>),
}

#[derive(Default)]
struct State {
    bindings: Bindings,
    installed: BTreeMap<Rendition, String>,
    attempted: HashSet<Rendition>,
    ready: Arc<Models>,
    stale_at: Option<Instant>,
    last_poll: Option<Instant>,
    reading: bool,
    downloading: bool,
}

impl State {
    fn refresh_ready(&mut self, now: Instant) {
        if self.stale_at.is_some_and(|deadline| now >= deadline) {
            self.stale_at = None;
            self.bindings.clear();
        }
        self.installed
            .retain(|model, _| self.bindings.values().any(|binding| binding == model));
        let next: Models = self
            .bindings
            .iter()
            .filter_map(|(key, model)| Some((key.clone(), self.installed.get(model)?.clone())))
            .collect();
        if *self.ready != next {
            self.ready = Arc::new(next);
        }
    }

    fn apply(&mut self, message: ResultMessage, now: Instant) {
        match message {
            ResultMessage::Manifest(started, result) => {
                self.reading = false;
                if let Ok(bindings) = result {
                    self.bindings = bindings;
                    self.stale_at = Some(started + MAX_STALE);
                    self.attempted.clear();
                }
            }
            ResultMessage::Model(model, result) => {
                self.downloading = false;
                if let Ok(path) = result {
                    self.installed.insert(model, path);
                }
            }
        }
        self.refresh_ready(now);
    }
}

struct Runtime {
    base: Url,
    client: Client,
    root: PathBuf,
    tx: mpsc::Sender<ResultMessage>,
    state: Mutex<(State, mpsc::Receiver<ResultMessage>)>,
}

static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();

pub(super) fn initialize(root: PathBuf) {
    RUNTIME.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        Some(Runtime {
            base: origin(&crate::community::registry_url()).ok()?,
            client: client().ok()?,
            root,
            tx,
            state: Mutex::new((State::default(), rx)),
        })
    });
}

pub fn poll() -> Option<Arc<Models>> {
    let runtime = RUNTIME.get()?.as_ref()?;
    let now = Instant::now();
    let (state, rx) = &mut *runtime.state.lock().unwrap();
    while let Ok(message) = rx.try_recv() {
        state.apply(message, now);
    }
    if state.stale_at.is_some_and(|deadline| now >= deadline) {
        state.refresh_ready(now);
    }
    if !state.reading && state.last_poll.is_none_or(|last| now - last >= REFRESH) {
        state.last_poll = Some(now);
        state.reading = true;
        std::thread::spawn(move || {
            let url = runtime.base.join("/v1/projects/omoba/map-visuals").unwrap();
            let result = fetch(&runtime.client, url, 64 * 1024)
                .map(|bytes| parse(&bytes).unwrap_or_default());
            let _ = runtime.tx.send(ResultMessage::Manifest(now, result));
        });
    }
    if !state.downloading
        && let Some(model) = state.bindings.values().find(|model| {
            !state.installed.contains_key(*model) && !state.attempted.contains(*model)
        })
    {
        let model = model.clone();
        state.attempted.insert(model.clone());
        state.downloading = true;
        std::thread::spawn(move || {
            let result = install(&runtime.client, &runtime.base, &runtime.root, &model);
            let _ = runtime.tx.send(ResultMessage::Model(model, result));
        });
    }
    Some(Arc::clone(&state.ready))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_target_and_revocation_win_over_a_late_download() {
        let now = Instant::now();
        let item = serde_json::json!({
            "requirementId": "verdant.map.base-green", "sha256": "a".repeat(64), "sizeBytes": 512,
        });
        let feed =
            |bindings| serde_json::json!({"schemaVersion": 1, "bindings": bindings}).to_string();
        assert!(parse(feed(vec![item.clone(), item.clone()]).as_bytes()).is_none());
        let bindings = parse(feed(vec![item]).as_bytes()).unwrap();
        let model = bindings.get("base_green").unwrap().clone();
        let mut state = State::default();
        state.apply(ResultMessage::Manifest(now, Ok(bindings.clone())), now);
        state.apply(ResultMessage::Model(model.clone(), Ok("first".into())), now);
        assert_eq!(state.ready.get("base_green").unwrap(), "first");
        state.apply(ResultMessage::Manifest(now, Ok(Bindings::new())), now);
        state.apply(ResultMessage::Model(model.clone(), Ok("late".into())), now);
        assert!(state.ready.is_empty());

        state.apply(ResultMessage::Manifest(now, Ok(bindings)), now);
        state.apply(ResultMessage::Model(model, Ok("second".into())), now);
        state.refresh_ready(now + MAX_STALE);
        assert!(state.ready.is_empty());
    }
}
