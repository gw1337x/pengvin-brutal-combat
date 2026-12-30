//! Core melee combat engine for Brutal Combat.
//!
//! Pure state-machine logic (`ComboTracker`, `compute_damage_scale`, `HitStopState`,
//! `GroundPoundTracker`, `FlagOwnership`) is separated from native calls so it can be unit-tested
//! thoroughly via `cargo test`.

use std::collections::{HashMap, HashSet};

use pengvin_mod::input::{PAD_B, VK_BACK, VK_C, VK_ESCAPE, VK_SPACE};
use pengvin_mod::{Host, LogLevel};

use crate::config::{BrawlerAiTier, CombatStyleMode, GroundPoundMode, Settings};
use crate::natives::{
    BONE_HEAD, BONE_SPINE3, DAMAGE_PACK_BODY_ZONES, DAMAGE_PACK_HEAD_NECK, DAMAGE_TYPE_MELEE,
    EntityHandle, HEAVY_BLADE_GROUND_CHOPS, KNIFE_GROUND_STABS, MeleeClass, PedPoolReader,
    STOMP_ACTIONS, TitleNatives, Vec3, adf, combat_attr, combat_float, combat_profile,
    health_state, melee_action_mask,
};

// ---------------------------------------------------------------------------
// Pure, unit-testable state machines
// ---------------------------------------------------------------------------

/// Tracks the player's progressive melee damage combo across one or more opponents.
#[derive(Clone, Debug, Default)]
pub struct ComboTracker {
    pub hits: u32,
    pub last_hit_ms: u32,
    pub has_hit: bool,
}

impl ComboTracker {
    pub fn record_hit(&mut self, now_ms: u32) {
        self.hits = self.hits.saturating_add(1);
        self.last_hit_ms = now_ms;
        self.has_hit = true;
    }

    pub fn expire_if_idle(&mut self, now_ms: u32, reset_sec: f32) -> bool {
        if !self.has_hit {
            return false;
        }
        let window_ms = (reset_sec.max(0.5) * 1000.0) as u32;
        if now_ms.wrapping_sub(self.last_hit_ms) >= window_ms {
            self.reset();
            return true;
        }
        false
    }

    pub fn reset(&mut self) {
        self.hits = 0;
        self.last_hit_ms = 0;
        self.has_hit = false;
    }

    /// Computes outgoing melee scale `[0.05..2.0]` for the next strike.
    pub fn desired_scale(&self, cfg: Settings) -> f32 {
        if cfg.training_mode {
            return 0.05;
        }
        if !cfg.scaling_enabled {
            return 1.0;
        }
        let pct = cfg
            .start_damage_pct
            .saturating_add((self.hits as i32).saturating_mul(cfg.step_damage_pct))
            .min(cfg.max_damage_pct);
        (pct as f32 / 100.0).clamp(0.05, 2.0)
    }
}

/// Pure hit-stop pulse state machine driven by the title's unscaled timer.
#[derive(Clone, Debug, Default)]
pub struct HitStopState {
    pub active: bool,
    pub releasing: bool,
    pub has_triggered: bool,
    pub end_ms: u32,
    pub cooldown_until_ms: u32,
    pub applied_scale: f32,
    pub saved_script_scale: f32,
}

impl HitStopState {
    pub fn can_trigger(&self, now_ms: u32, cfg: Settings, current_script_scale: f32) -> bool {
        if !cfg.hitstop_enabled || self.active {
            return false;
        }
        // Yield cleanly if another slow-mo system (Overkill kill-cam, Focus, Quicksilver) owns
        // script time scale right now.
        if (current_script_scale - 1.0).abs() > 0.05 {
            return false;
        }
        !self.has_triggered || now_ms.wrapping_sub(self.cooldown_until_ms) < 0x8000_0000
    }

    pub fn start(
        &mut self,
        now_ms: u32,
        cfg: Settings,
        current_script_scale: f32,
        weight: f32,
    ) -> f32 {
        let dur_ms = ((cfg.hitstop_duration_ms as f32) * weight.clamp(0.6, 1.35)).round() as u32;
        let dur_ms = dur_ms.clamp(15, 180);
        let scale = cfg.hitstop_time_scale.clamp(0.15, 0.85);
        self.active = true;
        self.releasing = false;
        self.has_triggered = true;
        self.end_ms = now_ms.wrapping_add(dur_ms);
        self.cooldown_until_ms = now_ms.wrapping_add(cfg.hitstop_cooldown_ms.max(80) as u32);
        self.applied_scale = scale;
        self.saved_script_scale = current_script_scale;
        scale
    }

