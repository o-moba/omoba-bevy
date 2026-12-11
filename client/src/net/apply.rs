//! Applies the staged server snapshot to the ECS world (spawn, reconcile, despawn).

use bevy::ecs::query::Or;
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;
use bevy::world_serialization::WorldAssetRoot;
use std::collections::HashSet;

use shared::protocol::SnapshotMeta;
use shared::wire::{MinionState, NeutralState, PlayerState, ProjectileState, StructureState};

use crate::bosses::BossVisual;
use crate::camera::{CameraState, MainCamera};
use crate::combat::CombatStats;
use crate::debug::DebugToggles;
use crate::domain::RoundId;
use crate::maps::MapLayout;
use crate::model_scale::{ModelScaleSource, NormalizeModelScale, model_scale_key};
use crate::player::{DEBUG_SPEED_MULTIPLIER, Player, PlayerBody, VerticalVelocity};
use crate::sprite::PlayerVisualMode;
use crate::team::{Team, TeamSelection};
use crate::world::{
    PlayerAssets, PlayerModelResolver, initialize_match_camera, match_spawn_layout,
};

use super::components::*;
use super::ingest::{PendingServerSnapshotFrame, PendingSnapshotData};
use super::interpolate::{NetEntityInterpolation, RemotePlayerInterpolation};
use super::session::{ClientConnectionState, ClientSession, SessionEvent, flush_session_events};
use super::{ClientNetPipeline, SnapshotApply, UPDATE_INTERVAL_SECONDS};

const LOCAL_SNAP_DISTANCE: f32 = 4.0;

/// A remote player's Ekza store avatar is resolved when the player spawns. If
/// the catalogue entry or the verified model only arrives later, drop the
/// stand-in entity; the next snapshot spawns it again with the real model.
pub(in crate::net) fn respawn_players_with_new_store_models(
    mut commands: Commands,
    mut network_state: ResMut<NetworkState>,
    remote_query: Query<
        (Entity, &NetworkPlayerId, &NetworkAvatar),
        Or<(With<RemotePlayer>, With<Player>)>,
    >,
) {
    let changed = omoba_passport::store::take_changed();
    if changed.is_empty() {
        return;
    }
    for (entity, id, avatar) in &remote_query {
        if avatar.0.as_ref().is_some_and(|slug| changed.contains(slug)) {
            network_state.remote_players.remove(&id.0);
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .despawn();
        }
    }
}

// Replace appearance in the same update that applies the new snapshot. Leaving
// a gap lets the legacy world fallback recreate an old scene at the team spawn.
pub(in crate::net) fn respawn_sandbox_models(
    mut commands: Commands,
    pending: Res<PendingServerSnapshotFrame>,
    mut state: ResMut<NetworkState>,
    players: Query<(Entity, &NetworkPlayerId, &NetworkAvatar)>,
) {
    let Some(frame) = pending
        .frame
        .as_ref()
        .filter(|frame| frame.sandbox.is_some())
    else {
        return;
    };
    for (entity, id, avatar) in &players {
        if frame
            .players
            .iter()
            .any(|p| p.id == id.0 && p.avatar != avatar.0)
        {
            state.remote_players.remove(&id.0);
            commands.entity(entity).despawn();
        }
    }
}

fn accept_dash_ack(
    previous: &mut Option<(u64, u64, u64, u64)>,
    meta: SnapshotMeta,
    player: &PlayerState,
) -> bool {
    let next = (
        meta.server_epoch,
        meta.match_id,
        player.id,
        player.utility.dash_sequence,
    );
    let changed = player.utility.dash_sequence > 0 && *previous != Some(next);
    *previous = Some(next);
    changed
}

/// Minions render at this multiple of the shared normalized hero height.
const MINION_MODEL_HEIGHT_SCALE: f32 = 0.9;

fn network_projectile(state: &ProjectileState) -> NetworkProjectile {
    let direction = Vec3::from_array(state.direction);
    NetworkProjectile {
        id: state.id,
        owner_id: state.owner_id,
        owner_team: state.owner_team.into(),
        source_kind: state.source_kind,
        style: state.style,
        action_slot: state.action_slot,
        direction: if direction.is_finite() {
            direction.normalize_or_zero()
        } else {
            Vec3::ZERO
        },
    }
}

fn choose_authoritative_local_player<T: Copy + Eq>(
    candidates: &[(T, Option<u64>)],
    your_id: u64,
) -> Option<T> {
    let mut chosen = None;
    for (entity, maybe_id) in candidates {
        if maybe_id.is_some_and(|id| id == your_id) {
            return Some(*entity);
        }
        chosen.get_or_insert(*entity);
    }
    chosen
}

/// The frame being applied this update: moved out of
/// [`PendingServerSnapshotFrame`] by `SnapshotApply::Begin`, read (and its
/// fields taken) by the later stages, cleared by `SnapshotApply::Finish`.
#[derive(Resource, Default)]
pub(in crate::net) struct StagedSnapshot {
    data: Option<PendingSnapshotData>,
    /// Which entity stages still run; `Finish` reports it as the outcome.
    gate: ApplyOutcome,
    /// What `LocalPlayer` did to the local hero; `Finish` reports it.
    local: LocalHeroApply,
}

/// How far snapshot application got for one snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// Every stage ran.
    #[default]
    Full,
    /// Prematch Draft: the heroes were despawned and no other world entity
    /// (projectile, structure, minion, neutral) was touched.
    Draft,
    /// The server lists the local hero, but no hero exists, no team is
    /// selected and no join is committed: the local spawn, remote players and
    /// world entities were skipped.
    LocalPending,
}

/// What the `LocalPlayer` stage did to the local hero for one snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LocalHeroApply {
    /// No hero state was applied: the snapshot does not list the local hero,
    /// or the spawn waits for a team or a committed join (`LocalPending`).
    #[default]
    Unchanged,
    /// The existing hero took the server's state. `corrected`: its transform
    /// snapped to the server position; `dashed`: a new dash was acknowledged
    /// (which always snaps).
    Updated {
        entity: Entity,
        corrected: bool,
        dashed: bool,
    },
    /// The hero was spawned at the server `position` on the server-assigned
    /// `team`, and the camera locked on it.
    Spawned {
        entity: Entity,
        position: Vec3,
        team: Team,
    },
    /// The Draft gate despawned the local hero.
    Cleared,
}

/// Written by `SnapshotApply::Finish` once per applied snapshot, after every
/// stage (and their Commands) ran. Session and world resources are already
/// updated when it is read.
#[derive(Message, Clone, Debug)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "no reader yet: the camera slice (15f) and QA frame loops are the first"
    )
)]
pub struct SnapshotApplied {
    pub meta: SnapshotMeta,
    pub your_id: u64,
    pub round: Option<RoundId>,
    pub outcome: ApplyOutcome,
    pub local: LocalHeroApply,
}

/// Snapshot application as chained stages, each a member of
/// `ClientNetPipeline::ApplySnapshot` (so every `.after(ApplySnapshot)`
/// reader still sees the whole application), followed by the session-event
/// flush. The stages are chained here for standalone test apps, while
/// `configure_network_pipeline` attaches the stage sets to the parent set.
pub(in crate::net) fn snapshot_apply_systems() -> ScheduleConfigs<ScheduleSystem> {
    (
        begin_snapshot_apply.in_set(SnapshotApply::Begin),
        apply_snapshot_session
            .run_if(snapshot_staged)
            .in_set(SnapshotApply::Session),
        apply_snapshot_resources
            .run_if(snapshot_staged)
            .in_set(SnapshotApply::Resources),
        apply_snapshot_local_player
            .run_if(snapshot_staged)
            .in_set(SnapshotApply::LocalPlayer),
        apply_snapshot_remote_players
            .run_if(world_stages_open)
            .in_set(SnapshotApply::RemotePlayers),
        apply_snapshot_projectiles
            .run_if(world_stages_open)
            .in_set(SnapshotApply::Projectiles),
        apply_snapshot_structures
            .run_if(world_stages_open)
            .in_set(SnapshotApply::Structures),
        apply_snapshot_minions
            .run_if(world_stages_open)
            .in_set(SnapshotApply::Minions),
        apply_snapshot_neutrals
            .run_if(world_stages_open)
            .in_set(SnapshotApply::Neutrals),
        finish_snapshot_apply
            .run_if(snapshot_staged)
            .in_set(SnapshotApply::Finish),
        flush_session_events.in_set(ClientNetPipeline::ApplySnapshot),
    )
        .chain()
}

fn snapshot_staged(staged: Res<StagedSnapshot>) -> bool {
    staged.data.is_some()
}

/// The stages after `LocalPlayer` run only while neither the Draft gate nor
/// the uncommitted-local-hero gate closed them. The condition is evaluated
/// when the stage is reached, after `LocalPlayer` set the gate.
fn world_stages_open(staged: Res<StagedSnapshot>) -> bool {
    staged.data.is_some() && staged.gate == ApplyOutcome::Full
}

fn begin_snapshot_apply(
    mut pending: ResMut<PendingServerSnapshotFrame>,
    mut staged: ResMut<StagedSnapshot>,
) {
    staged.data = pending.frame.take();
    staged.gate = ApplyOutcome::Full;
    staged.local = LocalHeroApply::Unchanged;
}

