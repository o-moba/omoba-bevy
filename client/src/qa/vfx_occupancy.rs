//! Opt-in client particle-pool occupancy sampled after VFX presentation.

use crate::{
    game_vfx::{ParticleSlot, ParticleSource, VfxPresentation},
    net::{GameStateSnapshot, PlayerCosmeticAction},
    player::Player,
};
use bevy::prelude::*;
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io::{self, BufWriter, Write},
    path::PathBuf,
    time::Instant,
};

const MAX_SAMPLES: usize = 4096;
const FLUSH_INTERVAL: usize = 8;

pub(crate) struct VfxOccupancyQaPlugin;

impl Plugin for VfxOccupancyQaPlugin {
    fn build(&self, app: &mut App) {
        let Some(path) = std::env::var_os("OMOBA_VFX_OCCUPANCY_QA_FILE")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
        else {
            return;
        };
        let file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) => {
                warn!(
                    "VFX occupancy capture cannot create {}: {error}",
                    path.display()
                );
                return;
            }
        };
        app.insert_resource(OccupancyLog {
            writer: Some(BufWriter::new(file)),
            started: Instant::now(),
            samples: 0,
        })
        .add_systems(PostUpdate, sample_occupancy.after(VfxPresentation));
    }
}

#[derive(Resource)]
struct OccupancyLog {
    writer: Option<BufWriter<File>>,
    started: Instant,
    samples: usize,
}

impl OccupancyLog {
    fn append(&mut self, sample: &OccupancySample<'_>) -> io::Result<()> {
        let Some(writer) = self.writer.as_mut() else {
            return Ok(());
        };
        serde_json::to_writer(&mut *writer, sample).map_err(io::Error::other)?;
        writer.write_all(b"\n")?;
        self.samples += 1;
        if self.samples.is_multiple_of(FLUSH_INTERVAL) || self.samples == MAX_SAMPLES {
            writer.flush()?;
        }
        Ok(())
    }
}

#[derive(Default, Serialize)]
struct SourceCounts {
    engine: usize,
    accent: usize,
    r#move: usize,
    link: usize,
    stage: usize,
    cue: usize,
    impact: usize,
}

impl SourceCounts {
    fn count(&mut self, source: ParticleSource) {
        *match source {
            ParticleSource::Engine => &mut self.engine,
            ParticleSource::Accent => &mut self.accent,
            ParticleSource::Move => &mut self.r#move,
            ParticleSource::Link => &mut self.link,
            ParticleSource::Stage => &mut self.stage,
            ParticleSource::Cue => &mut self.cue,
            ParticleSource::Impact => &mut self.impact,
        } += 1;
    }
}

#[derive(Serialize)]
struct OccupancySample<'a> {
    sample: usize,
    elapsed_ns: u128,
    server_epoch: u64,
    match_id: u64,
    snapshot_tick: u64,
    your_id: u64,
    match_mode: &'a str,
    simulation_secs: Option<f64>,
    action_sequence: u64,
    action_slot: u8,
    pool_slots: usize,
    live_particles: usize,
    delayed_particles: usize,
    particles_by_source: SourceCounts,
    replicated_effects: usize,
}

fn sample_occupancy(
    mut log: ResMut<OccupancyLog>,
    snapshot: Res<GameStateSnapshot>,
    player: Query<&PlayerCosmeticAction, With<Player>>,
    particles: Query<&ParticleSlot>,
) {
    if log.writer.is_none() || log.samples == MAX_SAMPLES || snapshot.your_id == 0 {
        return;
    }
    let Ok(action) = player.single() else {
        return;
    };
    let mut sample = OccupancySample {
        sample: log.samples,
        elapsed_ns: log.started.elapsed().as_nanos(),
        server_epoch: snapshot.meta.server_epoch,
        match_id: snapshot.meta.match_id,
        snapshot_tick: snapshot.meta.snapshot_tick,
        your_id: snapshot.your_id,
        match_mode: &snapshot.match_mode,
        simulation_secs: snapshot
            .sandbox
            .as_ref()
            .map(|sandbox| sandbox.simulation_secs),
        action_sequence: action.sequence,
        action_slot: action.slot,
        pool_slots: 0,
        live_particles: 0,
        delayed_particles: 0,
        particles_by_source: SourceCounts::default(),
        replicated_effects: snapshot.skill_effects.len(),
    };

    for slot in &particles {
        sample.pool_slots += 1;
        let Some((_, age)) = slot.sample() else {
            continue;
        };
        sample.live_particles += 1;
        sample.delayed_particles += usize::from(age < 0.0);
        if let Some((_, source)) = slot.source() {
            sample.particles_by_source.count(source);
        }
    }

    if let Err(error) = log.append(&sample) {
        warn!("VFX occupancy capture stopped: {error}");
        log.writer = None;
    }
}