    /// Eases smoothly back to `saved_script_scale` (one midpoint step before full restore) so
    /// temporal upscalers and frame pacing never flicker on sudden time-scale snaps.
    pub fn poll(&mut self, now_ms: u32, current_script_scale: f32) -> HitStopPoll {
        if !self.active {
            return HitStopPoll::Idle;
        }
        if (current_script_scale - self.applied_scale).abs() > 0.04 {
            // Another mod or title script took ownership of time scale; release without clobbering.
            self.active = false;
            self.releasing = false;
            return HitStopPoll::YieldedExternally;
        }
        if now_ms.wrapping_sub(self.end_ms) < 0x8000_0000 {
            if !self.releasing && (self.saved_script_scale - self.applied_scale).abs() > 0.25 {
                let mid = (self.applied_scale + self.saved_script_scale) * 0.5;
                self.releasing = true;
                self.applied_scale = mid;
                self.end_ms = now_ms.wrapping_add(16);
                return HitStopPoll::Step(mid);
            }
            let restore = self.saved_script_scale;
            self.active = false;
            self.releasing = false;
            return HitStopPoll::Restore(restore);
        }
        HitStopPoll::Active
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitStopPoll {
    Idle,
    Active,
    Step(f32),
    Restore(f32),
    YieldedExternally,
}

/// Tracks ONLY the `ADF_*` disable flags that *this mod* actually set on a given ped, so we never
/// clear flags set by story missions or other mods.
#[derive(Clone, Debug, Default)]
pub struct FlagOwnership {
    owned: HashSet<u32>,
}

impl FlagOwnership {
    pub fn sync_desired(
        &mut self,
        desired: &[u32],
        mut on_set: impl FnMut(u32),
        mut on_clear: impl FnMut(u32),
    ) {
        let to_clear: Vec<u32> = self
            .owned
            .iter()
            .copied()
            .filter(|f| !desired.contains(f))
            .collect();
        for f in to_clear {
            self.owned.remove(&f);
            on_clear(f);
        }
        for &f in desired {
            if self.owned.insert(f) {
                on_set(f);
            }
        }
    }

    pub fn clear_all(&mut self, mut on_clear: impl FnMut(u32)) {
        let all: Vec<u32> = self.owned.drain().collect();
        for f in all {
            on_clear(f);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.owned.is_empty()
    }
}

/// Pure continuing ground-and-pound tracker.
#[derive(Clone, Debug, Default)]
pub struct GroundPoundTracker {
    pub active: bool,
    pub victim: EntityHandle,
    pub hits_landed: i32,
    pub last_activity_ms: u32,
    pub release_requested: bool,
    pub last_logged_action: u32,
}

/// Maximum silence before Infinite Ground-and-Pound auto-releases (prevents ever getting stuck).
const INFINITE_GP_IDLE_TIMEOUT_MS: u32 = 6000;

impl GroundPoundTracker {
    pub fn enter(&mut self, victim: EntityHandle, now_ms: u32) {
        if !self.active || self.victim != victim {
            self.active = true;
            self.victim = victim;
            self.hits_landed = 0;
            self.last_activity_ms = now_ms;
            self.release_requested = false;
            self.last_logged_action = 0;
        }
    }

    pub fn on_hit(&mut self, now_ms: u32) {
        if self.active {
            self.hits_landed = self.hits_landed.saturating_add(1);
            self.last_activity_ms = now_ms;
        }
    }

    pub fn should_protect(&self, mode: GroundPoundMode, max_hits: i32, now_ms: u32) -> bool {
        if !self.active || self.release_requested {
            return false;
        }
        if now_ms.wrapping_sub(self.last_activity_ms) >= INFINITE_GP_IDLE_TIMEOUT_MS {
            return false;
        }
        match mode {
            GroundPoundMode::Off => false,
            GroundPoundMode::Extended => self.hits_landed < max_hits,
            GroundPoundMode::Infinite => true,
        }
    }

    pub fn should_hold_release_flag(
        &self,
        mode: GroundPoundMode,
        max_hits: i32,
        now_ms: u32,
    ) -> bool {
        self.should_protect(mode, max_hits, now_ms)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Safe guard around the player's engine melee damage modifier (`type = 2`).
/// Accepts `0.0` as a valid script-set modifier and detects/adopts external script changes.
#[derive(Clone, Debug, Default)]
pub struct PlayerScaleGuard {
    pub active: bool,
    pub ped: EntityHandle,
    pub orig_mod: f32,
    pub applied_mod: f32,
    pub last_refresh_ms: u32,
}

impl PlayerScaleGuard {
    pub fn apply(&mut self, n: TitleNatives, ped: EntityHandle, desired: f32, now_ms: u32) {
        if self.active && self.ped != ped {
            self.restore(n);
        }

        let mut needs_set = false;
        if !self.active {
            let orig = n
                .get_damage_modifier_for_type(ped, DAMAGE_TYPE_MELEE)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(1.0);
            self.orig_mod = orig;
            needs_set = true;
        } else if now_ms.wrapping_sub(self.last_refresh_ms) >= 1500 {
            // Periodically check whether a title script changed the modifier behind our back; if
            // so, adopt it as our new restore baseline.
            if let Some(cur) = n.get_damage_modifier_for_type(ped, DAMAGE_TYPE_MELEE)
                && cur.is_finite()
                && cur >= 0.0
                && (cur - self.applied_mod).abs() > 0.03
            {
                self.orig_mod = cur;
            }
            needs_set = true;
        }

        // Respect title scripts that explicitly disabled player melee (`orig_mod == 0.0`).
        if self.orig_mod == 0.0 {
            if self.active {
                self.active = false;
            }
            return;
        }

        let effective = (desired * self.orig_mod).clamp(0.02, 4.0);
        if needs_set || (self.applied_mod - effective).abs() > 0.015 {
            n.set_damage_modifier_for_type(ped, DAMAGE_TYPE_MELEE, effective);
            self.active = true;
            self.ped = ped;
            self.applied_mod = effective;
            self.last_refresh_ms = now_ms;
        }
    }

    pub fn restore(&mut self, n: TitleNatives) {
        if self.active
            && self.ped.is_valid()
            && n.does_entity_exist(self.ped)
            && let Some(cur) = n.get_damage_modifier_for_type(self.ped, DAMAGE_TYPE_MELEE)
            && (cur - self.applied_mod).abs() <= 0.05
        {
            n.set_damage_modifier_for_type(self.ped, DAMAGE_TYPE_MELEE, self.orig_mod);
        }
        self.active = false;
        self.ped = EntityHandle::ZERO;
    }
}

/// Safe guard around player stamina depletion multiplier.
#[derive(Clone, Debug, Default)]
struct StaminaGuard {
    active: bool,
    ped: EntityHandle,
    orig: f32,
    applied: f32,
}

impl StaminaGuard {
    fn update(&mut self, n: TitleNatives, ped: EntityHandle, desired: f32) {
        if (desired - 1.0).abs() < 0.01 {
            self.restore(n);
            return;
        }
        if self.active && self.ped != ped {
            self.restore(n);
        }
        if !self.active {
            let orig = n
                .get_stamina_depletion_multiplier(ped)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(1.0);
            self.orig = orig;
            self.ped = ped;
            self.active = true;
            self.applied = desired;
            n.set_stamina_depletion_multiplier(ped, desired);
        } else if (self.applied - desired).abs() > 0.01 {
            self.applied = desired;
            n.set_stamina_depletion_multiplier(ped, desired);
        }
    }

    fn restore(&mut self, n: TitleNatives) {
        if self.active && self.ped.is_valid() && n.does_entity_exist(self.ped) {
            n.set_stamina_depletion_multiplier(self.ped, self.orig);
        }
        self.active = false;
        self.ped = EntityHandle::ZERO;
    }
}

// ---------------------------------------------------------------------------
// Per-opponent tracking
// ---------------------------------------------------------------------------

struct SavedCombatTuning {
    attrs: Vec<(u32, bool)>,
    floats: Vec<(u32, f32)>,
}

struct TrackedOpponent {
    handle: EntityHandle,
    last_hp: i32,
    max_hp: i32,
    hits_taken: u32,
    is_human: bool,
    is_spared: bool,
    was_ragdoll: bool,
    last_seen_ms: u32,
    last_hit_ms: u32,
    last_splat_ms: u32,
    bleed_intensity: f32,
    sweat: f32,
    props_knocked: bool,
    groggy_applied: bool,
    wakeups_configured: i32,
    ai_tier_applied: BrawlerAiTier,
    fair_saved: Option<SavedCombatTuning>,
    grapple_saved: Option<Vec<(u32, bool)>>,
    flags: FlagOwnership,
}

// ---------------------------------------------------------------------------
// Main CombatEngine
// ---------------------------------------------------------------------------

pub struct CombatEngine {
    pool: PedPoolReader,
    player: EntityHandle,
    player_last_hp: i32,
    player_sweat: f32,
    player_flags: FlagOwnership,
    player_scale: PlayerScaleGuard,
    stamina: StaminaGuard,
    ai_dmg_applied: Option<f32>,
    style_overridden: bool,
    combo: ComboTracker,
    hitstop: HitStopState,
    ground_pound: GroundPoundTracker,
    last_stomp_swap_ms: u32,
    stomp_cycle: usize,
    opponents: HashMap<EntityHandle, TrackedOpponent>,
    nearby_buf: Vec<EntityHandle>,
    last_pool_scan_ms: u32,
    last_prune_ms: u32,
    rng: u32,
}

impl CombatEngine {
    pub fn new(host: Host) -> Self {
        Self {
            pool: PedPoolReader::new(host),
            player: EntityHandle::ZERO,
            player_last_hp: 0,
            player_sweat: 0.0,
            player_flags: FlagOwnership::default(),
            player_scale: PlayerScaleGuard::default(),
            stamina: StaminaGuard::default(),
            ai_dmg_applied: None,
            style_overridden: false,
            combo: ComboTracker::default(),
            hitstop: HitStopState::default(),
            ground_pound: GroundPoundTracker::default(),
            last_stomp_swap_ms: 0,
            stomp_cycle: 0,
            opponents: HashMap::new(),
            nearby_buf: Vec::with_capacity(32),
            last_pool_scan_ms: 0,
            last_prune_ms: 0,
            rng: 0x6D2B_79F5,
        }
    }

    pub fn ped_pool_available(&self) -> bool {
        self.pool.is_enabled()
    }

    fn next_rand_01(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.rng >> 8) & 0xFFFF) as f32 / 65536.0
    }

    /// Triggered from the Mod Settings "Copy Current Opponent's Fighting Style" button.
    pub fn copy_target_fighting_style(&mut self, host: Host) {
        let n = TitleNatives::new(host.natives());
        let player = n.player_ped_id();
        if !n.does_entity_exist(player) {
            host.toast("Brutal Combat: enter world first to copy a style.", 2500);
            return;
        }
        let mut target = n.get_melee_target_for_ped(player);
        if !n.does_entity_exist(target) {
            // Fall back to the closest tracked human opponent.
            if let Some(p_pos) = n.get_entity_coords(player, true) {
                let mut best: Option<(f32, EntityHandle)> = None;
                for &h in self.opponents.keys() {
                    if !n.does_entity_exist(h) || !n.is_ped_human(h) {
                        continue;
                    }
                    if let Some(pos) = n.get_entity_coords(h, false) {
                        let d2 = p_pos.dist_sq(pos);
                        if d2 < 25.0 && best.is_none_or(|(bd, _)| d2 < bd) {
                            best = Some((d2, h));
                        }
                    }
                }
                if let Some((_, h)) = best {
                    target = h;
                }
            }
        }
        if !n.does_entity_exist(target) {
            host.toast("Brutal Combat: lock onto or fight an NPC first.", 2500);
            return;
        }
        let style = n.get_ped_brawling_style(target);
        if style == 0 {
            host.toast("Brutal Combat: opponent has default fighting style.", 2500);
            return;
        }
        n.set_ped_brawling_style(player, style);
        self.style_overridden = true;
        host.log(
            LogLevel::Info,
            &format!("Applied opponent brawling style 0x{style:08X} to player"),
        );
        host.toast(&format!("Brutal Combat: copied style 0x{style:08X}"), 2500);
    }

    /// Triggered from the Mod Settings "Reset Player Fighting Style" button.
    pub fn reset_player_fighting_style(&mut self, host: Host) {
        let n = TitleNatives::new(host.natives());
        let player = n.player_ped_id();
        if n.does_entity_exist(player) {
            n.reset_ped_brawling_style(player);
        }
        self.style_overridden = false;
        host.toast("Brutal Combat: reset player fighting style.", 2000);
    }

    /// Restores every engine value modified by Brutal Combat (called on disable, loading, death,
    /// protagonist swap, and shutdown).
    pub fn restore_all(&mut self, host: Host) {
        let n = TitleNatives::new(host.natives());
        self.restore_hitstop(n);
        self.player_scale.restore(n);
        self.stamina.restore(n);
        if self.ai_dmg_applied.take().is_some() {
            n.reset_ai_melee_weapon_damage_modifier();
        }
        let player = self.player;
        if player.is_valid() && n.does_entity_exist(player) {
            self.player_flags
                .clear_all(|f| n.clear_melee_action_disable_flag(player, f));
            if self.style_overridden {
                n.reset_ped_brawling_style(player);
            }
        } else {
            self.player_flags = FlagOwnership::default();
        }
        self.style_overridden = false;
        self.clear_all_opponents(n);
        self.ground_pound.reset();
        self.combo.reset();
        self.player_sweat = 0.0;
    }

    pub fn shutdown(&mut self, host: Host) {
        self.restore_all(host);
    }

    fn restore_hitstop(&mut self, n: TitleNatives) {
        if self.hitstop.active {
            if let Some(cur) = n.get_script_time_scale()
                && (cur - self.hitstop.applied_scale).abs() <= 0.04
            {
                n.set_time_scale(self.hitstop.saved_script_scale);
            }
            self.hitstop.active = false;
            self.hitstop.releasing = false;
        }
    }

    fn restore_opponent(n: TitleNatives, opp: &mut TrackedOpponent) {
        if !opp.handle.is_valid() || !n.does_entity_exist(opp.handle) {
            opp.flags = FlagOwnership::default();
            return;
        }
        let h = opp.handle;
        opp.flags
            .clear_all(|f| n.clear_melee_action_disable_flag(h, f));
        if let Some(saved) = opp.fair_saved.take() {
            for (attr, val) in saved.attrs {
                n.set_ped_combat_attribute(h, attr, val);
            }
            for (idx, val) in saved.floats {
                n.set_combat_float(h, idx, val);
            }
        }
        if let Some(saved) = opp.grapple_saved.take() {
            for (attr, val) in saved {
                n.set_ped_combat_attribute(h, attr, val);
            }
        }
        if opp.groggy_applied {
            n.fake_set_ped_loco_injured(h, false, 0.0);
            opp.groggy_applied = false;
        }
    }

    fn clear_all_opponents(&mut self, n: TitleNatives) {
        for (_, mut opp) in self.opponents.drain() {
            Self::restore_opponent(n, &mut opp);
        }
    }

    /// Per-frame script tick entry point.
    pub fn tick(&mut self, host: Host, cfg: Settings, player_ready: bool) {
        let n = TitleNatives::new(host.natives());

        if !cfg.enabled || !player_ready {
            if self.player_scale.active
                || self.hitstop.active
                || !self.player_flags.is_empty()
                || !self.opponents.is_empty()
                || self.ai_dmg_applied.is_some()
                || self.stamina.active
            {
                self.restore_all(host);
            }
            return;
        }

        // Pause safely during loading screens, fade-outs, or cutscenes.
        if n.is_loading_screen_active() || n.is_screen_faded_out() || n.is_cutscene_playing() {
            if self.player_scale.active || self.hitstop.active || !self.player_flags.is_empty() {
                self.restore_all(host);
            }
            return;
        }

        let player = n.player_ped_id();
        if !n.does_entity_exist(player) || n.is_entity_dead(player) {
            if self.player_scale.active || self.hitstop.active || !self.player_flags.is_empty() {
                self.restore_all(host);
            }
            self.player = EntityHandle::ZERO;
            return;
        }

        // Handle protagonist switch cleanly before doing anything else.
        if self.player.is_valid() && self.player != player {
            self.restore_all(host);
        }
        self.player = player;

        let now_ms = n.get_unscaled_timer_ms();

        // 1. Poll active hit-stop pulse first so timing stays crisp.
        self.poll_hitstop(n, now_ms);

        // 2. Skip combat intervention while driving/riding a vehicle (restoring melee scale).
        if n.is_ped_in_any_vehicle(player) {
            self.player_scale.restore(n);
            self.player_flags
                .clear_all(|f| n.clear_melee_action_disable_flag(player, f));
            self.ground_pound.reset();
            return;
        }

        // 3. Expire idle combo timer and decay player sweat gradually.
        if self.combo.expire_if_idle(now_ms, cfg.combo_reset_sec) && cfg.debug_log {
            host.log(LogLevel::Debug, "Combo expired after inactivity");
        }
        if self.player_sweat > 0.0 && !n.is_ped_in_melee_combat(player) {
            self.player_sweat = (self.player_sweat - 0.15).max(0.0);
        }

        // 4. Determine player's active melee weapon class & melee target.
        let weapon = n.get_selected_ped_weapon(player);
        let weapon_class = MeleeClass::classify(weapon, n.is_weapon_melee(weapon));
        let in_melee = n.is_ped_in_melee_combat(player);
        let melee_target = n.get_melee_target_for_ped(player);
        let is_grappling = n.get_ped_is_grappling(player);

        // 5. Global AI melee damage modifier & player stamina multiplier.
        self.update_global_modifiers(n, player, cfg, in_melee || is_grappling);

        // 6. Training mode: compensate non-fatal melee damage taken by the player.
        self.update_player_training(n, player, cfg);

        // 7. Refresh nearby opponent candidates (melee target + periodic bounded PedPool scan).
        let Some(player_pos) = n.get_entity_coords(player, true) else {
            return;
        };
        self.refresh_candidates(host, n, player, player_pos, melee_target, now_ms);

        // 8. Ground-stab / ground-chop swap instead of stomping when holding a blade.
        if cfg.ground_stabs && weapon_class.is_blade() {
            self.update_ground_stabs(
                host,
                n,
                player,
                player_pos,
                melee_target,
                weapon_class,
                cfg,
                now_ms,
            );
        }

        // 9. Continuing ground-and-pound state tracking (Off / Extended / Infinite).
        self.update_ground_pound(host, n, player, melee_target, is_grappling, cfg, now_ms);

        // 10. Process tracked opponents (confirmed melee hits, injuries, blood, AI, knockdowns).
        self.process_opponents(
            host,
            n,
            player,
            player_pos,
            weapon_class,
            in_melee || is_grappling,
            cfg,
            now_ms,
        );

        // 11. Apply outgoing melee damage scaling (AFTER reading last frame's damage so damage is
        //     never measured against the next frame's scale).
        self.update_player_damage_scale(n, player, melee_target, weapon_class, cfg, now_ms);

        // 12. Sync owned `ADF_*` flags on player (prolonged blades, prevent disarm, fighting style
        //     rules, ground-and-pound knockout/release control).
        self.update_player_adf_flags(n, player, melee_target, weapon_class, cfg, now_ms);

        // 13. Prune stale/despawned opponents periodically.
        if now_ms.wrapping_sub(self.last_prune_ms) >= 2000 {
            self.last_prune_ms = now_ms;
            self.prune_opponents(n, now_ms);
        }
    }

    fn poll_hitstop(&mut self, n: TitleNatives, now_ms: u32) {
        if !self.hitstop.active {
            return;
        }
        let cur = n.get_script_time_scale().unwrap_or(1.0);
        match self.hitstop.poll(now_ms, cur) {
            HitStopPoll::Idle | HitStopPoll::Active | HitStopPoll::YieldedExternally => {}
            HitStopPoll::Step(scale) | HitStopPoll::Restore(scale) => {
                n.set_time_scale(scale);
            }
        }
    }

    fn trigger_hitstop(&mut self, n: TitleNatives, cfg: Settings, now_ms: u32, weight: f32) {
        let cur = n.get_script_time_scale().unwrap_or(1.0);
        if !self.hitstop.can_trigger(now_ms, cfg, cur) {
            return;
        }
        let scale = self.hitstop.start(now_ms, cfg, cur, weight);
        n.set_time_scale(scale);
    }

    fn update_global_modifiers(
        &mut self,
        n: TitleNatives,
        player: EntityHandle,
        cfg: Settings,
        active_fight: bool,
    ) {
        if (cfg.ai_melee_damage_scale - 1.0).abs() > 0.01 {
            if self
                .ai_dmg_applied
                .is_none_or(|prev| (prev - cfg.ai_melee_damage_scale).abs() > 0.01)
            {
                n.set_ai_melee_weapon_damage_modifier(cfg.ai_melee_damage_scale);
                self.ai_dmg_applied = Some(cfg.ai_melee_damage_scale);
            }
        } else if self.ai_dmg_applied.take().is_some() {
            n.reset_ai_melee_weapon_damage_modifier();
        }

        if active_fight {
            self.stamina.update(n, player, cfg.stamina_drain_mult);
        } else {
            self.stamina.restore(n);
        }
    }

    fn update_player_training(&mut self, n: TitleNatives, player: EntityHandle, cfg: Settings) {
        let cur_hp = n.get_entity_health(player);
        let max_hp = n.get_entity_max_health(player).max(100);
        if cfg.training_mode
            && self.player_last_hp > 0
            && cur_hp > 0
            && cur_hp < self.player_last_hp
        {
            // Compensate non-fatal melee damage taken while sparring so long sessions stay fun.
            let drop = self.player_last_hp - cur_hp;
            let in_fight = n.is_ped_in_melee_combat(player) || n.get_ped_is_being_grappled(player);
            if in_fight && drop > 0 && drop < max_hp / 2 {
                let refund = ((drop as f32) * 0.85).round() as i32;
                let restored = (cur_hp + refund).min(self.player_last_hp).min(max_hp);
                if restored > cur_hp {
                    n.set_entity_health(player, restored);
                    self.player_last_hp = restored;
                    return;
                }
            }
        }
        self.player_last_hp = cur_hp;
    }

    fn refresh_candidates(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        player_pos: Vec3,
        melee_target: EntityHandle,
        now_ms: u32,
    ) {
        if melee_target.is_valid() && melee_target != player {
            self.ensure_tracked(n, melee_target, now_ms);
        }

        if now_ms.wrapping_sub(self.last_pool_scan_ms) >= 120 {
            self.last_pool_scan_ms = now_ms;
            self.nearby_buf.clear();
            self.pool
                .collect_nearby_peds(host, player, player_pos, 18.0, &mut self.nearby_buf, 24);
            for i in 0..self.nearby_buf.len() {
                let h = self.nearby_buf[i];
                if n.does_entity_exist(h) && !n.is_ped_a_player(h) {
                    self.ensure_tracked(n, h, now_ms);
                }
            }
        }
    }

    fn ensure_tracked(&mut self, n: TitleNatives, h: EntityHandle, now_ms: u32) {
        if let Some(opp) = self.opponents.get_mut(&h) {
            opp.last_seen_ms = now_ms;
            return;
        }
        if !n.does_entity_exist(h) || n.is_ped_a_player(h) {
            return;
        }
        let hp = n.get_entity_health(h);
        let max_hp = n.get_entity_max_health(h).max(hp).max(100);
        let is_human = n.is_ped_human(h);
        let is_spared = !is_human || n.is_entity_a_mission_entity(h);
        self.opponents.insert(
            h,
            TrackedOpponent {
                handle: h,
                last_hp: hp,
                max_hp,
                hits_taken: 0,
                is_human,
                is_spared,
                was_ragdoll: n.is_ped_ragdoll(h),
                last_seen_ms: now_ms,
                last_hit_ms: 0,
                last_splat_ms: 0,
                bleed_intensity: 0.0,
                sweat: 0.0,
                props_knocked: false,
                groggy_applied: false,
                wakeups_configured: 0,
                ai_tier_applied: BrawlerAiTier::Vanilla,
                fair_saved: None,
                grapple_saved: None,
                flags: FlagOwnership::default(),
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn update_ground_stabs(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        player_pos: Vec3,
        melee_target: EntityHandle,
        weapon_class: MeleeClass,
        cfg: Settings,
        now_ms: u32,
    ) {
        if now_ms.wrapping_sub(self.last_stomp_swap_ms) < 500 {
            return;
        }
        let performing_stomp = STOMP_ACTIONS
            .iter()
            .any(|&h| n.is_ped_performing_melee_action(player, 0, h));
        if !performing_stomp {
            return;
        }

        // Resolve the downed/dead target closest to the player (preferring melee_target if valid).
        let mut target = EntityHandle::ZERO;
        if melee_target.is_valid()
            && n.does_entity_exist(melee_target)
            && let Some(pos) = n.get_entity_coords(melee_target, false)
            && player_pos.dist_sq(pos) <= 9.0
        {
            target = melee_target;
        }
        if !target.is_valid() {
            let mut best: Option<(f32, EntityHandle)> = None;
            for opp in self.opponents.values() {
                if !opp.is_human || !n.does_entity_exist(opp.handle) {
                    continue;
                }
                let hs = n.get_ped_health_state(opp.handle);
                let downed_or_dead = hs >= health_state::DOWNED
                    || n.is_ped_ragdoll(opp.handle)
                    || n.is_entity_dead(opp.handle);
                if !downed_or_dead {
                    continue;
                }
                if let Some(pos) = n.get_entity_coords(opp.handle, false) {
                    let d2 = player_pos.dist_sq(pos);
                    if d2 <= 6.25 && best.is_none_or(|(bd, _)| d2 < bd) {
                        best = Some((d2, opp.handle));
                    }
                }
            }
            if let Some((_, h)) = best {
                target = h;
            }
        }

        if !target.is_valid() {
            return;
        }

        let pool = match weapon_class {
            MeleeClass::HeavyBlade => &HEAVY_BLADE_GROUND_CHOPS,
            _ => &KNIFE_GROUND_STABS,
        };
        let action = pool[self.stomp_cycle % pool.len()];
        self.stomp_cycle = self.stomp_cycle.wrapping_add(1);
        self.last_stomp_swap_ms = now_ms;

        let ok = n.task_put_ped_directly_into_melee(player, target, action);
        if cfg.debug_log {
            host.log(
                LogLevel::Debug,
                &format!("Ground-stab swap ({weapon_class:?}) -> action 0x{action:08X} ok={ok}"),
            );
        }
    }

    fn player_pressed_release(host: Host) -> bool {
        let input = host.input();
        if input.is_key_down(VK_ESCAPE)
            || input.is_key_down(VK_BACK)
            || input.is_key_down(VK_SPACE)
            || input.is_key_down(VK_C)
        {
            return true;
        }
        if let Some(pad) = input.pad_state(0)
            && (pad.buttons & PAD_B) != 0
        {
            return true;
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn update_ground_pound(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        melee_target: EntityHandle,
        is_grappling: bool,
        cfg: Settings,
        now_ms: u32,
    ) {
        if cfg.ground_pound_mode == GroundPoundMode::Off || !is_grappling {
            if self.ground_pound.active {
                let prev = self.ground_pound.victim;
                self.ground_pound.reset();
                if let Some(opp) = self.opponents.get_mut(&prev) {
                    opp.flags
                        .clear_all(|f| n.clear_melee_action_disable_flag(prev, f));
                }
            }
            return;
        }

        // Find who the player is currently grappling.
        // Verified in c_211b7b0.c:39262: `GET_PED_GRAPPLER(player)` reads Task 0x84 +0x838
        // directly and returns the victim handle immediately, even if `melee_target` cleared.
        let mut victim = n.get_ped_grappler(player);
        if !victim.is_valid() || victim == player || !n.does_entity_exist(victim) {
            victim = EntityHandle::ZERO;
            if melee_target.is_valid() && n.get_ped_grappler(melee_target) == player {
                victim = melee_target;
            } else {
                for &h in self.opponents.keys() {
                    if n.get_ped_grappler(h) == player {
                        victim = h;
                        break;
                    }
                }
            }
        }
        if !victim.is_valid() {
            if self.ground_pound.active {
                let prev = self.ground_pound.victim;
                self.ground_pound.reset();
                if let Some(opp) = self.opponents.get_mut(&prev) {
                    opp.flags
                        .clear_all(|f| n.clear_melee_action_disable_flag(prev, f));
                }
            }
            return;
        }
        self.ensure_tracked(n, victim, now_ms);

        // Respect spare_story_peds and animals so scripted grapples are never disrupted.
        if let Some(opp) = self.opponents.get(&victim)
            && (!opp.is_human || (cfg.spare_story_peds && opp.is_spared))
        {
            return;
        }

        self.ground_pound.enter(victim, now_ms);

        if cfg.debug_log {
            let action = n.get_ped_grapple_action(player);
            if action != self.ground_pound.last_logged_action {
                self.ground_pound.last_logged_action = action;
                let state = n.get_ped_grapple_state(player);
                host.log(
                    LogLevel::Debug,
                    &format!(
                        "Grapple active: state={state} action=0x{action:08X} hits={}",
                        self.ground_pound.hits_landed
                    ),
                );
            }
        }

        if Self::player_pressed_release(host) {
            self.ground_pound.release_requested = true;
        }

        let protect =
            self.ground_pound
                .should_protect(cfg.ground_pound_mode, cfg.ground_pound_hits, now_ms);

        if let Some(opp) = self.opponents.get_mut(&victim) {
            let desired_victim_flags: &[u32] = if protect {
                &[
                    adf::GRAPPLE_BREAKOUT,
                    adf::GRAPPLE_ESCAPE,
                    adf::GRAPPLE_REVERSAL,
                ]
            } else {
                &[]
            };
            opp.flags.sync_desired(
                desired_victim_flags,
                |f| n.set_melee_action_disable_flag(victim, f),
                |f| n.clear_melee_action_disable_flag(victim, f),
            );

            // Keep the victim well above the KO/death threshold while protection is active so
            // Task 0x84 does not terminate early on death/KO before the configured hit count.
            if protect {
                let hp = n.get_entity_health(victim);
                let floor = (opp.max_hp * 45 / 100).max(55).min(opp.max_hp);
                if hp > 0 && hp < floor && !n.is_entity_dead(victim) {
                    n.set_entity_health(victim, floor);
                    opp.last_hp = floor;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn process_opponents(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        player_pos: Vec3,
        weapon_class: MeleeClass,
        player_in_melee: bool,
        cfg: Settings,
        now_ms: u32,
    ) {
        let handles: Vec<EntityHandle> = self.opponents.keys().copied().collect();
        for h in handles {
            if !n.does_entity_exist(h) {
                continue;
            }
            let Some(opp_pos) = n.get_entity_coords(h, false) else {
                continue;
            };
            let dist = player_pos.dist(opp_pos);
            if dist > 22.0 {
                continue;
            }

            let cur_hp = n.get_entity_health(h);
            let dead = n.is_entity_dead(h) || n.is_ped_dead_or_dying(h);
            let ragdoll = n.is_ped_ragdoll(h);
            let on_fire = n.is_entity_on_fire(h);
            let opp_in_melee = n.is_ped_in_melee_combat(h);

            let (prev_hp, max_hp, is_human, is_spared, prev_ragdoll) = {
                let opp = &self.opponents[&h];
                (
                    opp.last_hp,
                    opp.max_hp,
                    opp.is_human,
                    opp.is_spared,
                    opp.was_ragdoll,
                )
            };

            // Configure opponent AI / fair fistfights / second-wind KO wake-ups while engaged.
            if is_human && !dead && !(cfg.spare_story_peds && is_spared) {
                let engaged = opp_in_melee
                    || n.get_melee_target_for_ped(h) == player
                    || (player_in_melee && dist < 5.5);
                if engaged {
                    self.apply_opponent_rules(n, h, cfg);
                }
            }

            // Detect confirmed melee hit from the player.
            let drop = prev_hp - cur_hp;
            let hit_by_player_melee = drop > 0
                && dist < 4.0
                && (!on_fire || player_in_melee)
                && n.has_entity_been_damaged_by_with_type(h, player, DAMAGE_TYPE_MELEE as i32, 250);

            if hit_by_player_melee {
                let is_new_hit = self
                    .opponents
                    .get(&h)
                    .is_none_or(|o| now_ms.wrapping_sub(o.last_hit_ms) >= 90);
                if is_new_hit {
                    self.on_melee_hit(
                        host,
                        n,
                        player,
                        h,
                        opp_pos,
                        drop,
                        cur_hp,
                        max_hp,
                        dead,
                        weapon_class,
                        cfg,
                        now_ms,
                    );
                }
            }

            // Longer knockdowns: extend get-up timer once on transition into ragdoll during a fight.
            if cfg.longer_knockdowns_ms > 0
                && is_human
                && !dead
                && ragdoll
                && !prev_ragdoll
                && !(cfg.spare_story_peds && is_spared)
                && self
                    .opponents
                    .get(&h)
                    .is_some_and(|o| now_ms.wrapping_sub(o.last_hit_ms) <= 1500)
                && !n.is_ragdoll_timer_active(h)
            {
                n.block_ped_getup_for_time(h, cfg.longer_knockdowns_ms);
            }

            // Update cached HP & ragdoll state (accounting for training mode refund if applied).
            let post_hp = n.get_entity_health(h);
            if let Some(opp) = self.opponents.get_mut(&h) {
                opp.last_hp = post_hp;
                opp.was_ragdoll = ragdoll;
                opp.last_seen_ms = now_ms;

                // Groggy hurt stance when low HP during an active brawl.
                if cfg.groggy_when_hurt
                    && is_human
                    && !dead
                    && !ragdoll
                    && !(cfg.spare_story_peds && is_spared)
                    && opp.hits_taken >= 3
                    && post_hp > 0
                    && (post_hp as f32) <= (opp.max_hp as f32) * 0.35
                {
                    if !opp.groggy_applied {
                        n.fake_set_ped_loco_injured(h, true, 1.0);
                        opp.groggy_applied = true;
                    }
                } else if opp.groggy_applied && (dead || !cfg.groggy_when_hurt) {
                    n.fake_set_ped_loco_injured(h, false, 0.0);
                    opp.groggy_applied = false;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn on_melee_hit(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        victim: EntityHandle,
        victim_pos: Vec3,
        drop: i32,
        cur_hp: i32,
        max_hp: i32,
        dead: bool,
        weapon_class: MeleeClass,
        cfg: Settings,
        now_ms: u32,
    ) {
        self.combo.record_hit(now_ms);
        if self.ground_pound.active && self.ground_pound.victim == victim {
            self.ground_pound.on_hit(now_ms);
        }

        let bone = n.get_ped_last_damage_bone(victim);
        let head_hit = bone.is_none_or(|b| b == BONE_HEAD || b == 0x9995);

        let (hits_taken, is_human, is_spared) = if let Some(opp) = self.opponents.get_mut(&victim) {
            opp.hits_taken = opp.hits_taken.saturating_add(1);
            opp.last_hit_ms = now_ms;
            (opp.hits_taken, opp.is_human, opp.is_spared)
        } else {
            return;
        };

        // Early-hit HP floor: prevent 1-2 hit KOs on the first `min_hits_before_ko` strikes
        // WITHOUT blocking normal melee combo branches (which avoids any fighting pause).
        let weapon_guarded = match weapon_class {
            MeleeClass::Unarmed | MeleeClass::Knuckles => true,
            MeleeClass::LightBlunt | MeleeClass::HeavyBlunt => cfg.scale_blunt_weapons,
            MeleeClass::LightBlade | MeleeClass::HeavyBlade => {
                cfg.scale_blade_weapons || cfg.prolonged_blade_fights
            }
            MeleeClass::None => false,
        };
        if cfg.scaling_enabled
            && cfg.min_hits_before_ko > 0
            && weapon_guarded
            && !(cfg.spare_story_peds && is_spared)
            && is_human
            && !dead
            && cur_hp > 0
            && (hits_taken as i32) < cfg.min_hits_before_ko
        {
            let early_floor = (max_hp * 50 / 100).max(55).min(max_hp);
            if cur_hp < early_floor {
                n.set_entity_health(victim, early_floor);
            }
        }

        // Training mode: refund non-fatal damage on sparring opponent.
        if cfg.training_mode && !dead && cur_hp > 0 && drop > 0 {
            let floor = (max_hp / 4).max(40);
            let refunded = (cur_hp + ((drop as f32) * 0.85).round() as i32)
                .max(floor)
                .min(max_hp);
            n.set_entity_health(victim, refunded);
        }

        // Hit-stop weight scales with weapon heaviness & finishing blow.
        let ko = dead || n.was_ped_knocked_out(victim);
        let weight = if ko
            || matches!(
                weapon_class,
                MeleeClass::HeavyBlade | MeleeClass::HeavyBlunt
            ) {
            1.15
        } else if self.ground_pound.active {
            0.85
        } else {
            1.0
        };
        self.trigger_hitstop(n, cfg, now_ms, weight);

        // Controller impact rumble scaled by hit weight.
        if cfg.controller_rumble {
            let (dur, freq) = if ko {
                (170, 235)
            } else if matches!(
                weapon_class,
                MeleeClass::HeavyBlade | MeleeClass::HeavyBlunt
            ) {
                (120, 200)
            } else if head_hit {
                (85, 165)
            } else {
                (60, 125)
            };
            n.set_control_shake(dur, freq);
        }

        if !is_human {
            return;
        }

        // Knock off hats/glasses on heavy head strikes.
        if cfg.knock_off_props
            && head_hit
            && (hits_taken >= 2 || ko || weapon_class.is_blunt() || weapon_class.is_blade())
            && let Some(opp) = self.opponents.get_mut(&victim)
            && !opp.props_knocked
        {
            n.knock_off_ped_prop(victim, true, true, false);
            opp.props_knocked = true;
        }

        // Progressive fight sweat on both fighters.
        if cfg.fight_sweat {
            self.player_sweat = (self.player_sweat + 12.0).min(100.0);
            n.set_ped_sweat(player, self.player_sweat);
            if let Some(opp) = self.opponents.get_mut(&victim) {
                opp.sweat = (opp.sweat + 18.0).min(100.0);
                n.set_ped_sweat(victim, opp.sweat);
            }
        }

        // Progressive facial & body injuries (verified 1.0.2.1 HeadNeck + body packs).
        if cfg.facial_injuries {
            let intensity = cfg.blood_intensity;
            if head_hit || hits_taken % 2 == 0 {
                let mult = ((0.35 + 0.15 * hits_taken as f32) * intensity).clamp(0.2, 1.5);
                n.apply_ped_damage_pack(victim, DAMAGE_PACK_HEAD_NECK, 0.0, mult);
            }
            if hits_taken >= 3 || weapon_class.is_blade() || weapon_class.is_blunt() {
                let zone_idx = (hits_taken as usize) % DAMAGE_PACK_BODY_ZONES.len();
                let mult = ((0.25 + 0.12 * hits_taken as f32) * intensity).clamp(0.2, 1.4);
                n.apply_ped_damage_pack(victim, DAMAGE_PACK_BODY_ZONES[zone_idx], 0.0, mult);
                // On blade strikes, layer an extra slash/blood mark on the torso/arm zone so
                // knife/machete hits visibly bloody clothing from the first slash.
                if weapon_class.is_blade() {
                    let slash_idx = (hits_taken as usize + 1) % 4; // Upper/LowerTorso + Left/RightArm
                    let slash_mult =
                        ((0.45 + 0.15 * hits_taken as f32) * intensity).clamp(0.35, 1.6);
                    n.apply_ped_damage_pack(
                        victim,
                        DAMAGE_PACK_BODY_ZONES[slash_idx],
                        0.0,
                        slash_mult,
                    );
                }
            }
        }

        // Experimental bone-attached bleeding effect on severe facial trauma or blade cuts.
        if cfg.bone_bleeding
            && (weapon_class.is_blade() || hits_taken >= 4)
            && let Some(opp) = self.opponents.get_mut(&victim)
        {
            let next_bleed = (opp.bleed_intensity + 0.22 * cfg.blood_intensity).min(1.0);
            if opp.bleed_intensity <= 0.0 {
                let target_bone = if head_hit { BONE_HEAD } else { BONE_SPINE3 };
                n.set_bleeding_wound_effect(
                    victim,
                    0,
                    target_bone,
                    Vec3::new(0.0, 0.05, 0.0),
                    Vec3::new(0.0, 1.0, 0.0),
                    next_bleed,
                );
            } else {
                n.update_bleeding_wound_effect(victim, next_bleed);
            }
            opp.bleed_intensity = next_bleed;
        }

        // Off-by-default bounded static ground blood splats (growRate = 0.0, never grows forever).
        if cfg.ground_blood_splats && (weapon_class.is_blade() || hits_taken >= 3) {
            let can_splat = self
                .opponents
                .get(&victim)
                .is_some_and(|o| now_ms.wrapping_sub(o.last_splat_ms) >= 650);
            if can_splat {
                let h_above = n.get_entity_height_above_ground(victim).clamp(0.0, 2.5);
                let angle = self.next_rand_01() * std::f32::consts::TAU;
                let radius = 0.15 + self.next_rand_01() * 0.35;
                let pos = Vec3::new(
                    victim_pos.x + angle.cos() * radius,
                    victim_pos.y + angle.sin() * radius,
                    victim_pos.z - h_above + 0.02,
                );
                let size = (0.10 + 0.18 * cfg.blood_intensity).clamp(0.08, 0.32);
                n.add_static_blood_splat(pos, size);
                if let Some(opp) = self.opponents.get_mut(&victim) {
                    opp.last_splat_ms = now_ms;
                }
            }
        }

        if cfg.debug_log {
            let exec = n.is_ped_performing_melee_action(player, melee_action_mask::EXECUTION, 0);
            host.log(
                LogLevel::Debug,
                &format!(
                    "Melee hit #{hits_taken} (combo={}) drop={drop} hp={cur_hp}/{max_hp} weapon={weapon_class:?} spared={is_spared} head={head_hit} exec={exec}",
                    self.combo.hits
                ),
            );
        }
    }

    fn apply_opponent_rules(&mut self, n: TitleNatives, h: EntityHandle, cfg: Settings) {
        let Some(opp) = self.opponents.get_mut(&h) else {
            return;
        };

        // Fair Fistfights & Anti-Flee (reversible: snapshots original attributes & floats).
        if cfg.fair_fistfights {
            if opp.fair_saved.is_none() {
                let attr_plan: &[(u32, bool)] = &[
                    (combat_attr::ALWAYS_EQUIP_BEST_WEAPON, false),
                    (combat_attr::ALWAYS_FIGHT, true),
                    (combat_attr::BLOCK_CHANGE_WHILE_INJURED, true),
                    (combat_attr::CAN_FIGHT_ARMED_WHEN_UNARMED, true),
                    (combat_attr::DISABLE_FLEE_FROM_COMBAT, true),
                    (combat_attr::PREFER_MELEE, true),
                    (combat_attr::ALLOW_PICKUP_BETTER_WEAPONS, false),
                    (combat_attr::DISABLE_FLEE_FROM_MELEE_ARMED, true),
                ];
                let float_plan: &[u32] = &[
                    combat_float::WEAPON_PICKUP_CHANCE,
                    combat_float::ESCALATE_MELEE_WHEN_ATTACKED,
                    combat_float::ESCALATE_MELEE_WHEN_LOSING,
                    combat_float::ESCALATE_WHEN_ALLY_DOWNED,
                    combat_float::ESCALATE_NON_BLADE_VS_UNARMED,
                ];
                let mut saved_attrs = Vec::with_capacity(attr_plan.len());
                for &(attr, desired) in attr_plan {
                    let prev = n.get_ped_combat_attribute(h, attr);
                    saved_attrs.push((attr, prev));
                    if prev != desired {
                        n.set_ped_combat_attribute(h, attr, desired);
                    }
                }
                let mut saved_floats = Vec::with_capacity(float_plan.len());
                for &idx in float_plan {
                    if let Some(prev) = n.get_combat_float(h, idx) {
                        saved_floats.push((idx, prev));
                    }
                    n.set_combat_float(h, idx, 0.0);
                }
                opp.fair_saved = Some(SavedCombatTuning {
                    attrs: saved_attrs,
                    floats: saved_floats,
                });
            }
        } else if let Some(saved) = opp.fair_saved.take() {
            for (attr, val) in saved.attrs {
                n.set_ped_combat_attribute(h, attr, val);
            }
            for (idx, val) in saved.floats {
                n.set_combat_float(h, idx, val);
            }
        }

        // Encourage active brawling tackles/grapples when Ground & Pound is enabled (vanilla
        // combatbehaviour profiles set `PreferNotToTackle = true` on almost every NPC).
        if cfg.ground_pound_mode != GroundPoundMode::Off {
            if opp.grapple_saved.is_none() {
                let plan: &[(u32, bool)] = &[
                    (combat_attr::PREFER_NOT_TO_TACKLE, false),
                    (combat_attr::ALLOW_TACKLE_RUNNING, true),
                    (combat_attr::CAN_CHARGE, true),
                ];
                let mut saved = Vec::with_capacity(plan.len());
                for &(attr, desired) in plan {
                    let prev = n.get_ped_combat_attribute(h, attr);
                    saved.push((attr, prev));
                    if prev != desired {
                        n.set_ped_combat_attribute(h, attr, desired);
                    }
                }
                opp.grapple_saved = Some(saved);
            }
        } else if let Some(saved) = opp.grapple_saved.take() {
            for (attr, val) in saved {
                n.set_ped_combat_attribute(h, attr, val);
            }
        }

        // Tougher Brawler AI profile tier.
        if cfg.brawler_ai_tier != BrawlerAiTier::Vanilla
            && opp.ai_tier_applied != cfg.brawler_ai_tier
        {
            let profile = match cfg.brawler_ai_tier {
                BrawlerAiTier::Vanilla => 0,
                BrawlerAiTier::Aggressive => combat_profile::STRONG_MELEE,
                BrawlerAiTier::Bouncer => combat_profile::BOUNCER_STRONG,
                BrawlerAiTier::GymBro => combat_profile::GYM_BRO,
                BrawlerAiTier::BossFighter => combat_profile::BOSS_SHACKFIGHT,
            };
            if profile != 0 {
                n.set_ped_combat_info(h, profile);
                opp.ai_tier_applied = cfg.brawler_ai_tier;
            }
        }

        // Second Wind KO wake-up recovery (`KnockedOutWakeUpCount`).
        if cfg.second_wind_wakeups != opp.wakeups_configured {
            n.set_ped_knockout_wakeup_count(h, cfg.second_wind_wakeups.max(0) as u32);
            opp.wakeups_configured = cfg.second_wind_wakeups;
        }
    }

    fn update_player_damage_scale(
        &mut self,
        n: TitleNatives,
        player: EntityHandle,
        melee_target: EntityHandle,
        weapon_class: MeleeClass,
        cfg: Settings,
        now_ms: u32,
    ) {
        let weapon_scales = match weapon_class {
            MeleeClass::Unarmed | MeleeClass::Knuckles => true,
            MeleeClass::LightBlunt | MeleeClass::HeavyBlunt => cfg.scale_blunt_weapons,
            MeleeClass::LightBlade | MeleeClass::HeavyBlade => cfg.scale_blade_weapons,
            MeleeClass::None => false,
        };

        if !weapon_scales && !cfg.training_mode {
            self.player_scale.restore(n);
            return;
        }

        // Never weaken melee against spared story peds or animals outside training mode.
        let target_spared = !cfg.training_mode
            && melee_target.is_valid()
            && self
                .opponents
                .get(&melee_target)
                .is_some_and(|o| !o.is_human || (cfg.spare_story_peds && o.is_spared));

        let desired = if target_spared {
            1.0
        } else if self.ground_pound.should_protect(
            cfg.ground_pound_mode,
            cfg.ground_pound_hits,
            now_ms,
        ) {
            0.08
        } else {
            self.combo.desired_scale(cfg)
        };

        self.player_scale.apply(n, player, desired, now_ms);
    }

    fn update_player_adf_flags(
        &mut self,
        n: TitleNatives,
        player: EntityHandle,
        melee_target: EntityHandle,
        weapon_class: MeleeClass,
        cfg: Settings,
        now_ms: u32,
    ) {
        let mut desired: Vec<u32> = Vec::with_capacity(12);

        let target_info = melee_target
            .is_valid()
            .then(|| self.opponents.get(&melee_target))
            .flatten();
        let target_spared = !cfg.training_mode
            && target_info.is_some_and(|o| !o.is_human || (cfg.spare_story_peds && o.is_spared));
        let target_downed = melee_target.is_valid()
            && (n.get_ped_health_state(melee_target) >= health_state::DOWNED
                || n.is_ped_ragdoll(melee_target)
                || n.is_entity_dead(melee_target));

        // 0. Prevent 1-shot scripted killers (environmental slams, stealth kills, non-blade
        //    executions) during early hits while leaving normal `KNOCKOUT` / `KNOCKOUT_MELEE`
        //    branches open so melee combos never stall or pause mid-fight (early KOs are
        //    prevented smoothly by the HP floor in `on_melee_hit`).
        let weapon_guarded = match weapon_class {
            MeleeClass::Unarmed | MeleeClass::Knuckles => true,
            MeleeClass::LightBlunt | MeleeClass::HeavyBlunt => cfg.scale_blunt_weapons,
            MeleeClass::LightBlade | MeleeClass::HeavyBlade => {
                cfg.scale_blade_weapons || cfg.prolonged_blade_fights
            }
            MeleeClass::None => false,
        };
        if cfg.scaling_enabled
            && cfg.min_hits_before_ko > 0
            && weapon_guarded
            && !target_spared
            && !target_downed
        {
            let target_hits = target_info.map_or(0, |o| o.hits_taken) as i32;
            let low_hp =
                target_info.is_some_and(|o| (o.last_hp as f32) <= (o.max_hp as f32) * 0.25);
            if target_hits < cfg.min_hits_before_ko && !low_hp {
                desired.push(adf::KNOCKOUT_ENVIRONMENTAL);
                desired.push(adf::STEALTH_KILL);
                if !weapon_class.is_blade() {
                    desired.push(adf::EXECUTION_KILL);
                }
            }
        }

        // 1. Prolonged blade fights: suppress instant stab execution until the opponent is low HP
        //    or already downed/ragdolled (so ground-stabs on downed NPCs always work cleanly).
        if cfg.prolonged_blade_fights && weapon_class.is_blade() && !target_downed {
            let min_hits = cfg.min_hits_before_ko.max(4) as u32;
            let allow_finisher = target_info.is_some_and(|o| {
                o.hits_taken >= min_hits && (o.last_hp as f32) <= (o.max_hp as f32) * 0.30
            });
            if !allow_finisher {
                desired.push(adf::EXECUTION_KILL);
            }
        }

        // 2. Prevent unarmed-vs-melee-weapon instant grab-disarm-KO.
        if cfg.prevent_auto_disarm && weapon_class.is_unarmed_or_knuckles() {
            desired.push(adf::DISARM);
        }

        // 3. Training mode: prevent accidental melee/grapple KOs while sparring.
        if cfg.training_mode {
            desired.push(adf::KNOCKOUT_MELEE);
            desired.push(adf::KNOCKOUT_GRAPPLE);
        }

        // 4. Fighting style rule presets (Boxing Only / Kicks Only / Standing Sparring).
        match cfg.combat_style_mode {
            CombatStyleMode::Standard => {}
            CombatStyleMode::BoxingOnly => {
                desired.push(adf::MELEE_ATTACK_KICK);
                desired.push(adf::GRAPPLE);
                desired.push(adf::TAKEDOWN);
            }
            CombatStyleMode::KicksOnly => {
                desired.push(adf::MELEE_ATTACK_PUNCH);
            }
            CombatStyleMode::StandingSparring => {
                desired.push(adf::KNOCKDOWN);
                desired.push(adf::GRAPPLE);
                desired.push(adf::TAKEDOWN);
            }
        }

        // 5. Continuing ground-and-pound flags on player.
        if self
            .ground_pound
            .should_protect(cfg.ground_pound_mode, cfg.ground_pound_hits, now_ms)
        {
            desired.push(adf::KNOCKOUT_GRAPPLE);
            if self.ground_pound.should_hold_release_flag(
                cfg.ground_pound_mode,
                cfg.ground_pound_hits,
                now_ms,
            ) {
                desired.push(adf::GRAPPLE_RELEASE);
            }
        }

        self.player_flags.sync_desired(
            &desired,
            |f| n.set_melee_action_disable_flag(player, f),
            |f| n.clear_melee_action_disable_flag(player, f),
        );
    }

    fn prune_opponents(&mut self, n: TitleNatives, now_ms: u32) {
        let stale: Vec<EntityHandle> = self
            .opponents
            .iter()
            .filter_map(|(&h, opp)| {
                let expired = now_ms.wrapping_sub(opp.last_seen_ms) > 20_000;
                if expired || !n.does_entity_exist(h) {
                    Some(h)
                } else {
                    None
                }
            })
            .collect();
        for h in stale {
            if let Some(mut opp) = self.opponents.remove(&h) {
                Self::restore_opponent(n, &mut opp);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_ramps_and_resets_after_idle_window() {
        let cfg = Settings {
            start_damage_pct: 20,
            step_damage_pct: 10,
            max_damage_pct: 60,
            combo_reset_sec: 5.0,
            ..Settings::default()
        };
        let mut c = ComboTracker::default();
        assert!((c.desired_scale(cfg) - 0.20).abs() < 1e-4);
        c.record_hit(1000);
        assert!((c.desired_scale(cfg) - 0.30).abs() < 1e-4);
        for t in 1..=6 {
            c.record_hit(1000 + t * 500);
        }
        assert!((c.desired_scale(cfg) - 0.60).abs() < 1e-4);
        assert!(!c.expire_if_idle(8900, 5.0));
        assert!(c.expire_if_idle(9100, 5.0));
        assert_eq!(c.hits, 0);
        assert!((c.desired_scale(cfg) - 0.20).abs() < 1e-4);
    }

    #[test]
    fn hitstop_yields_to_external_slowmo_without_clobbering() {
        let cfg = Settings::default();
        let mut hs = HitStopState::default();
        // External slow-mo active -> refuses to start.
        assert!(!hs.can_trigger(1000, cfg, 0.25));
        assert!(hs.can_trigger(1000, cfg, 1.0));
        let applied = hs.start(1000, cfg, 1.0, 1.0);
        assert!((applied - cfg.hitstop_time_scale).abs() < 1e-4);
        assert_eq!(hs.poll(1020, applied), HitStopPoll::Active);
        // External mod takes over -> yields instead of restoring 1.0.
        assert_eq!(hs.poll(1030, 0.40), HitStopPoll::YieldedExternally);
        assert!(!hs.active);
    }

    #[test]
    fn hitstop_restores_after_duration() {
        let cfg = Settings {
            hitstop_duration_ms: 50,
            hitstop_time_scale: 0.30,
            ..Settings::default()
        };
        let mut hs = HitStopState::default();
        let applied = hs.start(5000, cfg, 1.0, 1.0);
        assert_eq!(hs.poll(5049, applied), HitStopPoll::Active);
        // First transition eases through midpoint (0.65) to avoid sudden temporal flicker.
        assert_eq!(hs.poll(5050, applied), HitStopPoll::Step(0.65));
        assert!(hs.active);
        assert_eq!(hs.poll(5065, 0.65), HitStopPoll::Active);
        assert_eq!(hs.poll(5066, 0.65), HitStopPoll::Restore(1.0));
        assert!(!hs.active);
    }

    #[test]
    fn flag_ownership_only_clears_owned_flags() {
        let mut fo = FlagOwnership::default();
        let mut sets = Vec::new();
        let mut clears = Vec::new();
        fo.sync_desired(&[20, 23], |f| sets.push(f), |f| clears.push(f));
        assert_eq!(sets, vec![20, 23]);
        assert!(clears.is_empty());

        sets.clear();
        fo.sync_desired(&[23, 5], |f| sets.push(f), |f| clears.push(f));
        assert_eq!(sets, vec![5]);
        assert_eq!(clears, vec![20]);

        clears.clear();
        fo.clear_all(|f| clears.push(f));
        clears.sort();
        assert_eq!(clears, vec![5, 23]);
        assert!(fo.is_empty());
    }

    #[test]
    fn ground_pound_modes_respect_cap_release_and_watchdog() {
        let victim = EntityHandle { lo: 1, hi: 2 };
        let mut gp = GroundPoundTracker::default();
        gp.enter(victim, 1000);

        // Off mode never protects.
        assert!(!gp.should_protect(GroundPoundMode::Off, 5, 1100));

        // Extended mode protects & holds release up to cap then stops.
        assert!(gp.should_protect(GroundPoundMode::Extended, 2, 1100));
        assert!(gp.should_hold_release_flag(GroundPoundMode::Extended, 2, 1100));
        gp.on_hit(1200);
        assert!(gp.should_protect(GroundPoundMode::Extended, 2, 1250));
        gp.on_hit(1400);
        assert!(!gp.should_protect(GroundPoundMode::Extended, 2, 1450));
        assert!(!gp.should_hold_release_flag(GroundPoundMode::Extended, 2, 1450));

        // Infinite mode ignores hit cap, holds release flag, respects cancel & 6s watchdog.
        assert!(gp.should_protect(GroundPoundMode::Infinite, 2, 3000));
        assert!(gp.should_hold_release_flag(GroundPoundMode::Infinite, 2, 3000));
        assert!(!gp.should_protect(GroundPoundMode::Infinite, 2, 8000));
        gp.on_hit(8100);
        assert!(gp.should_protect(GroundPoundMode::Infinite, 2, 8200));
        gp.release_requested = true;
        assert!(!gp.should_protect(GroundPoundMode::Infinite, 2, 8250));
        assert!(!gp.should_hold_release_flag(GroundPoundMode::Infinite, 2, 8250));
    }
}