fn apply_snapshot_session(staged: Res<StagedSnapshot>, mut client_session: ResMut<ClientSession>) {
    let Some(data) = staged.data.as_ref() else {
        return;
    };
    if client_session.state != ClientConnectionState::Connected {
        client_session.state = ClientConnectionState::Connected;
        client_session.waiting_since = None;
        client_session.outbox.push(SessionEvent::Connected);
    }
    client_session.last_qualifying_snapshot_wall = Some(data.wall_time);
    if client_session.join_confirmed() && !client_session.announced_join {
        client_session.announced_join = true;
        client_session.outbox.push(SessionEvent::Joined {
            your_id: data.your_id,
        });
    }
}

fn apply_snapshot_resources(
    mut staged: ResMut<StagedSnapshot>,
    mut client_session: ResMut<ClientSession>,
    mut network_state: ResMut<NetworkState>,
    mut game_state_snapshot: ResMut<GameStateSnapshot>,
    mut team_selection: ResMut<TeamSelection>,
) {
    let StagedSnapshot { data, gate, .. } = &mut *staged;
    let Some(data) = data.as_mut() else {
        return;
    };
    let your_id = data.your_id;
    let meta = data.meta;

    network_state.local_id = Some(your_id);
    game_state_snapshot.your_id = your_id;
    game_state_snapshot.skill_effects = std::mem::take(&mut data.skill_effects);
    game_state_snapshot.prematch = data.prematch.take();
    game_state_snapshot.match_mode = std::mem::take(&mut data.match_mode);
    game_state_snapshot.geometry_id = std::mem::take(&mut data.geometry_id);
    game_state_snapshot.map_profile = std::mem::take(&mut data.map_profile);
    game_state_snapshot.meta = meta;
    game_state_snapshot.state = std::mem::take(&mut data.game_state);
    game_state_snapshot.rematch_in_secs = data.rematch_in_secs;
    game_state_snapshot.team_buffs = std::mem::take(&mut data.team_buffs);
    game_state_snapshot.combat_events = std::mem::take(&mut data.combat_events);
    game_state_snapshot.scoreboard = data.scoreboard.take();
    game_state_snapshot.sandbox = data.sandbox.take();
    game_state_snapshot.debug_access = data.debug_access.take();
    game_state_snapshot.forest_pickups = std::mem::take(&mut data.forest_pickups);
    game_state_snapshot.vision = data.vision.take();

    // Zero ids have no round; a reconnect to the same round is no change.
    if let Some(current) = RoundId::from_meta(&meta) {
        if let Some(previous) = network_state.last_round
            && previous != current
        {
            client_session
                .outbox
                .push(SessionEvent::RoundChanged { previous, current });
        }
        network_state.last_round = Some(current);
    }

    // Reconnect uses the accepted draft loadout, never a stale pre-search choice.
    if let Some(own) = game_state_snapshot
        .prematch
        .as_ref()
        .and_then(|draft| draft.players.iter().find(|p| p.player_id == your_id))
    {
        // Compare first: every write marks `TeamSelection` changed and the
        // settings file is rewritten on each change, so an unchanged draft
        // row (sent up to 20 times a second) must not touch it.
        let skin = own.avatar.as_deref().filter(|slug| {
            *slug != own.hero_class.default_avatar_slug()
                && crate::team::combat_avatar_available(own.hero_class, slug)
        });
        let differs = team_selection.character != own.character
            || team_selection.hero_class != own.hero_class
            || team_selection.avatar.as_deref() != skin
            || own
                .sprite_character
                .as_ref()
                .is_some_and(|sprite| *sprite != team_selection.sprite_character);
        if differs {
            team_selection.character = own.character;
            team_selection.pick_class(own.hero_class);
            team_selection.avatar = skin.map(str::to_owned);
            if let Some(sprite) = &own.sprite_character {
                team_selection.sprite_character = sprite.clone();
            }
        }
        if let Some(join) = client_session.last_join.as_mut() {
            // Draft snapshots describe the current match, including automatic
            // replacements. Only acknowledged player input saves a preference.
            join.handheld = crate::team::handheld_for_class(&own.handheld, own.hero_class);
            join.character = own.character;
            join.hero_class = own.hero_class;
            join.avatar = own.avatar.clone();
            join.sprite_character = own.sprite_character.clone();
            join.team = own.team.into();
        }
    }
    // The Draft roster is not final: `LocalPlayer` only clears the heroes.
    if game_state_snapshot
        .prematch
        .as_ref()
        .is_some_and(|p| p.phase == shared::prematch::PrematchPhase::Draft)
    {
        *gate = ApplyOutcome::Draft;
    }
}

fn finish_snapshot_apply(
    mut staged: ResMut<StagedSnapshot>,
    mut applied: MessageWriter<SnapshotApplied>,
) {
    let Some(data) = staged.data.take() else {
        return;
    };
    let outcome = std::mem::take(&mut staged.gate);
    let local = std::mem::take(&mut staged.local);
    applied.write(SnapshotApplied {
        meta: data.meta,
        your_id: data.your_id,
        round: RoundId::from_meta(&data.meta),
        outcome,
        local,
    });
}

/// The components every local hero spawns with, whatever its presentation
/// (2D sprite, 3D scene or mesh fallback); the caller adds the transform and
/// the presentation's own components.
fn local_hero_components(state: &PlayerState, your_id: u64) -> impl Bundle {
    (
        Player,
        PlayerBody,
        VerticalVelocity::default(),
        Team::from(state.team),
        (
            NetworkPlayerId(your_id),
            NetworkCharacterChoice(state.character),
            NetworkAvatar(state.avatar.clone()),
            NetworkSpriteCharacter(state.sprite_character.clone()),
            PlayerCosmeticAction::from(state),
            PlayerActionFacing::from(state),
            AuthoritativePlayerYaw(state.yaw),
            PlayerHandheld(state.handheld.clone()),
            NetworkHeroClass(state.hero_class),
            PlayerLoadout(state.loadout.clone()),
            crate::supporter::NetworkSupporterAura(state.supporter_aura),
        ),
        player_state_to_combat_stats(state),
        player_state_to_progression(state),
        player_state_to_equipment(state),
        (
            PlayerBasicAttackCooldown::from(state),
            PlayerSkillCooldowns::from(state),
            PlayerUtility::from(state),
        ),
        Name::new("Player"),
    )
}

/// `SnapshotApply::LocalPlayer`. During Draft it despawns every hero, local
/// and remote, and the world stages stay closed. Otherwise it keeps exactly
/// one local `Player`, applies the server's state to it (dash
/// acknowledgement, position correction) or spawns it and locks the camera
/// on it; a listed local hero without a team or a committed join closes the
/// gate (`LocalPending`) instead of spawning.
fn apply_snapshot_local_player(
    mut commands: Commands,
    mut staged: ResMut<StagedSnapshot>,
    client_session: Res<ClientSession>,
    mut network_state: ResMut<NetworkState>,
    local_player_query: Query<
        (Entity, Option<&NetworkPlayerId>, Option<&PlayerUtility>),
        With<Player>,
    >,
    mut local_transforms: Query<&mut Transform, (With<Player>, Without<MainCamera>)>,
    mut camera_transforms: Query<&mut Transform, (With<MainCamera>, Without<Player>)>,
    action_query: Query<Option<&PlayerCosmeticAction>>,
    player_assets: Res<PlayerAssets>,
    map_layout: Res<MapLayout>,
    mut models: PlayerModelResolver,
    mut cam_state: ResMut<CameraState>,
    mut team_selection: ResMut<TeamSelection>,
    visual_mode: Res<PlayerVisualMode>,
    mut utility_vfx: MessageWriter<crate::game_vfx::UtilityVfx>,
    debug_toggles: Res<DebugToggles>,
) {
    let StagedSnapshot { data, gate, local } = &mut *staged;
    let Some(data) = data.as_ref() else {
        return;
    };
    let meta = data.meta;
    let your_id = data.your_id;

    // Spawn the final roster only once frozen; redraft discards old models.
    if *gate == ApplyOutcome::Draft {
        for (entity, _, _) in &local_player_query {
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .despawn();
            *local = LocalHeroApply::Cleared;
        }
        for (_, entity) in network_state.remote_players.drain() {
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .despawn();
        }
        return;
    }
    let local_player_state = data.players.iter().find(|player| player.id == your_id);
    let local_players = local_player_query
        .iter()
        .map(|(entity, maybe_id, _)| (entity, maybe_id.map(|id| id.0)))
        .collect::<Vec<_>>();
    // IMPORTANT: we must tolerate temporary duplication of `Player` entities (e.g. during loading /
    // restart races). Many gameplay systems use `Query::single()` and will break if we allow >1.
    let chosen_local = choose_authoritative_local_player(&local_players, your_id);

    if let Some(local_entity) = chosen_local {
        // Keep exactly one local `Player` alive to avoid `single()` query failures.
        for &(entity, maybe_id) in &local_players {
            if entity == local_entity {
                continue;
            }
            // If this extra player happens to have our id, prefer the chosen one anyway and despawn.
            if maybe_id.is_some_and(|id| id == your_id) {
                warn!("Found duplicate local Player for id={your_id}; despawning extra entity");
            }
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .despawn();
        }

        // Always ensure the local player is tagged with the server-provided id.
        commands
            .entity(local_entity)
            .insert(NetworkPlayerId(your_id));

        // Only apply character/team/stats once we actually have a state entry for our id.
        // Otherwise we'd oscillate between the locally selected character and the server default.
        if let Some(local_player_state) = local_player_state {
            let recalled = local_player_query
                .get(local_entity)
                .ok()
                .and_then(|(_, _, u)| u)
                .is_some_and(|u| {
                    local_player_state.utility.recall_sequence > u.state.recall_sequence
                });
            commands.entity(local_entity).insert((
                Team::from(local_player_state.team),
                player_state_to_combat_stats(local_player_state),
                NetworkCharacterChoice(local_player_state.character),
                NetworkAvatar(local_player_state.avatar.clone()),
                NetworkSpriteCharacter(local_player_state.sprite_character.clone()),
                NetworkHeroClass(local_player_state.hero_class),
                PlayerLoadout(local_player_state.loadout.clone()),
                crate::supporter::NetworkSupporterAura(local_player_state.supporter_aura),
                player_state_to_progression(local_player_state),
                player_state_to_equipment(local_player_state),
                (
                    PlayerBasicAttackCooldown::from(local_player_state),
                    PlayerSkillCooldowns::from(local_player_state),
                    PlayerUtility::from(local_player_state),
                ),
            ));
            commands.entity(local_entity).insert((
                PlayerActionFacing::from(local_player_state),
                AuthoritativePlayerYaw(local_player_state.yaw),
                PlayerHandheld(local_player_state.handheld.clone()),
            ));
            let next_action = PlayerCosmeticAction::from(local_player_state);
            if action_query.get(local_entity).ok().flatten().copied() != Some(next_action) {
                commands.entity(local_entity).insert(next_action);
            }
            network_state.local_team = Some(local_player_state.team.into());

            let server_translation = Vec3::new(
                local_player_state.x,
                local_player_state.y,
                local_player_state.z,
            );
            let dash_accepted =
                accept_dash_ack(&mut network_state.local_dash_ack, meta, local_player_state);
            if dash_accepted {
                commands
                    .entity(local_entity)
                    .remove::<(
                        crate::player::MovementTarget,
                        crate::player::MovementRoute,
                        crate::player::Jumping,
                    )>()
                    .insert(VerticalVelocity::default());
            }
            let mut corrected = false;
            if let Ok(mut local_transform) = local_transforms.get_mut(local_entity) {
                // Snap on meaningful server corrections (first team spawn, respawn, etc.).
                // While speed-boosting, the local player legitimately leads the last
                // server-acked position further, so widen the threshold to avoid
                // rubber-banding the boosted movement.
                let snap_distance = if debug_toggles.speed_boost {
                    LOCAL_SNAP_DISTANCE * DEBUG_SPEED_MULTIPLIER
                } else {
                    LOCAL_SNAP_DISTANCE
                };
                if dash_accepted && !recalled {
                    utility_vfx.write(crate::game_vfx::UtilityVfx::Dash {
                        actor: your_id,
                        from: local_transform.translation,
                        to: server_translation,
                        seed: local_player_state.utility.dash_sequence,
                    });
                }
                if dash_accepted
                    || local_transform
                        .translation
                        .distance_squared(server_translation)
                        > snap_distance * snap_distance
                {
                    local_transform.translation = server_translation;
                    local_transform.rotation = Quat::from_rotation_y(local_player_state.yaw);
                    corrected = true;
                }
            }
            *local = LocalHeroApply::Updated {
                entity: local_entity,
                corrected,
                dashed: dash_accepted,
            };
        }
    } else if let Some(local_player_state) = local_player_state {
        // Spawn only after the local join was committed (a team was picked).
        // Snapshots list joined players only, so our presence in the list is
        // the server's join ack. The server may have assigned a different
        // team than requested (release-mode balancing) - adopt it as truth.
        if data.selected_team_for_spawn.is_none() && !client_session.has_committed_join() {
            *gate = ApplyOutcome::LocalPending;
            return;
        }
        let assigned_team = Team::from(local_player_state.team);
        if team_selection.team != Some(assigned_team) {
            info!(
                "Server assigned team {} (matchmaking)",
                assigned_team.as_str()
            );
            team_selection.team = Some(assigned_team);
        }
        let spawn = Vec3::new(
            local_player_state.x,
            local_player_state.y,
            local_player_state.z,
        );
        let (local_scene, local_gltf) = if *visual_mode == PlayerVisualMode::Models3d {
            models.resolve(
                local_player_state.character,
                local_player_state.avatar.as_deref(),
            )
        } else {
            (None, None)
        };
        let hero = local_hero_components(local_player_state, your_id);
        let entity = if *visual_mode == PlayerVisualMode::Sprite2d {
            commands
                .spawn((
                    Transform::from_translation(spawn),
                    Visibility::default(),
                    hero,
                ))
                .id()
        } else if let Some(scene_handle) = local_scene {
            let mut entity_commands = commands.spawn((
                WorldAssetRoot(scene_handle),
                Transform {
                    translation: spawn,
                    rotation: Quat::IDENTITY,
                    scale: Vec3::splat(1.0),
                },
                GlobalTransform::default(),
                Visibility::default(),
                NormalizeModelScale::for_player_model(),
                hero,
            ));
            if let Some(gltf) = local_gltf {
                entity_commands.insert(ModelScaleSource {
                    gltf,
                    key: model_scale_key(
                        local_player_state.character,
                        local_player_state.avatar.as_deref(),
                    ),
                });
            }
            entity_commands.id()
        } else {
            commands
                .spawn((
                    Mesh3d(player_assets.mesh.clone()),
                    MeshMaterial3d(player_assets.material.clone()),
                    Transform::from_translation(spawn),
                    hero,
                ))
                .id()
        };

        network_state.local_team = Some(local_player_state.team.into());
        accept_dash_ack(&mut network_state.local_dash_ack, meta, local_player_state);
        if let Ok(mut camera_transform) = camera_transforms.single_mut() {
            initialize_match_camera(
                &mut camera_transform,
                &mut cam_state,
                match_spawn_layout(*map_layout, &client_session),
                spawn,
                assigned_team,
                *visual_mode,
            );
        }
        *local = LocalHeroApply::Spawned {
            entity,
            position: spawn,
            team: assigned_team,
        };
    }
}

/// `SnapshotApply::RemotePlayers` (open gate only): moves every listed
/// remote hero (a teleport and a dash VFX for a new dash) or spawns it, and
/// despawns the ones the snapshot no longer lists.
fn apply_snapshot_remote_players(
    mut commands: Commands,
    staged: Res<StagedSnapshot>,
    mut network_state: ResMut<NetworkState>,
    mut remote_query: Query<
        (&mut RemotePlayerInterpolation, Option<&PlayerUtility>),
        With<RemotePlayer>,
    >,
    action_query: Query<Option<&PlayerCosmeticAction>>,
    player_assets: Res<PlayerAssets>,
    mut models: PlayerModelResolver,
    visual_mode: Res<PlayerVisualMode>,
    mut utility_vfx: MessageWriter<crate::game_vfx::UtilityVfx>,
) {
    let Some(data) = staged.data.as_ref() else {
        return;
    };
    let your_id = data.your_id;
    let snapshot_wall_time = data.wall_time;
    let mut seen_remote_ids = HashSet::new();

    for player in &data.players {
        if player.id == your_id {
            continue;
        }
        seen_remote_ids.insert(player.id);

        if let Some(entity) = network_state.remote_players.get(&player.id).copied() {
            if let Ok((mut interpolation, utility)) = remote_query.get_mut(entity) {
                let translation = Vec3::new(player.x, player.y, player.z);
                let rotation = Quat::from_rotation_y(player.yaw);
                let dashed =
                    utility.is_some_and(|u| player.utility.dash_sequence > u.state.dash_sequence);
                if dashed {
                    if let Some(from) = interpolation.latest_translation().filter(|_| {
                        utility.is_none_or(|u| {
                            player.utility.recall_sequence == u.state.recall_sequence
                        })
                    }) {
                        utility_vfx.write(crate::game_vfx::UtilityVfx::Dash {
                            actor: player.id,
                            from,
                            to: translation,
                            seed: player.id << 16 | player.utility.dash_sequence,
                        });
                    }
                    interpolation.teleport(translation, rotation, snapshot_wall_time);
                } else {
                    interpolation.push(translation, rotation, snapshot_wall_time);
                }
            }
            commands.entity(entity).insert((
                NetworkPlayerId(player.id),
                NetworkBot(player.is_bot),
                Team::from(player.team),
                NetworkCharacterChoice(player.character),
                NetworkAvatar(player.avatar.clone()),
                NetworkSpriteCharacter(player.sprite_character.clone()),
                NetworkHeroClass(player.hero_class),
                PlayerLoadout(player.loadout.clone()),
                (
                    PlayerActionFacing::from(player),
                    AuthoritativePlayerYaw(player.yaw),
                    PlayerHandheld(player.handheld.clone()),
                ),
                crate::supporter::NetworkSupporterAura(player.supporter_aura),
                player_state_to_combat_stats(player),
                player_state_to_progression(player),
                player_state_to_equipment(player),
                (
                    PlayerBasicAttackCooldown::from(player),
                    PlayerSkillCooldowns::from(player),
                    PlayerUtility::from(player),
                ),
            ));
            let next_action = PlayerCosmeticAction::from(player);
            if action_query.get(entity).ok().flatten().copied() != Some(next_action) {
                commands.entity(entity).insert(next_action);
            }
            continue;
        }

        let (scene_handle, gltf_handle) = if *visual_mode == PlayerVisualMode::Models3d {
            models.resolve(player.character, player.avatar.as_deref())
        } else {
            (None, None)
        };
        let mesh_handle = player_assets.mesh.clone();
        let material_handle = player_assets.material.clone();
        let spawn_translation = Vec3::new(player.x, player.y, player.z);
        let spawn_rotation = Quat::from_rotation_y(player.yaw);
        let mut entity_commands = commands.spawn((
            Transform::from_translation(spawn_translation).with_rotation(spawn_rotation),
            Visibility::default(),
            RemotePlayer,
            PlayerBody,
            Team::from(player.team),
            NetworkPlayerId(player.id),
            NetworkCharacterChoice(player.character),
            NetworkAvatar(player.avatar.clone()),
            NetworkSpriteCharacter(player.sprite_character.clone()),
            PlayerCosmeticAction::from(player),
            (
                NetworkHeroClass(player.hero_class),
                PlayerLoadout(player.loadout.clone()),
                (
                    PlayerActionFacing::from(player),
                    AuthoritativePlayerYaw(player.yaw),
                    PlayerHandheld(player.handheld.clone()),
                ),
            ),
            player_state_to_combat_stats(player),
            player_state_to_progression(player),
            RemotePlayerInterpolation::new(spawn_translation, spawn_rotation, snapshot_wall_time),
            Name::new(format!("RemotePlayer-{}", player.id)),
        ));
        entity_commands.insert((
            NetworkBot(player.is_bot),
            crate::supporter::NetworkSupporterAura(player.supporter_aura),
            player_state_to_equipment(player),
            (
                PlayerBasicAttackCooldown::from(player),
                PlayerSkillCooldowns::from(player),
                PlayerUtility::from(player),
            ),
        ));
        if *visual_mode == PlayerVisualMode::Models3d {
            entity_commands.insert(NormalizeModelScale::for_player_model());
            if let Some(gltf) = gltf_handle {
                entity_commands.insert(ModelScaleSource {
                    gltf,
                    key: model_scale_key(player.character, player.avatar.as_deref()),
                });
            }
            entity_commands.with_children(|parent| {
                if let Some(scene_handle) = scene_handle {
                    parent.spawn((
                        WorldAssetRoot(scene_handle),
                        Transform::default(),
                        Visibility::default(),
                    ));
                } else {
                    parent.spawn((
                        Mesh3d(mesh_handle),
                        MeshMaterial3d(material_handle),
                        Transform::default(),
                        Visibility::default(),
                    ));
                }
            });
        }
        let entity = entity_commands.id();

        network_state.remote_players.insert(player.id, entity);
    }

    let stale_ids = network_state
        .remote_players
        .keys()
        .copied()
        .filter(|id| !seen_remote_ids.contains(id))
        .collect::<Vec<_>>();

    for player_id in stale_ids {
        if let Some(entity) = network_state.remote_players.remove(&player_id) {
            if remote_query.get(entity).is_ok() {
                commands
                    .entity(entity)
                    .despawn_related::<Children>()
                    .despawn();
            }
        }
    }
}

/// `SnapshotApply::Projectiles` (open gate only).
fn apply_snapshot_projectiles(
    mut commands: Commands,
    staged: Res<StagedSnapshot>,
    mut network_state: ResMut<NetworkState>,
    mut transforms: Query<&mut Transform, With<NetworkProjectile>>,
    projectile_query: Query<&NetworkProjectile>,
) {
    let Some(data) = staged.data.as_ref() else {
        return;
    };
    let mut seen_projectile_ids = HashSet::new();
    for projectile in &data.projectiles {
        seen_projectile_ids.insert(projectile.id);

        if let Some(entity) = network_state.projectiles.get(&projectile.id).copied() {
            if let Ok(mut transform) = transforms.get_mut(entity) {
                transform.translation = Vec3::new(projectile.x, projectile.y, projectile.z);
            }
            commands
                .entity(entity)
                .insert(network_projectile(projectile));
            continue;
        }

        let entity = commands
            .spawn((
                Transform::from_xyz(projectile.x, projectile.y, projectile.z),
                Visibility::default(),
                network_projectile(projectile),
                Name::new(format!("Projectile-{}", projectile.id)),
            ))
            .id();
        network_state.projectiles.insert(projectile.id, entity);
    }

    let stale_projectile_ids = network_state
        .projectiles
        .keys()
        .copied()
        .filter(|id| !seen_projectile_ids.contains(id))
        .collect::<Vec<_>>();
    for projectile_id in stale_projectile_ids {
        if let Some(entity) = network_state.projectiles.remove(&projectile_id) {
            if projectile_query.get(entity).is_ok() {
                commands
                    .entity(entity)
                    .despawn_related::<Children>()
                    .despawn();
            }
        }
    }
}

/// `SnapshotApply::Structures` (open gate only).
fn apply_snapshot_structures(
    mut commands: Commands,
    staged: Res<StagedSnapshot>,
    mut network_state: ResMut<NetworkState>,
    mut transforms: Query<&mut Transform, With<NetworkStructure>>,
    structure_query: Query<&NetworkStructure>,
) {
    let Some(data) = staged.data.as_ref() else {
        return;
    };
    let mut seen_structure_ids = HashSet::new();
    for structure in &data.structures {
        seen_structure_ids.insert(structure.id);

        if let Some(entity) = network_state.structures.get(&structure.id).copied() {
            if let Ok(mut transform) = transforms.get_mut(entity) {
                transform.translation = Vec3::new(structure.x, structure.y, structure.z);
            }
            commands.entity(entity).insert((
                StructureKind::from(structure.kind),
                Team::from(structure.team),
                NetworkStructureId(structure.id),
                NetworkStructureProtected(structure.protected),
                NetworkStructureAttackRange(structure.attack_range),
                NetworkMapStructure::from(structure),
                structure_state_to_combat_stats(structure),
            ));
            continue;
        }

        let entity_commands = commands.spawn((
            Transform::from_xyz(structure.x, structure.y, structure.z),
            Visibility::default(),
            NetworkStructure,
            NetworkStructureId(structure.id),
            NetworkStructureProtected(structure.protected),
            NetworkStructureAttackRange(structure.attack_range),
            NetworkMapStructure::from(structure),
            StructureKind::from(structure.kind),
            Team::from(structure.team),
            structure_state_to_combat_stats(structure),
            Name::new(format!("Structure-{}", structure.id)),
        ));
        let entity = entity_commands.id();

        network_state.structures.insert(structure.id, entity);
    }

    let stale_structure_ids = network_state
        .structures
        .keys()
        .copied()
        .filter(|id| !seen_structure_ids.contains(id))
        .collect::<Vec<_>>();
    for structure_id in stale_structure_ids {
        if let Some(entity) = network_state.structures.remove(&structure_id) {
            if structure_query.get(entity).is_ok() {
                commands
                    .entity(entity)
                    .despawn_related::<Children>()
                    .despawn();
            }
        }
    }
}

/// `SnapshotApply::Minions` (open gate only).
fn apply_snapshot_minions(
    mut commands: Commands,
    staged: Res<StagedSnapshot>,
    mut network_state: ResMut<NetworkState>,
    transforms: Query<&Transform, With<NetworkMinion>>,
    minion_query: Query<&NetworkMinion>,
    visual_mode: Res<PlayerVisualMode>,
) {
    let Some(data) = staged.data.as_ref() else {
        return;
    };
    let mut seen_minion_ids = HashSet::new();
    for minion in &data.minions {
        seen_minion_ids.insert(minion.id);
        let target_translation = Vec3::new(minion.x, minion.y, minion.z);
        let target_rotation = Quat::from_rotation_y(minion.yaw);

        if let Some(entity) = network_state.minions.get(&minion.id).copied() {
            if let Ok(transform) = transforms.get(entity) {
                let interpolation = NetEntityInterpolation {
                    from_translation: transform.translation,
                    to_translation: target_translation,
                    from_rotation: transform.rotation,
                    to_rotation: target_rotation,
                    elapsed: 0.0,
                    duration: UPDATE_INTERVAL_SECONDS.max(0.001),
                };
                commands.entity(entity).insert(interpolation);
            }
            commands.entity(entity).insert((
                NetworkMinionId(minion.id),
                Team::from(minion.team),
                minion_state_to_combat_stats(minion),
                NetworkMinionBrainState(minion.state),
                NetworkMinionKind(minion.kind),
                NetworkMinionAction(minion.attack_sequence),
            ));
            continue;
        }

        let mut entity_commands = commands.spawn((
            Transform::from_translation(target_translation).with_rotation(target_rotation),
            Visibility::default(),
            NetworkMinion,
            NetworkMinionId(minion.id),
            NetworkMinionBrainState(minion.state),
            NetworkMinionKind(minion.kind),
            NetworkMinionAction(minion.attack_sequence),
            NetEntityInterpolation {
                from_translation: target_translation,
                to_translation: target_translation,
                from_rotation: target_rotation,
                to_rotation: target_rotation,
                elapsed: UPDATE_INTERVAL_SECONDS,
                duration: UPDATE_INTERVAL_SECONDS.max(0.001),
            },
            Team::from(minion.team),
            minion_state_to_combat_stats(minion),
            Name::new(format!("Minion-{}-{:?}", minion.id, minion.lane)),
        ));
        if *visual_mode == PlayerVisualMode::Models3d {
            // Original procedural meshes attach once in MinionVisualsPlugin.
            entity_commands.insert(NormalizeModelScale::scaled_by(MINION_MODEL_HEIGHT_SCALE));
        }
        let entity = entity_commands.id();
        network_state.minions.insert(minion.id, entity);
    }

    let stale_minion_ids = network_state
        .minions
        .keys()
        .copied()
        .filter(|id| !seen_minion_ids.contains(id))
        .collect::<Vec<_>>();
    for minion_id in stale_minion_ids {
        if let Some(entity) = network_state.minions.remove(&minion_id) {
            if minion_query.get(entity).is_ok() {
                commands
                    .entity(entity)
                    .despawn_related::<Children>()
                    .despawn();
            }
        }
    }
}

/// `SnapshotApply::Neutrals` (open gate only): jungle camps and bosses.
fn apply_snapshot_neutrals(
    mut commands: Commands,
    staged: Res<StagedSnapshot>,
    mut network_state: ResMut<NetworkState>,
    transforms: Query<&Transform, With<NetworkNeutral>>,
    neutral_query: Query<&NetworkNeutral>,
) {
    let Some(data) = staged.data.as_ref() else {
        return;
    };
    let mut seen_neutral_ids = HashSet::new();
    for neutral in &data.neutrals {
        seen_neutral_ids.insert(neutral.id);
        let target_translation = Vec3::new(neutral.x, neutral.y, neutral.z);
        let target_rotation = Quat::from_rotation_y(neutral.yaw);

        if let Some(entity) = network_state.neutrals.get(&neutral.id).copied() {
            if let Ok(transform) = transforms.get(entity) {
                let interpolation = NetEntityInterpolation {
                    from_translation: transform.translation,
                    to_translation: target_translation,
                    from_rotation: transform.rotation,
                    to_rotation: target_rotation,
                    elapsed: 0.0,
                    duration: UPDATE_INTERVAL_SECONDS.max(0.001),
                };
                commands.entity(entity).insert(interpolation);
            }
            commands.entity(entity).insert((
                NetworkNeutralId(neutral.id),
                NetworkNeutralCampType(neutral.camp_type),
                neutral_state_to_combat_stats(neutral),
                NeutralAiStateTag(neutral.ai_state),
            ));
            continue;
        }

        let base_components = (
            Transform::from_translation(target_translation).with_rotation(target_rotation),
            Visibility::default(),
            NetworkNeutral,
            NetworkNeutralId(neutral.id),
            NetworkNeutralCampType(neutral.camp_type),
            NetEntityInterpolation {
                from_translation: target_translation,
                to_translation: target_translation,
                from_rotation: target_rotation,
                to_rotation: target_rotation,
                elapsed: UPDATE_INTERVAL_SECONDS,
                duration: UPDATE_INTERVAL_SECONDS.max(0.001),
            },
            neutral_state_to_combat_stats(neutral),
            NeutralAiStateTag(neutral.ai_state),
        );

        // Bosses and ordinary camps attach their role-specific visuals independently.
        let entity = if neutral.camp_type.is_boss() {
            commands
                .spawn((
                    base_components,
                    BossVisual {
                        camp_type: neutral.camp_type,
                    },
                    Name::new(format!(
                        "Boss-{}-{}",
                        neutral.id,
                        crate::bosses::boss_name_id(neutral.camp_type)
                    )),
                ))
                .id()
        } else {
            commands
                .spawn((
                    base_components,
                    Name::new(format!("Neutral-{}", neutral.id)),
                ))
                .id()
        };
        network_state.neutrals.insert(neutral.id, entity);
    }

    let stale_neutral_ids = network_state
        .neutrals
        .keys()
        .copied()
        .filter(|id| !seen_neutral_ids.contains(id))
        .collect::<Vec<_>>();
    for neutral_id in stale_neutral_ids {
        if let Some(entity) = network_state.neutrals.remove(&neutral_id) {
            if neutral_query.get(entity).is_ok() {
                commands
                    .entity(entity)
                    .despawn_related::<Children>()
                    .despawn();
            }
        }
    }
}

fn player_state_to_combat_stats(player: &PlayerState) -> CombatStats {
    CombatStats {
        hp: player.hp,
        max_hp: player.max_hp.max(1.0),
        mana: player.mana,
        max_mana: player.max_mana.max(1.0),
    }
}

fn player_state_to_equipment(player: &PlayerState) -> PlayerEquipment {
    PlayerEquipment {
        gold: player.gold,
        inventory: player.inventory.clone(),
        item_bonuses: player.item_bonuses,
        shop_available: player.shop_available,
        last_purchase: player.last_purchase.clone(),
    }
}

fn player_state_to_progression(player: &PlayerState) -> PlayerProgression {
    PlayerProgression {
        sandbox_unlocked: None,
        level: player.level.max(1),
        xp: player.xp,
        next_level_xp: player.next_level_xp,
        skill_points: player.skill_points,
        ranks: player.ranks,
    }
}

fn structure_state_to_combat_stats(structure: &StructureState) -> CombatStats {
    CombatStats {
        hp: structure.hp,
        max_hp: structure.max_hp.max(1.0),
        mana: 0.0,
        max_mana: 1.0,
    }
}

fn minion_state_to_combat_stats(minion: &MinionState) -> CombatStats {
    CombatStats {
        hp: minion.hp,
        max_hp: minion.max_hp.max(1.0),
        mana: 0.0,
        max_mana: 1.0,
    }
}

fn neutral_state_to_combat_stats(neutral: &NeutralState) -> CombatStats {
    CombatStats {
        hp: neutral.hp,
        max_hp: neutral.max_hp.max(1.0),
        mana: 0.0,
        max_mana: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::session::{TeardownQueries, TeardownReason, perform_network_teardown};
    use crate::net::test_fixtures::*;
    use crate::net::transport::forward_complete_server_datagram;
    use serde_json::json;

    #[test]
    fn utility_snapshot_defaults_and_dash_ack_force_even_short_reconciliation_once() {
        let mut player: PlayerState =
            serde_json::from_value(json!({"id":1,"x":0.0,"y":0.5,"z":0.0,"yaw":0.0})).unwrap();
        assert_eq!(PlayerUtility::from(&player), PlayerUtility::default());
        let meta = SnapshotMeta::new(4, 8, 1);
        let mut previous = None;
        assert!(!accept_dash_ack(&mut previous, meta, &player));
        player.x = 0.25; // well below the normal 4-unit reconciliation threshold
        player.utility.dash_sequence = 1;
        assert!(accept_dash_ack(&mut previous, meta, &player));
        assert!(!accept_dash_ack(&mut previous, meta, &player));
        assert!(accept_dash_ack(
            &mut previous,
            SnapshotMeta::new(4, 9, 1),
            &player
        ));
        player.utility.dash_sequence = 0;
        assert!(!accept_dash_ack(
            &mut previous,
            SnapshotMeta::new(4, 10, 1),
            &player
        ));
        player.utility.haste_active_secs = shared::utility::HASTE_DURATION_SECS;
        assert_eq!(
            PlayerUtility::from(&player).state.movement_multiplier(),
            1.4
        );
    }

    #[test]
    fn team_vision_omission_despawns_visual_tree_and_reacquires_once() {
        let (mut app, incoming) = snapshot_app();
        incoming.send(team_vision_snapshot(1, true, false)).unwrap();
        app.update();
        let local = network_hero_entity(&mut app, 1);
        let ally = network_hero_entity(&mut app, 3);
        let mut previous_enemy = network_hero_entity(&mut app, 2);
        for hidden_tick in [2, 4, 6] {
            let attached_visual = app
                .world_mut()
                .spawn((
                    Name::new("test attached actor visual"),
                    Mesh3d::default(),
                    Transform::default(),
                ))
                .id();
            let attached_trail = app.world_mut().spawn(Name::new("test nested trail")).id();
            app.world_mut()
                .entity_mut(attached_visual)
                .add_child(attached_trail);
            app.world_mut()
                .entity_mut(previous_enemy)
                .add_child(attached_visual);
            incoming
                .send(team_vision_snapshot(hidden_tick, false, false))
                .unwrap();
            app.update();
            for gone in [previous_enemy, attached_visual, attached_trail] {
                assert!(
                    app.world().get_entity(gone).is_err(),
                    "hidden actor tree remains: {gone:?}"
                );
            }
            assert!(
                !app.world()
                    .resource::<NetworkState>()
                    .remote_players
                    .contains_key(&2)
            );
            assert_eq!(
                network_hero_entity(&mut app, 1),
                local,
                "local actor must survive enemy omission"
            );
            assert_eq!(
                network_hero_entity(&mut app, 3),
                ally,
                "shared-sight ally must survive enemy omission"
            );
            incoming
                .send(team_vision_snapshot(hidden_tick + 1, true, false))
                .unwrap();
            app.update();
            let reacquired = network_hero_entity(&mut app, 2);
            assert_ne!(
                reacquired, previous_enemy,
                "reacquisition must not revive a stale entity handle"
            );
            let enemies = app
                .world_mut()
                .query::<&NetworkPlayerId>()
                .iter(app.world())
                .filter(|id| id.0 == 2)
                .count();
            assert_eq!(enemies, 1, "repeated reacquisition duplicated the actor");
            assert_eq!(
                app.world().resource::<NetworkState>().remote_players[&2],
                reacquired
            );
            previous_enemy = reacquired;
        }
    }

    #[test]
    fn team_vision_wire_updates_preserve_living_ally_after_local_death() {
        let (mut app, incoming) = snapshot_app();
        incoming.send(team_vision_snapshot(1, true, false)).unwrap();
        app.update();
        let local = network_hero_entity(&mut app, 1);
        let ally = network_hero_entity(&mut app, 3);
        for tick in 2..=3 {
            incoming
                .send(team_vision_snapshot(tick, false, true))
                .unwrap();
            app.update();
            assert_eq!(network_hero_entity(&mut app, 1), local);
            assert_eq!(network_hero_entity(&mut app, 3), ally);
            assert_eq!(
                app.world()
                    .get::<crate::combat::CombatStats>(local)
                    .unwrap()
                    .hp,
                0.0
            );
            assert!(
                app.world()
                    .get::<crate::combat::CombatStats>(ally)
                    .unwrap()
                    .hp
                    > 0.0
            );
            let vision = app
                .world()
                .resource::<GameStateSnapshot>()
                .vision
                .as_ref()
                .unwrap();
            assert_eq!(
                vision.sources.len(),
                1,
                "client must preserve server-authorized shared sources after local death"
            );
            assert_eq!(vision.sources[0].position, [tick as f32, -6.0]);
            assert_eq!(
                vision.local_brush,
                if tick % 2 == 0 { Some(1) } else { None }
            );
            assert_eq!(vision.local_hidden, tick % 2 == 0);
        }
    }

    #[test]
    fn team_vision_snapshot_none_and_session_teardown_clear_authoritative_state() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, incoming) = snapshot_app();
        incoming.send(team_vision_snapshot(1, true, false)).unwrap();
        app.update();
        assert!(app.world().resource::<GameStateSnapshot>().vision.is_some());
        let mut omitted = serde_json::to_value(team_vision_snapshot(2, false, false)).unwrap();
        omitted.as_object_mut().unwrap().remove("vision");
        incoming
            .send(serde_json::from_value(omitted).unwrap())
            .unwrap();
        app.update();
        assert!(
            app.world().resource::<GameStateSnapshot>().vision.is_none(),
            "legacy/no-vision packet must not retain stale sources"
        );
        incoming.send(team_vision_snapshot(3, true, false)).unwrap();
        app.update();
        let local = network_hero_entity(&mut app, 1);
        let enemy = network_hero_entity(&mut app, 2);
        let attached = app.world_mut().spawn(Name::new("session visual")).id();
        app.world_mut().entity_mut(enemy).add_child(attached);
        app.world_mut()
            .run_system_once(
                |mut commands: Commands,
                 mut session: ResMut<ClientSession>,
                 mut network: ResMut<NetworkState>,
                 mut snapshot: ResMut<GameStateSnapshot>,
                 mut team: ResMut<TeamSelection>,
                 mut camera: ResMut<crate::camera::CameraState>,
                 queries: TeardownQueries| {
                    perform_network_teardown(
                        TeardownReason::TransportFailure,
                        &mut commands,
                        &mut session,
                        &mut network,
                        &mut snapshot,
                        &mut team,
                        &mut camera,
                        &queries.remote_query,
                        &queries.projectile_query,
                        &queries.structure_query,
                        &queries.minion_query,
                        &queries.neutral_query,
                        &queries.player_query,
                    );
                },
            )
            .unwrap();
        assert!(app.world().resource::<GameStateSnapshot>().vision.is_none());
        assert!(
            app.world()
                .resource::<NetworkState>()
                .remote_players
                .is_empty()
        );
        assert_eq!(
            app.world().resource::<ClientSession>().state,
            ClientConnectionState::Disconnected
        );
        for gone in [local, enemy, attached] {
            assert!(
                app.world().get_entity(gone).is_err(),
                "teardown left actor or attached visual {gone:?}"
            );
        }
    }

    #[test]
    fn wire_scoreboard_updates_reach_the_hud_resource_and_local_identity() {
        let (mut app, incoming) = snapshot_app();
        for tick in 1..=2 {
            let mut value = serde_json::to_value(admission_snapshot(1, tick, true, None)).unwrap();
            value["scoreboard"] = json!({"players":[{"player_id":1,"nickname":"Player","team":"green","hero_class":"mage",
                "kills":tick-1,"deaths":0,"assists":tick,"earned_gold":15,"level":1,"connected":true}]});
            forward_complete_server_datagram(&serde_json::to_vec(&value).unwrap(), &incoming)
                .unwrap();
            app.update();
            let game = app.world().resource::<GameStateSnapshot>();
            let own = &game.scoreboard.as_ref().unwrap().players[0];
            assert_eq!(
                (own.kills, own.deaths, own.assists),
                ((tick - 1) as u32, 0, tick as u32)
            );
            assert_eq!(own.player_id, game.your_id);
        }
    }

    #[test]
    fn sandbox_avatar_swap_replaces_root_within_snapshot_without_fallback_gap() {
        let (mut app, incoming) = snapshot_app();
        app.add_systems(
            Update,
            respawn_sandbox_models
                .after(ClientNetPipeline::IngestSnapshot)
                .before(ClientNetPipeline::ApplySnapshot),
        );
        let mut previous = None;
        for tick in 1..=2 {
            let mut snapshot =
                serde_json::to_value(admission_snapshot(1, tick, true, None)).unwrap();
            let mut hero = snapshot["players"][0].clone();
            // Unknown appearance IDs use the primitive test model; native QA
            // separately checks that shipped avatar swaps bind the actual GLTF.
            hero["avatar"] = json!(format!("test-appearance-{tick}"));
            snapshot["players"] = json!([hero]);
            snapshot["sandbox"] = serde_json::to_value(shared::sandbox::SandboxSnapshot {
                config: default(),
                ack: None,
                last_request_id: tick,
                actors: vec![],
                analytics: default(),
                simulation_secs: tick as f64,
                frame: tick,
            })
            .unwrap();
            for field in ["structures", "minions", "neutrals", "projectiles"] {
                snapshot[field] = json!([]);
            }
            incoming
                .send(serde_json::from_value(snapshot).unwrap())
                .unwrap();
            app.update();
            let (entity, id, avatar) = app
                .world_mut()
                .query_filtered::<(Entity, &NetworkPlayerId, &NetworkAvatar), With<Player>>()
                .single(app.world())
                .map(|(e, id, a)| (e, id.0, a.0.clone()))
                .unwrap();
            assert_eq!(id, 1);
            assert_eq!(avatar, Some(format!("test-appearance-{tick}")));
            if let Some(old) = previous {
                assert_ne!(old, entity);
                assert!(app.world().get_entity(old).is_err());
            }
            previous = Some(entity);
            // Between packets, keep this authoritative root and its children.
            app.update();
            assert_eq!(
                app.world_mut()
                    .query_filtered::<Entity, With<Player>>()
                    .single(app.world())
                    .unwrap(),
                entity
            );
        }
    }

    #[test]
    fn admitted_snapshot_and_world_fallback_keep_one_local_root_in_the_same_frame() {
        use crate::player::Player;
        let (mut app, incoming) = snapshot_app();
        for tick in 1..=3 {
            let mut snapshot =
                serde_json::to_value(admission_snapshot(1, tick, true, None)).unwrap();
            let mut hero = snapshot["players"][0].clone();
            hero["avatar"] = serde_json::Value::Null;
            snapshot["players"] = json!([hero]);
            for field in ["structures", "minions", "neutrals", "projectiles"] {
                snapshot[field] = json!([]);
            }
            incoming
                .send(serde_json::from_value(snapshot).unwrap())
                .unwrap();
            app.update();
            assert!(app.world().resource::<ClientSession>().join_confirmed());
            let mut players = app
                .world_mut()
                .query_filtered::<Option<&NetworkPlayerId>, With<Player>>();
            let ids: Vec<_> = players
                .iter(app.world())
                .map(|id| id.map(|id| id.0))
                .collect();
            assert_eq!(
                ids,
                vec![Some(1)],
                "the admitted snapshot must be the sole creator; no transient untagged world duplicate"
            );
        }
    }

    #[test]
    fn first_snapshot_uses_the_confirmed_side_and_session_map_for_camera() {
        use crate::camera::battlefield_offset;
        for aram in [false, true] {
            let (mut app, incoming) = snapshot_app();
            let layout = if aram {
                let mut session = app.world_mut().resource_mut::<ClientSession>();
                session.offline_return_addr = Some("127.0.0.1:4000".into());
                session.set_server_addr_for_test(crate::net::offline::ARAM_ADDRESS);
                MapLayout::aram()
            } else {
                MapLayout::default()
            };
            // The camera immediately uses the admitted ARAM session even when
            // the layout resource still has its default Verdant geometry.
            assert!(!app.world().resource::<MapLayout>().is_aram());
            let camera_entity = app
                .world_mut()
                .spawn((MainCamera, Transform::default()))
                .id();
            app.insert_resource(CameraState {
                locked: false,
                zoom: 0.75,
                orbit_yaw: 0.6,
                orbit_height: 1.4,
                ..default()
            });
            let spawn = layout.team_spawn(Team::Blue);
            let mut snapshot = serde_json::to_value(admission_snapshot(1, 1, true, None)).unwrap();
            if aram {
                snapshot["geometry_id"] = json!(shared::map::ARAM_GEOMETRY_ID);
            }
            let mut hero = snapshot["players"][0].clone();
            hero["team"] = json!(Team::Blue);
            hero["x"] = json!(spawn.x);
            hero["y"] = json!(spawn.y);
            hero["z"] = json!(spawn.z);
            hero["avatar"] = serde_json::Value::Null;
            snapshot["players"] = json!([hero]);
            for field in ["structures", "minions", "neutrals", "projectiles"] {
                snapshot[field] = json!([]);
            }
            incoming
                .send(serde_json::from_value(snapshot).unwrap())
                .unwrap();
            app.update();

            let state = app.world().resource::<CameraState>();
            assert!(state.locked);
            assert_eq!(state.orbit_yaw, 0.0);
            assert_eq!(state.orbit_height, 1.0);
            assert_eq!(state.zoom, 0.75);
            assert_eq!(
                app.world().resource::<TeamSelection>().team,
                Some(Team::Blue)
            );
            let transform = app.world().get::<Transform>(camera_entity).unwrap();
            let expected =
                spawn + battlefield_offset(layout, state.zoom, Team::Blue, state.causeway);
            assert!(transform.translation.abs_diff_eq(expected, 0.001));
            assert!(transform.forward().dot((spawn - expected).normalize()) > 0.999);
        }
    }

    #[test]
    fn configured_structure_identity_reconciles_add_move_hp_profile_and_remove() {
        use crate::combat::CombatStats;
        let (mut app, incoming) = snapshot_app();
        let mut first_root = None;
        for tick in 1..=4 {
            let mut snapshot =
                serde_json::to_value(admission_snapshot(1, tick, true, None)).unwrap();
            let count = if tick == 4 { 0 } else { tick as usize };
            snapshot["geometry_id"] = json!(shared::map::GEOMETRY_ID);
            snapshot["map_profile"] = json!("custom-siege");
            snapshot["structures"] = json!(
                (0..count)
                    .map(|index| json!({
                        "id": 101 + index, "map_key": format!("mid-{}", index),
                        "visual_profile": if tick == 1 { "tower_blue" } else { "tower_alt" },
                        "kind": "tower", "team": "blue", "x": tick as f32 * 5.0,
                        "y": 3.0, "z": index as f32 * 10.0, "hp": 400.0 - tick as f32,
                        "max_hp": 400.0, "protected": index > 0
                    }))
                    .collect::<Vec<_>>()
            );
            for field in ["players", "minions", "neutrals", "projectiles"] {
                snapshot[field] = json!([]);
            }
            incoming
                .send(serde_json::from_value(snapshot).unwrap())
                .unwrap();
            app.update();
            assert_eq!(
                app.world().resource::<GameStateSnapshot>().map_profile,
                "custom-siege"
            );
            let roots = app.world().resource::<NetworkState>().structures.clone();
            assert_eq!(roots.len(), count);
            if count == 0 {
                assert!(app.world().get_entity(first_root.unwrap()).is_err());
                continue;
            }
            let entity = roots[&101];
            if let Some(previous) = first_root {
                assert_eq!(entity, previous);
            }
            first_root = Some(entity);
            assert_eq!(
                app.world().get::<NetworkStructureId>(entity).unwrap().0,
                101
            );
            let identity = app.world().get::<NetworkMapStructure>(entity).unwrap();
            assert_eq!(identity.key, "mid-0");
            assert_eq!(
                identity.visual_profile,
                if tick == 1 { "tower_blue" } else { "tower_alt" }
            );
            assert_eq!(
                app.world().get::<Transform>(entity).unwrap().translation.x,
                tick as f32 * 5.0
            );
            let stats = app.world().get::<CombatStats>(entity).unwrap();
            assert_eq!(stats.hp, 400.0 - tick as f32);
            assert_eq!(stats.max_hp, 400.0);
        }
    }

    // Early-return gates of the entity stage (roadmap step 15b1, hazard 2).

    #[test]
    fn draft_snapshot_clears_heroes_and_leaves_world_entities_untouched() {
        use crate::combat::CombatStats;
        use crate::net::session::CommittedJoin;
        let (mut app, incoming) = snapshot_app();
        // A prematch join: the world fallback leaves the hero to the draft.
        app.world_mut().resource_mut::<ClientSession>().last_join = Some(CommittedJoin {
            prematch: true,
            ..CommittedJoin::for_test()
        });
        incoming.send(admission_snapshot(1, 1, true, None)).unwrap();
        app.update();
        assert_eq!(
            drain_snapshot_applied(&mut app)
                .iter()
                .map(|applied| applied.outcome)
                .collect::<Vec<_>>(),
            vec![ApplyOutcome::Full]
        );
        let before = app.world().resource::<NetworkState>();
        let (structures, minions) = (before.structures.clone(), before.minions.clone());
        let (projectiles, neutrals) = (before.projectiles.clone(), before.neutrals.clone());
        assert!(!before.remote_players.is_empty());
        assert!(!structures.is_empty() && !minions.is_empty());
        let structure = structures[&1];
        let structure_x = app
            .world()
            .get::<Transform>(structure)
            .unwrap()
            .translation
            .x;
        let structure_hp = app.world().get::<CombatStats>(structure).unwrap().hp;

        // Every structure moved and damaged, every minion gone: Draft ignores it.
        let mut draft = serde_json::to_value(admission_snapshot(1, 2, true, None)).unwrap();
        draft["prematch"] = json!({"generation": 1, "phase": "draft", "remaining_ms": 1000,
            "needed": 10, "players": [], "last_request_id": 0, "error": null});
        for structure in draft["structures"].as_array_mut().unwrap() {
            structure["x"] = json!(999.0);
            structure["hp"] = json!(1.0);
        }
        draft["minions"] = json!([]);
        incoming
            .send(serde_json::from_value(draft).unwrap())
            .unwrap();
        app.update();

        let after = app.world().resource::<NetworkState>();
        assert!(
            after.remote_players.is_empty(),
            "draft clears remote heroes"
        );
        assert_eq!(after.structures, structures);
        assert_eq!(after.minions, minions);
        assert_eq!(after.projectiles, projectiles);
        assert_eq!(after.neutrals, neutrals);
        for entity in minions.values().chain(structures.values()) {
            assert!(app.world().get_entity(*entity).is_ok());
        }
        assert_eq!(
            app.world()
                .get::<Transform>(structure)
                .unwrap()
                .translation
                .x,
            structure_x
        );
        assert_eq!(
            app.world().get::<CombatStats>(structure).unwrap().hp,
            structure_hp
        );
        let local_heroes = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .iter(app.world())
            .count();
        assert_eq!(local_heroes, 0, "draft clears the local hero");
        // Resources are written even though the entity work is skipped.
        let game = app.world().resource::<GameStateSnapshot>();
        assert!(game.prematch.is_some());
        assert_eq!(game.meta.snapshot_tick, 2);
        let applied = drain_snapshot_applied(&mut app);
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].outcome, ApplyOutcome::Draft);
        assert_eq!(applied[0].your_id, 1);
        assert_eq!(applied[0].meta.snapshot_tick, 2);
        assert_eq!(applied[0].round, RoundId::from_meta(&applied[0].meta));
    }

    #[test]
    fn listed_local_hero_without_team_or_join_spawns_no_remote_or_world_entity() {
        let (mut app, incoming) = snapshot_app();
        app.world_mut().resource_mut::<TeamSelection>().team = None;
        incoming.send(admission_snapshot(1, 1, true, None)).unwrap();
        app.update();

        let state = app.world().resource::<NetworkState>();
        assert!(state.remote_players.is_empty());
        assert!(state.projectiles.is_empty() && state.structures.is_empty());
        assert!(state.minions.is_empty() && state.neutrals.is_empty());
        let heroes = app
            .world_mut()
            .query_filtered::<Entity, Or<(With<Player>, With<RemotePlayer>)>>()
            .iter(app.world())
            .count();
        assert_eq!(heroes, 0);
        // Session and resources run before the entity stage and still apply.
        assert_eq!(app.world().resource::<GameStateSnapshot>().your_id, 1);
        let session = app.world().resource::<ClientSession>();
        assert!(session.last_qualifying_snapshot_wall.is_some());
        let applied = drain_snapshot_applied(&mut app);
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].outcome, ApplyOutcome::LocalPending);
    }

    // Split entity stages (roadmap step 15b2): what `LocalPlayer` reports and
    // the dash VFX order across the local and remote stages (hazard 5).

    #[test]
    fn local_hero_apply_reports_spawn_update_correction_dash_and_draft_clear() {
        use crate::game_vfx::UtilityVfx;
        use crate::net::session::CommittedJoin;
        let (mut app, incoming) = snapshot_app();
        // A prematch join: the world fallback leaves the hero to the draft.
        app.world_mut().resource_mut::<ClientSession>().last_join = Some(CommittedJoin {
            prematch: true,
            ..CommittedJoin::for_test()
        });
        let apply = |app: &mut App, tick: u64, edit: fn(&mut serde_json::Value)| {
            let mut value = serde_json::to_value(admission_snapshot(1, tick, true, None)).unwrap();
            for hero in value["players"].as_array_mut().unwrap() {
                hero["avatar"] = serde_json::Value::Null;
            }
            edit(&mut value);
            incoming
                .send(serde_json::from_value(value).unwrap())
                .unwrap();
            app.update();
            let applied = drain_snapshot_applied(app);
            assert_eq!(applied.len(), 1);
            (applied[0].outcome, applied[0].local)
        };
        let (outcome, spawned) = apply(&mut app, 1, |_| {});
        let hero = network_hero_entity(&mut app, 1);
        assert_eq!(outcome, ApplyOutcome::Full);
        assert_eq!(
            spawned,
            LocalHeroApply::Spawned {
                entity: hero,
                position: Vec3::new(1.125, 0.5, -2.25),
                team: Team::Green,
            }
        );
        let updated = |corrected, dashed| LocalHeroApply::Updated {
            entity: hero,
            corrected,
            dashed,
        };
        assert_eq!(apply(&mut app, 2, |_| {}).1, updated(false, false));
        let moved = |value: &mut serde_json::Value| value["players"][0]["x"] = json!(20.0);
        assert_eq!(apply(&mut app, 3, moved).1, updated(true, false));
        assert_eq!(
            app.world().get::<Transform>(hero).unwrap().translation.x,
            20.0
        );

        app.world_mut()
            .resource_mut::<Messages<UtilityVfx>>()
            .clear();
        let both_dash = |value: &mut serde_json::Value| {
            value["players"][0]["x"] = json!(20.0);
            for index in [0, 1] {
                value["players"][index]["utility"] = json!({"dash_sequence": 1});
            }
        };
        assert_eq!(apply(&mut app, 4, both_dash).1, updated(true, true));
        let seeds = app
            .world_mut()
            .resource_mut::<Messages<UtilityVfx>>()
            .drain()
            .map(|vfx| match vfx {
                UtilityVfx::Dash { seed, .. } => seed,
                other => panic!("unexpected utility VFX {other:?}"),
            })
            .collect::<Vec<_>>();
        assert_eq!(seeds, vec![1, 2 << 16 | 1], "local dash first, then remote");

        let unlisted = |value: &mut serde_json::Value| {
            value["players"]
                .as_array_mut()
                .unwrap()
                .retain(|hero| hero["id"] != 1);
        };
        assert_eq!(apply(&mut app, 5, unlisted).1, LocalHeroApply::Unchanged);
        let draft = |value: &mut serde_json::Value| {
            value["prematch"] = json!({"generation": 1, "phase": "draft", "remaining_ms": 1000,
                "needed": 10, "players": [], "last_request_id": 0, "error": null});
        };
        assert_eq!(
            apply(&mut app, 6, draft),
            (ApplyOutcome::Draft, LocalHeroApply::Cleared)
        );
        assert_eq!(
            apply(&mut app, 7, draft),
            (ApplyOutcome::Draft, LocalHeroApply::Unchanged),
            "nothing left to clear"
        );
    }

    // Round changes for the reactions after `ApplySnapshot` (roadmap step 15c):
    // the teardown gap the combat round reset used to ride out itself.

    /// O7: an unchanged draft row must not mark `TeamSelection` changed
    /// (the settings file is rewritten on every change); a new pick does.
    #[test]
    fn repeated_draft_snapshot_leaves_team_selection_unchanged() {
        use crate::net::session::CommittedJoin;
        use shared::{HeroClass, handheld::HandheldSelection};
        let (mut app, incoming) = snapshot_app();
        let hammer = HandheldSelection::Item("forge-hammer".into());
        app.world_mut().resource_mut::<ClientSession>().last_join = Some(CommittedJoin::for_test());
        {
            let mut selection = app.world_mut().resource_mut::<TeamSelection>();
            selection.pick_class(HeroClass::Cinderforge);
            selection.set_match_handheld(hammer.clone());
        }
        let draft = |tick: u64, hero_class: HeroClass, handheld: HandheldSelection, phase: &str| {
            let own = shared::prematch::DraftPlayer {
                handheld,
                player_id: 1,
                nickname: "me".into(),
                team: shared::map::Team::Green,
                character: shared::wire::CharacterChoice::Ipfs,
                hero_class,
                avatar: None,
                sprite_character: Some("ronin".into()),
                role: Default::default(),
                is_bot: false,
                bot_persona: None,
                locked: false,
                loaded: false,
            };
            let mut draft = serde_json::to_value(admission_snapshot(1, tick, true, None)).unwrap();
            draft["prematch"] = json!({"generation": 1, "phase": phase, "remaining_ms": 1000,
                "needed": 10, "last_request_id": 0, "error": null, "players": [own]});
            serde_json::from_value::<shared::wire::ServerPacket>(draft).unwrap()
        };
        incoming
            .send(draft(
                1,
                HeroClass::Mage,
                HandheldSelection::ClassDefault,
                "draft",
            ))
            .unwrap();
        app.update();
        let first = app.world().resource_ref::<TeamSelection>().last_changed();
        assert_eq!(
            app.world().resource::<TeamSelection>().hero_class,
            HeroClass::Mage
        );
        assert_eq!(
            app.world().resource::<TeamSelection>().sprite_character,
            "ronin"
        );

        for tick in 2..6 {
            incoming
                .send(draft(
                    tick,
                    HeroClass::Mage,
                    HandheldSelection::ClassDefault,
                    "draft",
                ))
                .unwrap();
            app.update();
        }
        assert_eq!(
            app.world().resource_ref::<TeamSelection>().last_changed(),
            first,
            "identical draft rows leave the selection (and the settings file) alone"
        );

        let committed = |app: &App| {
            app.world()
                .resource::<ClientSession>()
                .last_join
                .as_ref()
                .unwrap()
                .handheld
                .clone()
        };
        incoming
            .send(draft(6, HeroClass::Warrior, hammer.clone(), "draft"))
            .unwrap();
        app.update();
        assert_ne!(
            app.world().resource_ref::<TeamSelection>().last_changed(),
            first
        );
        assert_eq!(
            app.world().resource::<TeamSelection>().hero_class,
            HeroClass::Warrior
        );
        assert_eq!(committed(&app), hammer);

        incoming
            .send(draft(
                7,
                HeroClass::Cinderforge,
                HandheldSelection::ClassDefault,
                "countdown",
            ))
            .unwrap();
        app.update();
        let team = app.world().resource::<TeamSelection>();
        assert_eq!(team.hero_class, HeroClass::Cinderforge);
        assert_eq!(committed(&app), HandheldSelection::ClassDefault);
        assert_eq!(team.match_handheld_for(HeroClass::Cinderforge), hammer);
        assert_eq!(
            team.match_handheld_for(HeroClass::Warrior),
            HandheldSelection::ClassDefault
        );
    }

    #[test]
    fn teardown_gap_keeps_the_last_round_so_only_the_next_round_is_a_change() {
        use crate::net::session::CommittedJoin;
        let (mut app, incoming) = snapshot_app();
        app.world_mut().resource_mut::<ClientSession>().last_join = Some(CommittedJoin::for_test());
        incoming.send(admission_snapshot(1, 1, true, None)).unwrap();
        app.update();
        drain_session_events(&mut app);
        let round = |match_id| RoundId {
            server_epoch: 1,
            match_id,
        };

        tear_down(&mut app, TeardownReason::TransportFailure);
        app.update();
        // The gap: pollers of `GameStateSnapshot` see zero ids, `net` keeps
        // the round and announces no change.
        let meta = app.world().resource::<GameStateSnapshot>().meta;
        assert_eq!(RoundId::from_meta(&meta), None);
        assert_eq!(
            app.world().resource::<NetworkState>().last_round,
            Some(round(1))
        );
        assert!(
            !drain_session_events(&mut app)
                .iter()
                .any(|event| matches!(event, SessionEvent::RoundChanged { .. }))
        );

        // The reconnect lands straight in the next round (the transport swap
        // on the same channels, as in the session tests).
        {
            let mut session = app.world_mut().resource_mut::<ClientSession>();
            session.discard_incoming_snapshots = false;
            session.state = ClientConnectionState::WaitingForServer;
        }
        incoming.send(admission_snapshot(2, 1, true, None)).unwrap();
        app.update();
        assert_eq!(
            drain_session_events(&mut app),
            vec![
                SessionEvent::Connected,
                SessionEvent::Joined { your_id: 1 },
                SessionEvent::RoundChanged {
                    previous: round(1),
                    current: round(2),
                },
            ]
        );
    }

    #[test]
    fn choose_authoritative_local_player_prefers_matching_network_id() {
        let candidates = [(1_u32, None), (2_u32, Some(77)), (3_u32, Some(13))];

        let chosen = choose_authoritative_local_player(&candidates, 77);

        assert_eq!(chosen, Some(2));
    }

    #[test]
    fn choose_authoritative_local_player_falls_back_to_first_candidate() {
        let candidates = [(11_u32, None), (12_u32, Some(7)), (13_u32, None)];

        let chosen = choose_authoritative_local_player(&candidates, 99);

        assert_eq!(chosen, Some(11));
    }

    #[test]
    fn choose_authoritative_local_player_returns_none_when_empty() {
        let candidates: [(u32, Option<u64>); 0] = [];

        let chosen = choose_authoritative_local_player(&candidates, 1);

        assert_eq!(chosen, None);
    }
}
