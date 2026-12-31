//! Core melee combat engine for Brutal Combat.
//!
//! Pure state-machine logic (`ComboTracker`, `HitStopState`, `GroundPoundTracker`,
//! `FlagOwnership`, `PcfOwnership`) is separated from native calls so it can be unit-tested
//! thoroughly via `cargo test`.

use std::collections::{HashMap, HashSet};

use pengvin_mod::input::{
    PAD_B, PAD_LEFT_SHOULDER, PAD_Y, VK_BACK, VK_C, VK_ESCAPE, VK_G, VK_H, VK_SPACE,
};
use pengvin_mod::{Host, LogLevel};

use crate::config::{
    AiAttackCadence, BrawlerAiTier, CombatStyleMode, GroundPoundMode, PlayerStylePreset, Settings,
};
use crate::natives::{
    BONE_HEAD, BONE_L_FOOT, BONE_R_FOOT, BONE_SPINE3, BRAWLING_STYLE_BOSS, BrawlMoves, Concussion,
    DAMAGE_PACK_BODY_ZONES, DAMAGE_PACK_HEAD_NECK, DAMAGE_TYPE_MELEE, EntityHandle, EnvMeleeGuard,
    GroundStabTable, GroundStrikePool, HEAVY_BLADE_GROUND_CHOPS, KNIFE_GROUND_STABS, MeleeClass,
    PedPoolReader, PlayerReach, STOMP_ACTIONS, TitleNatives, Vec3, adf, cam_shake, combat_attr,
    combat_float, combat_profile, grapple_posture, health_state, is_head_or_neck_bone,
    is_one_hand_blunt_tool, melee_ability, melee_action_mask, melee_ring, pcf, rbf, speech_event,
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

/// Tracks exact pre-override values for `SET_PED_CONFIG_FLAG` bits modified by this mod so every
/// touched flag restores cleanly to its original engine value.
#[derive(Clone, Debug, Default)]
pub struct PcfOwnership {
    saved: HashMap<u32, bool>,
}

impl PcfOwnership {
    pub fn sync_desired(
        &mut self,
        desired: &[(u32, bool)],
        mut on_get: impl FnMut(u32) -> bool,
        mut on_set: impl FnMut(u32, bool),
    ) {
        let to_restore: Vec<(u32, bool)> = self
            .saved
            .iter()
            .filter(|(flag, _)| !desired.iter().any(|(df, _)| df == *flag))
            .map(|(&f, &orig)| (f, orig))
            .collect();
        for (flag, orig) in to_restore {
            self.saved.remove(&flag);
            on_set(flag, orig);
        }
        for &(flag, val) in desired {
            if let std::collections::hash_map::Entry::Vacant(e) = self.saved.entry(flag) {
                let orig = on_get(flag);
                e.insert(orig);
                if orig != val {
                    on_set(flag, val);
                }
            }
        }
    }

    pub fn restore_all(&mut self, mut on_set: impl FnMut(u32, bool)) {
        for (flag, orig) in self.saved.drain() {
            on_set(flag, orig);
        }
    }
}

/// Pure continuing ground-and-pound tracker.
#[derive(Clone, Debug, Default)]
pub struct GroundPoundTracker {
    pub active: bool,
    pub victim: EntityHandle,
    pub hits_landed: i32,
    pub last_activity_ms: u32,
    pub last_state_strike_ms: u32,
    pub prev_grapple_state: i32,
    pub pre_mount_hp: i32,
    pub finish_hp_applied: bool,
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
            self.last_state_strike_ms = 0;
            self.prev_grapple_state = -1;
            self.pre_mount_hp = 0;
            self.finish_hp_applied = false;
            self.release_requested = false;
            self.last_logged_action = 0;
        }
    }

    pub fn on_hit(&mut self, now_ms: u32) {
        if self.active {
            self.hits_landed = self.hits_landed.saturating_add(1);
            self.last_activity_ms = now_ms;
            self.last_state_strike_ms = now_ms;
        }
    }

    pub fn on_grapple_state(&mut self, state: i32, now_ms: u32) {
        if !self.active {
            return;
        }
        // State 3 = active grapple strike/action, state 4 = struggle.
        if state == 3 || state == 4 {
            self.last_activity_ms = now_ms;
        }
        // Count strike transitions into state 3 even if 5% melee scale produced 0 integer HP drop,
        // debounced against `on_hit` so a single punch is never double-counted.
        if state == 3
            && self.prev_grapple_state != 3
            && now_ms.wrapping_sub(self.last_state_strike_ms) >= 350
        {
            self.hits_landed = self.hits_landed.saturating_add(1);
            self.last_state_strike_ms = now_ms;
        }
        self.prev_grapple_state = state;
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
        _mode: GroundPoundMode,
        _max_hits: i32,
        _now_ms: u32,
    ) -> bool {
        // Never set `ADF_GRAPPLE_RELEASE` (bit 34) on the player — Task 0x84 uses bit 34 to
        // suppress the player's own release/get-off input (`0x4be9d41a`), trapping the player
        // in the mount until idle timeout.
        false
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
            if let Some(cur) = n.get_damage_modifier_for_type(ped, DAMAGE_TYPE_MELEE)
                && cur.is_finite()
                && cur >= 0.0
                && (cur - self.applied_mod).abs() > 0.03
            {
                self.orig_mod = cur;
            }
            needs_set = true;
        }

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

// Several presets set the same flags. Snapshot each change once, then release
// the whole set before switching presets or applying another combat profile.
#[derive(Default)]
struct SavedCombatTuning {
    modes: (bool, bool, bool),
    attrs: Vec<(u32, bool)>,
    floats: Vec<(u32, f32, f32)>,
    movement: Option<i32>,
    range: Option<i32>,
}

impl SavedCombatTuning {
    fn apply(
        &mut self,
        n: TitleNatives,
        h: EntityHandle,
        attrs: &[(u32, bool)],
        floats: &[(u32, f32)],
    ) {
        for &(attr, desired) in attrs {
            if n.try_combat_attribute(h, attr) == Some(!desired) {
                self.attrs.push((attr, !desired));
                n.set_ped_combat_attribute(h, attr, desired);
            }
        }
        for &(idx, desired) in floats {
            if let Some(prev) = n.get_combat_float(h, idx)
                && prev.is_finite()
                && prev != desired
            {
                self.floats.push((idx, prev, desired));
                n.set_combat_float(h, idx, desired);
            }
        }
    }

    fn restore(&mut self, n: TitleNatives, h: EntityHandle) {
        for (attr, prev) in self.attrs.drain(..) {
            if n.try_combat_attribute(h, attr) == Some(!prev) {
                n.set_ped_combat_attribute(h, attr, prev);
            }
        }
        for (idx, prev, desired) in self.floats.drain(..) {
            if n.get_combat_float(h, idx) == Some(desired) {
                n.set_combat_float(h, idx, prev);
            }
        }
        if let Some(prev) = self.movement.take()
            && n.combat_movement(h) == Some(2)
        {
            n.set_ped_combat_movement(h, prev);
        }
        if let Some(prev) = self.range.take()
            && n.combat_range(h) == Some(0)
        {
            n.set_ped_combat_range(h, prev);
        }
        self.modes = (false, false, false);
    }
}

/// Tracks the last value we wrote, separately for every fighter.
#[derive(Default)]
struct FightSweat {
    // Some while we own the override, even if an outfit replaces the intensity.
    baseline: Option<f32>,
    amount: f32,
    checked_legacy: bool,
    hair: bool,
    last_ms: u32,
}

impl FightSweat {
    fn release_hair(&mut self, n: TitleNatives, ped: EntityHandle) {
        if std::mem::take(&mut self.hair) {
            n.set_hair_wetness(ped, 0.0);
        }
    }

    fn release(&mut self, n: TitleNatives, ped: EntityHandle) {
        self.release_hair(n, ped);
        if let Some(baseline) = self.baseline.take() {
            // Preserve a replacement intensity, but always unlock natural drying.
            let unchanged = n.ped_sweat(ped) == Some(self.amount);
            n.release_ped_sweat(ped, unchanged.then_some(baseline));
        }
        self.amount = 0.0;
    }

    fn check_legacy_player(&mut self, n: TitleNatives, ped: EntityHandle) {
        if !self.checked_legacy
            && let Some(amount) = n.ped_sweat(ped)
        {
            self.checked_legacy = true;
            // Earlier releases wrote percentages to a normalized field.
            if amount > 1.0 && amount <= 100.0 {
                n.release_ped_sweat(ped, Some(0.0));
            }
        }
    }

    fn apply(&mut self, n: TitleNatives, ped: EntityHandle, delta: f32, hair: bool, now: u32) {
        let Some(current) = n.ped_sweat(ped) else {
            return;
        };
        if self.baseline.is_some() && current != self.amount {
            self.release(n, ped);
            return;
        }
        if !(0.0..=1.0).contains(&current) {
            return;
        }
        let amount = (current + delta).min(1.0);
        if amount <= self.baseline.unwrap_or(current) {
            self.release(n, ped);
            return;
        }
        if n.set_ped_sweat(ped, amount) {
            self.baseline.get_or_insert(current);
            self.amount = amount;
            self.last_ms = now;
            if hair && amount >= 0.36 - f32::EPSILON {
                self.hair |= n.set_hair_wetness(ped, amount);
            } else {
                self.release_hair(n, ped);
            }
        }
    }

    fn tick(
        &mut self,
        n: TitleNatives,
        ped: EntityHandle,
        cfg: Settings,
        fighting: bool,
        now: u32,
    ) {
        if self.baseline.is_none() {
            return;
        }
        // A wardrobe change can replace the intensity between hits while
        // combat is still active. A failed read alone is not a replacement.
        if !cfg.fight_sweat
            || n.ped_sweat(ped)
                .is_some_and(|current| current != self.amount)
        {
            self.release(n, ped);
            return;
        }
        if !cfg.sweaty_hair {
            self.release_hair(n, ped);
        }
        if fighting {
            self.last_ms = now;
            return;
        }
        // Match the old 60 fps fade speed, limiting native writes to 10 Hz.
        let elapsed = now.wrapping_sub(self.last_ms);
        if elapsed >= 100 {
            self.apply(n, ped, -(elapsed as f32) * 0.00009, cfg.sweaty_hair, now);
        }
    }
}

struct TrackedOpponent {
    handle: EntityHandle,
    last_hp: i32,
    max_hp: i32,
    hits_taken: u32,
    head_hits: u32,
    is_human: bool,
    is_spared: bool,
    was_ragdoll: bool,
    last_seen_ms: u32,
    last_hit_ms: u32,
    last_splat_ms: u32,
    last_stumble_ms: u32,
    rocked_until_ms: u32,
    bleed_intensity: f32,
    sweat: FightSweat,
    props_knocked: bool,
    groggy_applied: bool,
    exec_vuln_applied: bool,
    limb_broken: bool,
    wakeups_configured: i32,
    ai_tier_applied: BrawlerAiTier,
    melee_only_owned: bool,
    execute_owned: bool,
    cadence_applied: AiAttackCadence,
    tuning: SavedCombatTuning,
    flags: FlagOwnership,
    target_flags: FlagOwnership,
    pcf: PcfOwnership,
}

// ---------------------------------------------------------------------------
// Main CombatEngine
// ---------------------------------------------------------------------------

pub struct CombatEngine {
    pool: PedPoolReader,
    env_guard: EnvMeleeGuard,
    ground_stab_table: GroundStabTable,
    player: EntityHandle,
    reach: PlayerReach,
    concussion: Concussion,
    moves: BrawlMoves,
    move_down: bool,
    last_move: u32,
    player_last_hp: i32,
    player_sweat: FightSweat,
    player_flags: FlagOwnership,
    player_scale: PlayerScaleGuard,
    stamina: StaminaGuard,
    ai_dmg_applied: Option<f32>,
    vocals_override_active: bool,
    stance_forced: bool,
    applied_player_preset: PlayerStylePreset,
    style_overridden: bool,
    combo: ComboTracker,
    hitstop: HitStopState,
    ground_pound: GroundPoundTracker,
    last_stomp_swap_ms: u32,
    last_grapple_assist_ms: u32,
    corpse_stab_action: u32,
    corpse_stab_start_ms: u32,
    corpse_stab_fired: bool,
    corpse_stab_cycle: usize,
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
            env_guard: EnvMeleeGuard::new(host),
            ground_stab_table: GroundStabTable::new(host),
            player: EntityHandle::ZERO,
            reach: PlayerReach::default(),
            concussion: Concussion::default(),
            moves: BrawlMoves::default(),
            move_down: false,
            last_move: 0,
            player_last_hp: 0,
            player_sweat: FightSweat::default(),
            player_flags: FlagOwnership::default(),
            player_scale: PlayerScaleGuard::default(),
            stamina: StaminaGuard::default(),
            ai_dmg_applied: None,
            vocals_override_active: false,
            stance_forced: false,
            applied_player_preset: PlayerStylePreset::Default,
            style_overridden: false,
            combo: ComboTracker::default(),
            hitstop: HitStopState::default(),
            ground_pound: GroundPoundTracker::default(),
            last_stomp_swap_ms: 0,
            last_grapple_assist_ms: 0,
            corpse_stab_action: 0,
            corpse_stab_start_ms: 0,
            corpse_stab_fired: false,
            corpse_stab_cycle: 0,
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

    pub fn ground_stab_table_available(&self) -> bool {
        self.ground_stab_table.is_supported()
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
        if !n.does_entity_exist(target)
            && let Some(p_pos) = n.get_entity_coords(player, true)
        {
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
            n.set_ped_melee_ability(player, melee_ability::DEFAULT);
        }
        self.style_overridden = false;
        self.applied_player_preset = PlayerStylePreset::Default;
        host.toast("Brutal Combat: reset player fighting style.", 2000);
    }

    /// Restores every engine value modified by Brutal Combat (called on disable, loading, death,
    /// protagonist swap, and shutdown).
    pub fn restore_all(&mut self, host: Host) {
        let n = TitleNatives::new(host.natives());
        self.concussion.tick(host, n, 0, false);
        self.reach.sync(host, &self.pool, n, self.player, false);
        self.player_last_hp = 0;
        self.moves = BrawlMoves::default();
        self.restore_hitstop(n);
        self.player_scale.restore(n);
        self.stamina.restore(n);
        self.env_guard.restore(host);
        self.ground_stab_table.restore(host);
        self.corpse_stab_action = 0;
        self.corpse_stab_fired = false;

        if self.ai_dmg_applied.take().is_some() {
            n.reset_ai_melee_weapon_damage_modifier();
        }
        if self.vocals_override_active {
            for id in speech_event::ALL_BRAWL {
                n.remove_speech_event_override(id);
            }
            self.vocals_override_active = false;
        }

        let player = self.player;
        if player.is_valid() && n.does_entity_exist(player) {
            self.player_sweat.release(n, player);
            self.player_flags
                .clear_all(|f| n.clear_melee_action_disable_flag(player, f));
            if self.stance_forced {
                n.clear_ped_combat_stance(player);
                n.set_action_mode_forced_for_player(false);
            }
            if self.style_overridden || self.applied_player_preset != PlayerStylePreset::Default {
                n.reset_ped_brawling_style(player);
                n.set_ped_melee_ability(player, melee_ability::DEFAULT);
            }
        } else {
            self.player_flags = FlagOwnership::default();
            if self.stance_forced {
                n.set_action_mode_forced_for_player(false);
            }
        }
        self.stance_forced = false;
        self.style_overridden = false;
        self.applied_player_preset = PlayerStylePreset::Default;

        self.clear_all_opponents(n);
        self.ground_pound.reset();
        self.combo.reset();
        self.player_sweat = FightSweat::default();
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
            opp.target_flags = FlagOwnership::default();
            opp.pcf = PcfOwnership::default();
            return;
        }
        let h = opp.handle;
        opp.sweat.release(n, h);
        opp.flags
            .clear_all(|f| n.clear_melee_action_disable_flag(h, f));
        opp.target_flags
            .clear_all(|f| n.clear_target_action_disable_flag(h, f));
        opp.pcf
            .restore_all(|flag, orig| n.set_ped_config_flag(h, flag, orig));
        Self::release_brawl(n, opp);
        if opp.groggy_applied {
            n.fake_set_ped_loco_injured(h, false, 0.0);
            opp.groggy_applied = false;
        }
        if opp.exec_vuln_applied {
            n.set_entity_vulnerable_to_execution(h, false);
            opp.exec_vuln_applied = false;
        }
    }

    fn release_brawl(n: TitleNatives, opp: &mut TrackedOpponent) {
        let h = opp.handle;
        opp.tuning.restore(n, h);
        if std::mem::take(&mut opp.melee_only_owned) {
            n.set_melee_only(h, false);
        }
        if std::mem::take(&mut opp.execute_owned)
            && n.get_ped_combat_attribute(h, combat_attr::CAN_EXECUTE_TARGET)
        {
            n.set_ped_combat_attribute(h, combat_attr::CAN_EXECUTE_TARGET, false);
        }
        if opp.cadence_applied != AiAttackCadence::Vanilla {
            Self::reset_attack_cadence(n, h);
            opp.cadence_applied = AiAttackCadence::Vanilla;
        }
    }

    fn reset_attack_cadence(n: TitleNatives, h: EntityHandle) {
        n.set_ped_melee_attack_timer(h, 0.0, 0.0, melee_ring::PRIMARY);
        n.set_ped_melee_attack_timer(h, 0.0, 0.0, melee_ring::SECONDARY);
        n.set_ped_melee_attack_timer(h, 0.0, 0.0, melee_ring::CHARGING);
        n.set_ped_melee_attack_timer(h, 0.0, 0.0, melee_ring::OUTER);
    }

    fn clear_all_opponents(&mut self, n: TitleNatives) {
        for (_, mut opp) in self.opponents.drain() {
            Self::restore_opponent(n, &mut opp);
        }
    }

    /// Per-frame script tick entry point.
    pub fn tick(&mut self, host: Host, cfg: Settings, player_ready: bool) {
        let n = TitleNatives::new(host.natives());

        let any_active_state = self.player_sweat.baseline.is_some()
            || self.reach.active()
            || self.concussion.active()
            || self.ground_stab_table.is_swapped()
            || self.player_scale.active
            || self.hitstop.active
            || !self.player_flags.is_empty()
            || !self.opponents.is_empty()
            || self.ai_dmg_applied.is_some()
            || self.stamina.active
            || self.vocals_override_active
            || self.stance_forced
            || self.env_guard.is_active()
            || self.style_overridden
            || self.applied_player_preset != PlayerStylePreset::Default;

        if !cfg.enabled || !player_ready {
            if any_active_state {
                self.restore_all(host);
            }
            self.player_sweat.checked_legacy = false;
            return;
        }

        // Pause safely during loading screens, fade-outs, or cutscenes.
        if n.is_loading_screen_active() || n.is_screen_faded_out() || n.is_cutscene_playing() {
            if any_active_state {
                self.restore_all(host);
            }
            self.player_sweat.checked_legacy = false;
            return;
        }

        let player = n.player_ped_id();
        if !n.does_entity_exist(player) || n.is_entity_dead(player) {
            if any_active_state {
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
        self.player_sweat.check_legacy_player(n, player);

        let now_ms = n.get_unscaled_timer_ms();

        // 1. Poll active hit-stop pulse first so timing stays crisp.
        self.poll_hitstop(n, now_ms);

        // 2. Skip combat intervention while driving/riding a vehicle (restoring melee scale).
        if n.is_ped_in_any_vehicle(player) {
            self.reach.sync(host, &self.pool, n, player, false);
            self.concussion.tick(host, n, now_ms, false);
            self.clear_all_opponents(n);
            self.player_last_hp = 0;
            self.player_scale.restore(n);
            self.player_sweat.release(n, player);
            self.player_flags
                .clear_all(|f| n.clear_melee_action_disable_flag(player, f));
            if self.stance_forced {
                n.clear_ped_combat_stance(player);
                n.set_action_mode_forced_for_player(false);
                self.stance_forced = false;
            }
            self.ground_pound.reset();
            return;
        }

        // 3. Expire idle combo timer and decay player sweat gradually.
        if self.combo.expire_if_idle(now_ms, cfg.combo_reset_sec) && cfg.debug_log {
            host.log(LogLevel::Debug, "Combo expired after inactivity");
        }

        // 4. Determine player's active melee weapon class, active CMeleeAction, & melee target.
        let weapon = n.get_selected_ped_weapon(player);
        let weapon_class = MeleeClass::classify(weapon, n.is_weapon_melee(weapon));
        let in_melee = n.is_ped_in_melee_combat(player);
        self.player_sweat.tick(n, player, cfg, in_melee, now_ms);
        let melee_target = n.get_melee_target_for_ped(player);
        let is_grappling = n.get_ped_is_grappling(player);
        let active_action = self.pool.active_melee_action(host, player);

        self.reach.sync(
            host,
            &self.pool,
            n,
            player,
            cfg.extended_reach
                && weapon_class != MeleeClass::None
                && (in_melee || is_grappling || melee_target.is_valid()),
        );
        self.concussion.tick(host, n, now_ms, cfg.concussion_pulse);
        let input = host.input();
        let pressed = input.is_key_down(VK_H);
        let just_pressed = pressed && !self.move_down;
        self.move_down = pressed;
        if cfg.special_moves
            && !cfg.training_mode
            && cfg.combat_style_mode == CombatStyleMode::Standard
            && self.moves.scan(host, &self.ground_stab_table).is_some()
            && just_pressed
            && !input.is_key_down(pengvin_mod::input::VK_SHIFT)
            && !input.is_key_down(pengvin_mod::input::VK_CONTROL)
            && now_ms.wrapping_sub(self.last_move) >= 1200
            && weapon_class == MeleeClass::Unarmed
            && (in_melee || is_grappling)
            && n.does_entity_exist(melee_target)
            && !n.is_ped_a_player(melee_target)
            && n.is_ped_human(melee_target)
            && !n.is_entity_dead(melee_target)
            && !n.is_ped_ragdoll(melee_target)
            && !n.is_incapacitated(player)
            && !n.is_ped_ragdoll(player)
            && !(cfg.spare_story_peds && n.is_entity_a_mission_entity(melee_target))
            && let Some(action) = self
                .moves
                .choose(host, &self.ground_stab_table, is_grappling)
        {
            self.last_move = now_ms;
            let accepted = n.try_special_move(player, action);
            if cfg.debug_log {
                host.log(
                    LogLevel::Debug,
                    &format!("Brawl move {action:08x} accepted={accepted}"),
                );
            }
        }
        // 5. Global modifiers: AI damage, stamina, brawl speech overrides, env ranges, player style.
        self.update_global_modifiers(host, n, player, cfg, in_melee || is_grappling);

        // 6. Include newly engaged attackers before attributing damage to the player.
        let Some(player_pos) = n.get_entity_coords(player, true) else {
            return;
        };
        self.refresh_candidates(host, n, player, player_pos, melee_target, now_ms);

        // 7. Head-hit feedback and training mode damage refunds.
        self.update_player_training(host, n, player, cfg, now_ms);

        // 8. Engine-native ground-stab / ground-chop / 1-hand blunt ground-blow table swap
        //    (replaces stomp CMeleeAction bodies while holding a matching weapon, with corpse
        //    impact feedback on dead bodies and a native fallback on unsupported builds).
        let desired_ground_pool = if cfg.ground_stabs {
            match weapon_class {
                MeleeClass::HeavyBlade => Some(GroundStrikePool::Chops),
                MeleeClass::LightBlade => Some(GroundStrikePool::Stabs),
                _ if is_one_hand_blunt_tool(weapon) => Some(GroundStrikePool::Blows),
                _ => None,
            }
        } else {
            None
        };
        let player_performing_melee = active_action.is_some()
            || n.is_ped_performing_melee_action(player, melee_action_mask::ANY, 0);
        self.ground_stab_table.sync(
            host,
            desired_ground_pool,
            player_performing_melee,
            cfg.debug_log,
            now_ms,
        );
        if self.ground_stab_table.is_swapped() {
            self.update_corpse_ground_strike(
                host,
                n,
                player,
                player_pos,
                active_action,
                weapon_class,
                cfg,
                now_ms,
            );
        } else if cfg.ground_stabs
            && weapon_class.is_blade()
            && !self.ground_stab_table.is_supported()
        {
            self.update_ground_stabs_fallback(
                host,
                n,
                player,
                player_pos,
                melee_target,
                active_action,
                weapon_class,
                cfg,
                now_ms,
            );
        } else {
            self.corpse_stab_action = 0;
            self.corpse_stab_fired = false;
        }

        // 9. Optional on-demand Grapple Assist (`G` / `LB + Y`) near an engaged opponent.
        if cfg.grapple_assist && !is_grappling && weapon_class != MeleeClass::None {
            self.update_grapple_assist(host, n, player, player_pos, melee_target, cfg, now_ms);
        }

        // 10. Continuing ground-and-pound & mounted knife-stab tracking (Off / Extended / Infinite).
        self.update_ground_pound(
            host,
            n,
            player,
            melee_target,
            is_grappling,
            weapon_class,
            cfg,
            now_ms,
        );

        // 11. Process tracked opponents (confirmed melee hits, injuries, Euphoria, AI, knockdowns).
        self.process_opponents(
            host,
            n,
            player,
            player_pos,
            melee_target,
            weapon_class,
            in_melee || is_grappling,
            cfg,
            now_ms,
        );

        // 12. Apply outgoing melee damage scaling (AFTER reading last frame's damage so damage is
        //     never measured against the next frame's scale).
        self.update_player_damage_scale(n, player, melee_target, weapon_class, cfg, now_ms);

        // 13. Sync owned `ADF_*` flags on player (prolonged blades, prevent disarm, fighting style
        //     rules, hyper-env brawling, ground-and-pound knockout/release control).
        self.update_player_adf_flags(n, player, melee_target, weapon_class, cfg, now_ms);

        // 14. Prune stale/despawned opponents periodically.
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
        host: Host,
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

        // Environmental melee detection range expansion ("Bar Fight Mode").
        self.env_guard.set_enabled(host, cfg.hyper_env_brawling);

        // Brawl taunts, victory flourishes, and combat riff speech overrides.
        if cfg.brawl_vocals && !self.vocals_override_active {
            for id in speech_event::ALL_BRAWL {
                n.add_speech_event_override(id, 1, true);
            }
            self.vocals_override_active = true;
        } else if !cfg.brawl_vocals && self.vocals_override_active {
            for id in speech_event::ALL_BRAWL {
                n.remove_speech_event_override(id);
            }
            self.vocals_override_active = false;
        }

        // Force ready fighting stance during melee brawls if enabled.
        let want_stance = cfg.force_combat_stance && active_fight;
        if want_stance && !self.stance_forced {
            n.enable_ped_combat_stance(player, true);
            n.set_action_mode_forced_for_player(true);
            self.stance_forced = true;
        } else if !want_stance && self.stance_forced {
            n.clear_ped_combat_stance(player);
            n.set_action_mode_forced_for_player(false);
            self.stance_forced = false;
        }

        // Player fighting style / melee ability preset selector.
        if cfg.player_style_preset != self.applied_player_preset {
            match cfg.player_style_preset {
                PlayerStylePreset::Default => {
                    n.set_ped_melee_ability(player, melee_ability::DEFAULT);
                    n.reset_ped_brawling_style(player);
                    self.style_overridden = false;
                }
                PlayerStylePreset::StreetTier1 => {
                    n.set_ped_melee_ability(player, melee_ability::TIER1);
                    n.reset_ped_brawling_style(player);
                    self.style_overridden = false;
                }
                PlayerStylePreset::BrawlerTier2 => {
                    n.set_ped_melee_ability(player, melee_ability::TIER2);
                    n.reset_ped_brawling_style(player);
                    self.style_overridden = false;
                }
                PlayerStylePreset::EliteFighter => {
                    n.set_ped_melee_ability(player, melee_ability::ELITE);
                    n.reset_ped_brawling_style(player);
                    self.style_overridden = false;
                }
                PlayerStylePreset::GymBro => {
                    n.set_ped_melee_ability(player, melee_ability::GYM_BRO);
                    n.reset_ped_brawling_style(player);
                    self.style_overridden = false;
                }
                PlayerStylePreset::SpecialArchetype => {
                    n.set_ped_melee_ability(player, melee_ability::SPECIAL);
                    n.reset_ped_brawling_style(player);
                    self.style_overridden = false;
                }
                PlayerStylePreset::BossBrawler => {
                    n.set_ped_melee_ability(player, melee_ability::ELITE);
                    n.set_ped_brawling_style(player, BRAWLING_STYLE_BOSS);
                    self.style_overridden = true;
                }
            }
            self.applied_player_preset = cfg.player_style_preset;
            if cfg.debug_log {
                host.log(
                    LogLevel::Debug,
                    &format!("Applied player style preset {:?}", cfg.player_style_preset),
                );
            }
        }
    }

    fn update_player_training(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        cfg: Settings,
        now_ms: u32,
    ) {
        let cur_hp = n.get_entity_health(player);
        let max_hp = n.get_entity_max_health(player).max(100);
        if (cfg.concussion_pulse || cfg.makeup_wear)
            && cur_hp > 0
            && cur_hp < self.player_last_hp
            && n.get_ped_last_damage_bone(player)
                .is_some_and(is_head_or_neck_bone)
            && self.opponents.keys().any(|&h| {
                n.does_entity_exist(h)
                    && n.has_entity_been_damaged_by_with_type(
                        player,
                        h,
                        DAMAGE_TYPE_MELEE as i32,
                        250,
                    )
            })
        {
            if cfg.concussion_pulse {
                self.concussion.hit(host, n, now_ms);
            }
            if cfg.makeup_wear {
                n.wear_makeup(host, player);
            }
        }
        if cfg.training_mode
            && self.player_last_hp > 0
            && cur_hp > 0
            && cur_hp < self.player_last_hp
        {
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
                head_hits: 0,
                is_human,
                is_spared,
                was_ragdoll: n.is_ped_ragdoll(h),
                last_seen_ms: now_ms,
                last_hit_ms: 0,
                last_splat_ms: 0,
                last_stumble_ms: 0,
                rocked_until_ms: 0,
                bleed_intensity: 0.0,
                sweat: FightSweat::default(),
                props_knocked: false,
                groggy_applied: false,
                exec_vuln_applied: false,
                limb_broken: false,
                wakeups_configured: 0,
                ai_tier_applied: BrawlerAiTier::Vanilla,
                melee_only_owned: false,
                execute_owned: false,
                cadence_applied: AiAttackCadence::Vanilla,
                tuning: SavedCombatTuning::default(),
                flags: FlagOwnership::default(),
                target_flags: FlagOwnership::default(),
                pcf: PcfOwnership::default(),
            },
        );
    }

    /// Applies impact feedback (hit-stop, rumble, camera shake, body damage packs, bone bleed,
    /// and bounded static blood splats) when a swapped ground-stab/chop/blow connects with a
    /// dead corpse (dead peds take 0 HP delta, so normal `on_melee_hit` does not fire on them).
    #[allow(clippy::too_many_arguments)]
    fn update_corpse_ground_strike(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        player_pos: Vec3,
        active_action: Option<crate::natives::ActiveMeleeAction>,
        weapon_class: MeleeClass,
        cfg: Settings,
        now_ms: u32,
    ) {
        let current_stomp_slot = active_action
            .map(|a| a.hash)
            .filter(|h| STOMP_ACTIONS.contains(h))
            .or_else(|| {
                STOMP_ACTIONS
                    .iter()
                    .copied()
                    .find(|&h| n.is_ped_performing_melee_action(player, 0, h))
            })
            .unwrap_or(0);

        if current_stomp_slot == 0 {
            self.corpse_stab_action = 0;
            self.corpse_stab_fired = false;
            return;
        }
        if current_stomp_slot != self.corpse_stab_action {
            self.corpse_stab_action = current_stomp_slot;
            self.corpse_stab_start_ms = now_ms;
            self.corpse_stab_fired = false;
            return;
        }
        if self.corpse_stab_fired || now_ms.wrapping_sub(self.corpse_stab_start_ms) < 380 {
            return;
        }
        self.corpse_stab_fired = true;

        // Find the closest dead human ped at the player's feet (living downed peds take real HP
        // damage and already trigger `on_melee_hit`, so skip them here to avoid double feedback).
        let mut best: Option<(f32, EntityHandle, Vec3)> = None;
        for opp in self.opponents.values() {
            if !opp.is_human
                || (cfg.spare_story_peds && opp.is_spared)
                || !n.does_entity_exist(opp.handle)
                || !n.is_entity_dead(opp.handle)
            {
                continue;
            }
            if let Some(pos) = n.get_entity_coords(opp.handle, false) {
                let d2 = player_pos.dist_sq(pos);
                if d2 <= 4.84 && best.is_none_or(|(bd, _, _)| d2 < bd) {
                    best = Some((d2, opp.handle, pos));
                }
            }
        }
        let Some((_, corpse, corpse_pos)) = best else {
            return;
        };

        let heavy = matches!(weapon_class, MeleeClass::HeavyBlade);
        self.trigger_hitstop(n, cfg, now_ms, if heavy { 1.05 } else { 0.85 });
        if cfg.controller_rumble {
            n.set_control_shake(if heavy { 110 } else { 75 }, if heavy { 200 } else { 165 });
        }
        if cfg.camera_impact_shake {
            n.shake_gameplay_cam(cam_shake::HAND_SHAKE, if heavy { 0.26 } else { 0.18 });
        }
        if cfg.facial_injuries {
            let zone_idx = self.corpse_stab_cycle % DAMAGE_PACK_BODY_ZONES.len();
            self.corpse_stab_cycle = self.corpse_stab_cycle.wrapping_add(1);
            let mult = (0.75 * cfg.blood_intensity).clamp(0.35, 1.5);
            n.apply_ped_damage_pack(corpse, DAMAGE_PACK_BODY_ZONES[zone_idx], 0.0, mult);
        }
        if cfg.bone_bleeding
            && weapon_class.is_blade()
            && let Some(opp) = self.opponents.get_mut(&corpse)
        {
            let next_bleed = (opp.bleed_intensity + 0.20 * cfg.blood_intensity).min(1.0);
            if opp.bleed_intensity <= 0.0 {
                n.set_bleeding_wound_effect(
                    corpse,
                    if heavy { 3 } else { 2 },
                    BONE_SPINE3,
                    Vec3::new(0.0, 0.05, 0.0),
                    Vec3::new(0.0, 1.0, 0.0),
                    next_bleed,
                );
            } else {
                n.update_bleeding_wound_effect(corpse, next_bleed);
            }
            opp.bleed_intensity = next_bleed;
        }
        if cfg.ground_blood_splats
            && let Some(opp) = self.opponents.get_mut(&corpse)
            && now_ms.wrapping_sub(opp.last_splat_ms) >= 650
        {
            opp.last_splat_ms = now_ms;
            let h_above = n.get_entity_height_above_ground(corpse).clamp(0.0, 2.5);
            let pos = Vec3::new(corpse_pos.x, corpse_pos.y, corpse_pos.z - h_above);
            n.add_static_blood_splat(pos, (0.30 * cfg.blood_intensity).clamp(0.15, 0.55));
        }
        if cfg.debug_log {
            host.log(
                LogLevel::Debug,
                &format!(
                    "Corpse ground-strike ({weapon_class:?}, slot=0x{current_stomp_slot:08X})"
                ),
            );
        }
    }

    /// Non-1.0.2.1 native fallback: index-matches `STOMP_ACTIONS[i]` to the corresponding
    /// ground-stab/chop hash via `TASK_PUT_PED_DIRECTLY_INTO_MELEE`.
    #[allow(clippy::too_many_arguments)]
    fn update_ground_stabs_fallback(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        player_pos: Vec3,
        melee_target: EntityHandle,
        active_action: Option<crate::natives::ActiveMeleeAction>,
        weapon_class: MeleeClass,
        cfg: Settings,
        now_ms: u32,
    ) {
        if now_ms.wrapping_sub(self.last_stomp_swap_ms) < 400 {
            return;
        }
        let already_ground_stab = active_action.is_some_and(|a| {
            KNIFE_GROUND_STABS.contains(&a.hash) || HEAVY_BLADE_GROUND_CHOPS.contains(&a.hash)
        });
        if already_ground_stab {
            return;
        }
        let stomp_idx = active_action
            .and_then(|a| STOMP_ACTIONS.iter().position(|&h| h == a.hash))
            .or_else(|| {
                STOMP_ACTIONS
                    .iter()
                    .position(|&h| n.is_ped_performing_melee_action(player, 0, h))
            });
        let Some(idx) = stomp_idx else {
            return;
        };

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
        let action = pool[idx];
        self.last_stomp_swap_ms = now_ms;

        let ok = n.task_put_ped_directly_into_melee(player, target, action);
        if cfg.debug_log {
            let orig_hash = STOMP_ACTIONS[idx];
            host.log(
                LogLevel::Debug,
                &format!(
                    "Ground-stab fallback ({weapon_class:?}, stomp=0x{orig_hash:08X}) -> action 0x{action:08X} ok={ok}"
                ),
            );
        }
    }

    fn player_pressed_grapple_assist(host: Host) -> bool {
        let input = host.input();
        if input.is_key_down(VK_G) {
            return true;
        }
        if let Some(pad) = input.pad_state(0)
            && (pad.buttons & (PAD_LEFT_SHOULDER | PAD_Y)) == (PAD_LEFT_SHOULDER | PAD_Y)
        {
            return true;
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn update_grapple_assist(
        &mut self,
        host: Host,
        n: TitleNatives,
        player: EntityHandle,
        player_pos: Vec3,
        melee_target: EntityHandle,
        cfg: Settings,
        now_ms: u32,
    ) {
        if now_ms.wrapping_sub(self.last_grapple_assist_ms) < 1200 {
            return;
        }
        if !Self::player_pressed_grapple_assist(host) {
            return;
        }
        if n.is_incapacitated(player) || n.is_ped_ragdoll(player) {
            return;
        }

        let mut target = EntityHandle::ZERO;
        if melee_target.is_valid()
            && n.does_entity_exist(melee_target)
            && let Some(pos) = n.get_entity_coords(melee_target, true)
            && player_pos.dist_sq(pos) <= 9.0
        {
            target = melee_target;
        }
        if !target.is_valid() {
            let mut best: Option<(f32, EntityHandle)> = None;
            for opp in self.opponents.values() {
                if !opp.is_human || (cfg.spare_story_peds && opp.is_spared) {
                    continue;
                }
                if !n.does_entity_exist(opp.handle)
                    || n.is_entity_dead(opp.handle)
                    || n.is_ped_dead_or_dying(opp.handle)
                    || n.is_ped_ragdoll(opp.handle)
                    || n.is_incapacitated(opp.handle)
                {
                    continue;
                }
                if let Some(pos) = n.get_entity_coords(opp.handle, true) {
                    let d2 = player_pos.dist_sq(pos);
                    if d2 <= 7.84 && best.is_none_or(|(bd, _)| d2 < bd) {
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
        if n.is_entity_dead(target)
            || n.is_ped_dead_or_dying(target)
            || n.is_ped_ragdoll(target)
            || n.is_incapacitated(target)
        {
            return;
        }
        if let Some(opp) = self.opponents.get(&target)
            && (!opp.is_human || (cfg.spare_story_peds && opp.is_spared))
        {
            return;
        }

        let ok = n.task_grapple(player, target, true);
        self.last_grapple_assist_ms = now_ms;
        if cfg.debug_log {
            host.log(
                LogLevel::Debug,
                &format!("Grapple Assist triggered -> ok={ok}"),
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
        weapon_class: MeleeClass,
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

        // Skip non-combat grapple postures (arresting or body dragging).
        let posture = n.get_ped_grapple_action(player);
        if posture == grapple_posture::GS_ARREST || posture == grapple_posture::GS_DRAGGING {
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

        if let Some(opp) = self.opponents.get(&victim)
            && (!opp.is_human || (cfg.spare_story_peds && opp.is_spared))
        {
            return;
        }

        // Distinguish true mounted ground-and-pound (victim lying flat on the ground) from standing
        // clinches (e.g., bent-over knee-to-face) using verified 1.0.2.1 skeleton world positions:
        // head-to-foot vertical delta is <0.55m when lying down vs ~1.05..1.65m when standing.
        //
        // Phase 1 (victim still conscious): leave vanilla behavior alone so the awake NPC can
        // naturally counter/kick you off if you hesitate AND your punches knock them out cleanly.
        // Phase 2 (victim knocked out on the floor, still mounted — the post-KO punches that
        // kill): engage continuing ground-and-pound, keeping HP in the unconscious non-lethal band
        // (18..24 HP, below `KnockedOutHealthToRecover = 30.0`) while leaving the player's own
        // release button (`ADF_GRAPPLE_RELEASE`) completely unblocked so you can exit anytime.
        let already_latched = self.ground_pound.active && self.ground_pound.victim == victim;
        if !already_latched {
            let victim_lying_flat = n
                .get_bone_world_pos(victim, BONE_HEAD)
                .zip(
                    n.get_bone_world_pos(victim, BONE_L_FOOT)
                        .or_else(|| n.get_bone_world_pos(victim, BONE_R_FOOT)),
                )
                .is_some_and(|(head, foot)| (head.z - foot.z).abs() < 0.55);
            let is_mounted = posture == grapple_posture::GS_MOUNTED || victim_lying_flat;
            if !is_mounted && !cfg.ground_pound_include_clinches {
                if self.ground_pound.active {
                    self.ground_pound.reset();
                }
                return;
            }
            // For unarmed/blunt mounts, wait until the mounted victim is actually knocked out
            // before engaging post-KO continuing ground-and-pound (so Phase 1 awake counters & KO
            // stay completely vanilla). For mounted blade stabs (`ground_stabs`), knives are
            // lethal and skip `HS_KnockedOut`, so engage immediately on mount before the first
            // lethal stab lands (release button still exits anytime; Extended mode finishes cleanly).
            let hs = n.get_ped_health_state(victim);
            let cur_hp = n.get_entity_health(victim);
            let victim_ko = n.was_ped_knocked_out(victim) || hs == health_state::KNOCKED_OUT;
            let mounted_blade_ready = weapon_class.is_blade() && cfg.ground_stabs;
            if is_mounted && !victim_ko && !mounted_blade_ready {
                return;
            }
            self.ground_pound.enter(victim, now_ms);
            self.ground_pound.pre_mount_hp = cur_hp;
        }

        let grapple_state = n.get_ped_grapple_state(player);
        self.ground_pound.on_grapple_state(grapple_state, now_ms);

        if cfg.debug_log && posture != self.ground_pound.last_logged_action {
            self.ground_pound.last_logged_action = posture;
            host.log(
                LogLevel::Debug,
                &format!(
                    "Post-KO ground-and-pound active: state={grapple_state} posture={} (0x{posture:08X}) hits={}",
                    grapple_posture::name(posture),
                    self.ground_pound.hits_landed
                ),
            );
        }

        if Self::player_pressed_release(host) {
            self.ground_pound.release_requested = true;
        }

        let protect =
            self.ground_pound
                .should_protect(cfg.ground_pound_mode, cfg.ground_pound_hits, now_ms);

        if let Some(opp) = self.opponents.get_mut(&victim) {
            // Never block victim breakouts during Phase 1 (awake); in Phase 2 the victim is
            // already knocked out, so no breakout disable flags are needed either.
            opp.flags
                .clear_all(|f| n.clear_melee_action_disable_flag(victim, f));

            if protect {
                // For unarmed post-KO ground-and-pound, keep HP in the unconscious non-lethal band
                // (`18..24 HP`, strictly below `KnockedOutHealthToRecover = 30.0` so they never
                // wake up, yet above `0` so post-KO punches don't kill). For lethal blade mounts
                // on a non-KO'd target, keep a slightly higher safety cushion (`35..45 HP`) so a
                // heavy mounted strike can't drop straight to 0 in a single frame.
                let victim_ko = n.was_ped_knocked_out(victim)
                    || n.get_ped_health_state(victim) == health_state::KNOCKED_OUT;
                let (min_hp, top_hp) = if weapon_class.is_blade() && !victim_ko {
                    (35, 45)
                } else {
                    (18, 24)
                };
                let hp = n.get_entity_health(victim);
                if hp > 0 && hp < min_hp && !n.is_entity_dead(victim) {
                    n.set_entity_health(victim, top_hp);
                    opp.last_hp = top_hp;
                }
            } else if !self.ground_pound.finish_hp_applied {
                // Extended hit count reached (or release requested): drop HP low so the next
                // punch cleanly kills/finishes if the player keeps swinging.
                self.ground_pound.finish_hp_applied = true;
                let hp = n.get_entity_health(victim);
                if hp > 10 && !n.is_entity_dead(victim) {
                    n.set_entity_health(victim, 10);
                    opp.last_hp = 10;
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
        melee_target: EntityHandle,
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
            let Some((opp_pos, dist)) = n
                .get_entity_coords(h, false)
                .map(|pos| (pos, player_pos.dist(pos)))
                .filter(|&(_, dist)| dist <= 22.0)
            else {
                // The normal flag sync below is skipped here. Release crowd flags
                // immediately instead of waiting for the 20 s stale-opponent prune.
                if let Some(opp) = self.opponents.get_mut(&h) {
                    opp.sweat.release(n, h);
                    Self::release_brawl(n, opp);
                    opp.pcf
                        .restore_all(|flag, orig| n.set_ped_config_flag(h, flag, orig));
                }
                continue;
            };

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

            let allow_ai_rules = is_human && !dead && !(cfg.spare_story_peds && is_spared);
            // Include the opening target and tolerate a brief lost lock after a hit.
            // Nearby bystanders must never inherit the brawl profile.
            let opp = &self.opponents[&h];
            let targeted = player_in_melee
                && dist < 4.5
                && (h == melee_target
                    || (opp.hits_taken > 0 && now_ms.wrapping_sub(opp.last_hit_ms) < 1500));
            let fighting = allow_ai_rules
                && (targeted || opp_in_melee || n.get_melee_target_for_ped(h) == player);
            if fighting {
                self.apply_opponent_rules(n, h, cfg);
            }
            if let Some(opp) = self.opponents.get_mut(&h) {
                opp.sweat.tick(n, h, cfg, fighting, now_ms);
                if !fighting {
                    Self::release_brawl(n, opp);
                } else {
                    if cfg.crowd_brawl_aggression {
                        if !opp.melee_only_owned {
                            opp.melee_only_owned = self.pool.claim_melee_only(host, n, h);
                        }
                    } else if std::mem::take(&mut opp.melee_only_owned) {
                        n.set_melee_only(h, false);
                    }
                    let ruthless = cfg.ruthless_bosses
                        && matches!(
                            cfg.brawler_ai_tier,
                            BrawlerAiTier::BossFighter
                                | BrawlerAiTier::BossRaina
                                | BrawlerAiTier::BossCokehead
                                | BrawlerAiTier::RelentlessAggro
                        );
                    if ruthless
                        && !opp.execute_owned
                        && n.try_combat_attribute(h, combat_attr::CAN_EXECUTE_TARGET) == Some(false)
                    {
                        n.set_ped_combat_attribute(h, combat_attr::CAN_EXECUTE_TARGET, true);
                        opp.execute_owned = true;
                    } else if !ruthless && std::mem::take(&mut opp.execute_owned) {
                        n.set_ped_combat_attribute(h, combat_attr::CAN_EXECUTE_TARGET, false);
                    }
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
                        ragdoll,
                        weapon_class,
                        cfg,
                        now_ms,
                    );
                }
            }

            // Longer knockdowns + fight hair dishevelment on knockdown transition.
            if is_human
                && !dead
                && ragdoll
                && !prev_ragdoll
                && self
                    .opponents
                    .get(&h)
                    .is_some_and(|o| now_ms.wrapping_sub(o.last_hit_ms) <= 1500)
            {
                if cfg.dishevel_hair {
                    n.add_ped_hair_messiness(h, 0.75, 0.35);
                }
                if cfg.longer_knockdowns_ms > 0
                    && !(cfg.spare_story_peds && is_spared)
                    && !n.is_ragdoll_timer_active(h)
                {
                    n.block_ped_getup_for_time(h, cfg.longer_knockdowns_ms);
                }
            }

            // Update cached HP, ragdoll state, rocked/guard-break PCF flags, groggy & execution.
            let post_hp = n.get_entity_health(h);
            if let Some(opp) = self.opponents.get_mut(&h) {
                opp.last_hp = post_hp;
                opp.was_ragdoll = ragdoll;
                opp.last_seen_ms = now_ms;

                let is_rocked = cfg.rocked_stagger
                    && allow_ai_rules
                    && !opp.limb_broken
                    && opp.rocked_until_ms != 0
                    && opp.rocked_until_ms.wrapping_sub(now_ms) < 0x8000_0000;
                let low_hp = post_hp > 0 && (post_hp as f32) <= (opp.max_hp as f32) * 0.35;

                // Sync owned `PCF_*` flags on opponent (all reversible).
                let mut desired_pcf: Vec<(u32, bool)> = Vec::with_capacity(8);
                if allow_ai_rules {
                    if cfg.knock_off_props {
                        desired_pcf.push((pcf::CAN_LOSE_PROPS_ON_DAMAGE, true));
                    }
                    if is_rocked {
                        desired_pcf.push((pcf::DISABLE_MELEE_BLOCKING, true));
                        desired_pcf.push((pcf::DISABLE_EVASIVE_STEP, true));
                        desired_pcf.push((pcf::DISABLE_STAMINA_REGEN, true));
                    }
                    if cfg.crowd_brawl_aggression && fighting {
                        desired_pcf.push((pcf::SHOUT_TO_GROUP_ON_PLAYER_MELEE, true));
                        desired_pcf.push((pcf::FORCE_IGNORE_MELEE_ACTIVE_COMBATANT, true));
                        desired_pcf.push((pcf::PREVENT_ALL_MELEE_TAUNTS, true));
                    }
                    if cfg.bone_bleeding && opp.bleed_intensity > 0.0 {
                        desired_pcf.push((pcf::FORCE_BLEEDING, true));
                    }
                }
                opp.pcf.sync_desired(
                    &desired_pcf,
                    |flag| n.get_ped_config_flag(h, flag),
                    |flag, val| n.set_ped_config_flag(h, flag, val),
                );

                // Execution vulnerability window on rocked / critically low-HP opponents.
                let want_exec_vuln = cfg.execution_windows
                    && allow_ai_rules
                    && !ragdoll
                    && (is_rocked
                        || (opp.hits_taken >= 3
                            && post_hp > 0
                            && (post_hp as f32) <= (opp.max_hp as f32) * 0.30));
                if want_exec_vuln && !opp.exec_vuln_applied {
                    n.set_entity_vulnerable_to_execution(h, true);
                    opp.exec_vuln_applied = true;
                } else if !want_exec_vuln && opp.exec_vuln_applied {
                    n.set_entity_vulnerable_to_execution(h, false);
                    opp.exec_vuln_applied = false;
                }

                // Groggy hurt stance when low HP during an active brawl.
                if cfg.groggy_when_hurt
                    && allow_ai_rules
                    && !ragdoll
                    && opp.hits_taken >= 3
                    && low_hp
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
        ragdoll: bool,
        weapon_class: MeleeClass,
        cfg: Settings,
        now_ms: u32,
    ) {
        self.combo.record_hit(now_ms);
        if self.ground_pound.active && self.ground_pound.victim == victim {
            self.ground_pound.on_hit(now_ms);
        }

        let bone = n.get_ped_last_damage_bone(victim);
        let head_hit = bone.is_none_or(is_head_or_neck_bone);

        // Only skip early-hit healing when the victim has ACTUALLY entered writhe/incapacitation
        // (e.g. holding a broken arm) — never bypass damage scaling or early-hit protection on
        // throws/takedowns (like Ippon throws) so fights stay long and never 1-shot KO.
        let writhing_or_incap = n.is_ped_in_writhe(victim) || n.is_incapacitated(victim);

        let (hits_taken, head_hits, is_human, is_spared, limb_broken) =
            if let Some(opp) = self.opponents.get_mut(&victim) {
                opp.hits_taken = opp.hits_taken.saturating_add(1);
                if head_hit {
                    opp.head_hits = opp.head_hits.saturating_add(1);
                }
                if writhing_or_incap {
                    opp.limb_broken = true;
                }
                opp.last_hit_ms = now_ms;
                (
                    opp.hits_taken,
                    opp.head_hits,
                    opp.is_human,
                    opp.is_spared,
                    opp.limb_broken,
                )
            } else {
                return;
            };

        let heavy_weapon = matches!(
            weapon_class,
            MeleeClass::HeavyBlade | MeleeClass::HeavyBlunt
        );

        // Early-hit HP floor: prevent 1-2 hit KOs on the first `min_hits_before_ko` strikes
        // WITHOUT blocking normal melee combo branches or cancelling arm-break/writhe states.
        let weapon_guarded = match weapon_class {
            MeleeClass::Unarmed | MeleeClass::Knuckles => cfg.scaling_enabled,
            MeleeClass::LightBlunt | MeleeClass::HeavyBlunt => {
                cfg.scaling_enabled && cfg.scale_blunt_weapons
            }
            MeleeClass::LightBlade | MeleeClass::HeavyBlade => {
                (cfg.scaling_enabled && cfg.scale_blade_weapons) || cfg.prolonged_blade_fights
            }
            MeleeClass::None => false,
        };
        let min_hits_floor = if cfg.prolonged_blade_fights && weapon_class.is_blade() {
            cfg.min_hits_before_ko.max(4)
        } else {
            cfg.min_hits_before_ko
        };
        if min_hits_floor > 0
            && weapon_guarded
            && !limb_broken
            && !writhing_or_incap
            && !(cfg.spare_story_peds && is_spared)
            && is_human
            && !dead
            && cur_hp > 0
            && (hits_taken as i32) < min_hits_floor
        {
            let early_floor = (max_hp * 50 / 100).max(55).min(max_hp);
            if cur_hp < early_floor {
                n.set_entity_health(victim, early_floor);
            }
        }

        // Training mode: refund non-fatal damage on sparring opponent (skip broken-arm writhe).
        if cfg.training_mode
            && !limb_broken
            && !writhing_or_incap
            && !dead
            && cur_hp > 0
            && drop > 0
        {
            let floor = (max_hp / 4).max(40);
            let refunded = (cur_hp + ((drop as f32) * 0.85).round() as i32)
                .max(floor)
                .min(max_hp);
            n.set_entity_health(victim, refunded);
        }

        // Hit-stop weight scales with weapon heaviness & finishing blow.
        let ko = dead || n.was_ped_knocked_out(victim);
        let weight = if ko || heavy_weapon {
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
            } else if heavy_weapon {
                (120, 200)
            } else if head_hit {
                (85, 165)
            } else {
                (60, 125)
            };
            n.set_control_shake(dur, freq);
        }

        // Subtle gameplay camera shake on heavy blows, head hits, and knockouts.
        if cfg.camera_impact_shake && (ko || heavy_weapon || head_hit || hits_taken % 3 == 0) {
            let amp = if ko {
                0.42
            } else if heavy_weapon {
                0.30
            } else if head_hit {
                0.20
            } else {
                0.14
            };
            n.shake_gameplay_cam(cam_shake::HAND_SHAKE, amp);
        }

        if !is_human {
            return;
        }

        // Pain vocals on solid strikes (skip on corpses).
        if cfg.brawl_vocals && !dead && (head_hit || heavy_weapon || hits_taken % 2 == 0) {
            let pain_id = if ko || heavy_weapon {
                7
            } else if head_hit {
                4
            } else {
                2
            };
            n.play_pain(victim, pain_id, (drop as f32).clamp(10.0, 80.0));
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

        // Fight hair dishevelment on head strikes or heavy blows.
        if cfg.dishevel_hair && (head_hit || heavy_weapon || ko) {
            let delta = if ko || heavy_weapon { 0.85 } else { 0.50 };
            n.add_ped_hair_messiness(victim, delta, 0.30);
        }

        // Opt-in Rocked Guard-Break window after stacked head strikes or heavy low-HP damage
        // (cleanly drops guard/sidestep/stamina regen without drunkness or ragdoll-contact flags,
        // avoiding mid-fight slaps, premature writhe, or physics float glitches).
        let low_hp = cur_hp > 0 && (cur_hp as f32) <= (max_hp as f32) * 0.40;
        let can_affect_ai =
            !dead && !limb_broken && !writhing_or_incap && !(cfg.spare_story_peds && is_spared);
        if cfg.rocked_stagger
            && can_affect_ai
            && !ragdoll
            && (head_hits >= 3 || (heavy_weapon && head_hit) || (low_hp && hits_taken >= 4))
            && let Some(opp) = self.opponents.get_mut(&victim)
        {
            opp.rocked_until_ms = now_ms.wrapping_add(4500);
        }

        // Optional Euphoria active-balance stumble on heavy blows to rocked/low-HP opponents.
        if cfg.euphoria_stumbles
            && can_affect_ai
            && !ragdoll
            && !self.ground_pound.active
            && (heavy_weapon || head_hits >= 4 || (low_hp && head_hit))
            && let Some(opp) = self.opponents.get_mut(&victim)
            && now_ms.wrapping_sub(opp.last_stumble_ms) >= 3500
        {
            opp.last_stumble_ms = now_ms;
            n.clear_ragdoll_blocking_flags(victim, rbf::MELEE_ALL);
            n.set_suppress_low_lod_ragdoll(victim, true);
            let _ = n.request_balance_stumble(victim, player, 420, 1100);
        }

        // Optional heavy-hit weapon disarm (knock held weapon out of an opponent's hand).
        if cfg.heavy_hit_disarm && can_affect_ai && !ragdoll && (hits_taken >= 3 || heavy_weapon) {
            let opp_weapon = n.get_selected_ped_weapon(victim);
            let opp_class = MeleeClass::classify(opp_weapon, n.is_weapon_melee(opp_weapon));
            if opp_class != MeleeClass::Unarmed && self.next_rand_01() < 0.35 {
                let dropped = n.make_ped_drop_weapon(victim);
                if cfg.debug_log && dropped.is_valid() {
                    host.log(
                        LogLevel::Debug,
                        &format!(
                            "Disarmed opponent weapon 0x{opp_weapon:08X} on hit #{hits_taken}"
                        ),
                    );
                }
            }
        }

        // Progressive fight sweat on both fighters.
        if cfg.fight_sweat {
            self.player_sweat
                .apply(n, player, 0.12, cfg.sweaty_hair, now_ms);
            if let Some(opp) = self.opponents.get_mut(&victim) {
                opp.sweat.apply(n, victim, 0.18, cfg.sweaty_hair, now_ms);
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
                if weapon_class.is_blade() {
                    let slash_idx = (hits_taken as usize + 1) % 4;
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

        // Multi-severity bone-attached bleeding effect (`variant` 0..5 verified in binary).
        if cfg.bone_bleeding
            && (weapon_class.is_blade() || hits_taken >= 4)
            && let Some(opp) = self.opponents.get_mut(&victim)
        {
            let next_bleed = (opp.bleed_intensity + 0.22 * cfg.blood_intensity).min(1.0);
            if opp.bleed_intensity <= 0.0 || (ko && weapon_class.is_blade()) {
                let target_bone = if head_hit { BONE_HEAD } else { BONE_SPINE3 };
                let variant = if ko && weapon_class.is_blade() {
                    5 // severe arterial bleedout on fatal blade strike
                } else if matches!(weapon_class, MeleeClass::HeavyBlade) {
                    3
                } else if matches!(weapon_class, MeleeClass::LightBlade) {
                    2
                } else {
                    1
                };
                n.set_bleeding_wound_effect(
                    victim,
                    variant,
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

        // Tougher Brawler AI profile tier (24 verified 1.0.2.1 combatbehaviour profiles).
        if cfg.brawler_ai_tier != BrawlerAiTier::Vanilla
            && opp.ai_tier_applied != cfg.brawler_ai_tier
        {
            let profile = match cfg.brawler_ai_tier {
                BrawlerAiTier::Vanilla => 0,
                BrawlerAiTier::Aggressive => combat_profile::STRONG_MELEE,
                BrawlerAiTier::Bouncer => combat_profile::BOUNCER_STRONG,
                BrawlerAiTier::GymBro => combat_profile::GYM_BRO,
                BrawlerAiTier::BossFighter => combat_profile::BOSS_SHACKFIGHT,
                BrawlerAiTier::GangHeavy => combat_profile::GANG_STRONG,
                BrawlerAiTier::RelentlessAggro => combat_profile::AGGRO_STRONG,
                BrawlerAiTier::HeavyBruiser => combat_profile::ST3_ENEMY_HEAVY,
                BrawlerAiTier::BossRaina => combat_profile::BOSS_RAINA,
                BrawlerAiTier::BossCokehead => combat_profile::BOSS_COKEHEAD,
                BrawlerAiTier::Tactical => combat_profile::POLICE_TACTICAL,
                BrawlerAiTier::Military => combat_profile::MILITARY,
                BrawlerAiTier::AggroUntrained => crate::natives::joaat(b"AGGRO_UNTRAINED"),
                BrawlerAiTier::AggroMix => crate::natives::joaat(b"AGGRO_MIX"),
                BrawlerAiTier::PoliceAmbientSchlubby => {
                    crate::natives::joaat(b"Police_Ambient_Schlubby")
                }
                BrawlerAiTier::GangFinalchapter => crate::natives::joaat(b"GANG_FINALCHAPTER"),
                BrawlerAiTier::GangGuardia => crate::natives::joaat(b"GANG_GUARDIA"),
                BrawlerAiTier::GangKingfishers => crate::natives::joaat(b"GANG_KINGFISHERS"),
                BrawlerAiTier::GangKoltandassoc => crate::natives::joaat(b"GANG_KOLTANDASSOC"),
                BrawlerAiTier::GangM7Mara => crate::natives::joaat(b"GANG_M7MARA"),
                BrawlerAiTier::GangPolillanegra => crate::natives::joaat(b"GANG_POLILLANEGRA"),
                BrawlerAiTier::GangFap => crate::natives::joaat(b"GANG_FAP"),
                BrawlerAiTier::GangPtt => crate::natives::joaat(b"GANG_PTT"),
                BrawlerAiTier::GangRussianmafia => crate::natives::joaat(b"GANG_RUSSIANMAFIA"),
                BrawlerAiTier::GangSan4San => crate::natives::joaat(b"GANG_SAN4SAN"),
            };
            if profile != 0 {
                opp.tuning.restore(n, h);
                n.set_ped_combat_info(h, profile);
                opp.ai_tier_applied = cfg.brawler_ai_tier;
            }
        }

        let modes = (
            cfg.fair_fistfights,
            cfg.crowd_brawl_aggression,
            cfg.ground_pound_mode != GroundPoundMode::Off,
        );
        if modes != opp.tuning.modes {
            let tuning = &mut opp.tuning;
            tuning.restore(n, h);
            tuning.modes = modes;
            if modes.0 {
                let attr_plan: &[(u32, bool)] = &[
                    (combat_attr::ALWAYS_EQUIP_BEST_WEAPON, false),
                    (combat_attr::ALWAYS_FIGHT, true),
                    (combat_attr::BLOCK_CHANGE_WHILE_INJURED, true),
                    (combat_attr::CAN_FIGHT_ARMED_WHEN_UNARMED, true),
                    (combat_attr::DISABLE_FLEE_FROM_COMBAT, true),
                    (combat_attr::PREFER_MELEE, true),
                    (combat_attr::ALLOW_PICKUP_BETTER_WEAPONS, false),
                    (combat_attr::DISABLE_FLEE_FROM_MELEE_ARMED, true),
                    (combat_attr::INTIMIDATED_WHEN_DISARMED, false),
                ];
                let float_plan: &[(u32, f32)] = &[
                    (combat_float::CHANCE_LAST_MAN_FLEE, 0.0),
                    (combat_float::WEAPON_PICKUP_CHANCE, 0.0),
                    (combat_float::ESCALATE_MELEE_WHEN_ATTACKED, 0.0),
                    (combat_float::ESCALATE_MELEE_WHEN_LOSING, 0.0),
                    (combat_float::ESCALATE_WHEN_ALLY_DOWNED, 0.0),
                    (combat_float::ESCALATE_NON_BLADE_VS_UNARMED, 0.0),
                ];
                tuning.apply(n, h, attr_plan, float_plan);
            }
            if modes.1 {
                let attr_plan: &[(u32, bool)] = &[
                    (combat_attr::ALWAYS_FIGHT, true),
                    (combat_attr::CAN_CHARGE, true),
                    (combat_attr::DISABLE_FLEE_FROM_COMBAT, true),
                    (combat_attr::QUIT_WHEN_TARGET_FLEES_FIGHT, false),
                ];
                let float_plan: &[(u32, f32)] = &[
                    (combat_float::CHANCE_LAST_MAN_FLEE, 0.0),
                    (combat_float::MIN_DISTANCE_TO_TARGET, 1.2),
                    (combat_float::TRIGGER_CHARGE_TIME_NEAR, 0.75),
                ];
                tuning.apply(n, h, attr_plan, float_plan);
                // No getter for the flee mask. Use the reversible combat attributes above.
                tuning.movement = n.combat_movement(h).filter(|v| *v != 2);
                tuning.range = n.combat_range(h).filter(|v| *v != 0);
                if tuning.movement.is_some() {
                    n.set_ped_combat_movement(h, 2);
                }
                if tuning.range.is_some() {
                    n.set_ped_combat_range(h, 0);
                }
            }
            if modes.2 {
                let plan: &[(u32, bool)] = &[
                    (combat_attr::PREFER_NOT_TO_TACKLE, false),
                    (combat_attr::ALLOW_TACKLE_RUNNING, true),
                    (combat_attr::CAN_CHARGE, true),
                ];
                tuning.apply(n, h, plan, &[]);
            }
        }

        // 4-Ring AI Melee Attack Cadence (`SET_PED_MELEE_ATTACK_TIMER`).
        if cfg.ai_attack_cadence != opp.cadence_applied {
            match cfg.ai_attack_cadence {
                AiAttackCadence::Vanilla => Self::reset_attack_cadence(n, h),
                AiAttackCadence::Aggressive => {
                    n.set_ped_melee_attack_timer(h, 50.0, 650.0, melee_ring::PRIMARY);
                    n.set_ped_melee_attack_timer(h, 120.0, 800.0, melee_ring::SECONDARY);
                    n.set_ped_melee_attack_timer(h, 85.0, 720.0, melee_ring::CHARGING);
                    n.set_ped_melee_attack_timer(h, 250.0, 1000.0, melee_ring::OUTER);
                }
                AiAttackCadence::Relentless => {
                    n.set_ped_melee_attack_timer(h, 0.0, 280.0, melee_ring::PRIMARY);
                    n.set_ped_melee_attack_timer(h, 50.0, 420.0, melee_ring::SECONDARY);
                    n.set_ped_melee_attack_timer(h, 25.0, 350.0, melee_ring::CHARGING);
                    n.set_ped_melee_attack_timer(h, 120.0, 650.0, melee_ring::OUTER);
                }
            }
            opp.cadence_applied = cfg.ai_attack_cadence;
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
        let gp_protect =
            self.ground_pound
                .should_protect(cfg.ground_pound_mode, cfg.ground_pound_hits, now_ms);
        let weapon_scales = match weapon_class {
            MeleeClass::Unarmed | MeleeClass::Knuckles => true,
            MeleeClass::LightBlunt | MeleeClass::HeavyBlunt => cfg.scale_blunt_weapons,
            MeleeClass::LightBlade | MeleeClass::HeavyBlade => {
                cfg.scale_blade_weapons || gp_protect
            }
            MeleeClass::None => false,
        };

        if !weapon_scales && !cfg.training_mode {
            self.player_scale.restore(n);
            return;
        }

        let target_spared = !cfg.training_mode
            && melee_target.is_valid()
            && self
                .opponents
                .get(&melee_target)
                .is_some_and(|o| !o.is_human || (cfg.spare_story_peds && o.is_spared));

        let desired = if target_spared {
            1.0
        } else if gp_protect {
            0.05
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

        // 0. Prevent 1-shot scripted killers during early hits while leaving normal melee combos
        //    open (early KOs are prevented smoothly by the HP floor in `on_melee_hit`).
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
                if !cfg.hyper_env_brawling {
                    desired.push(adf::KNOCKOUT_ENVIRONMENTAL);
                }
                desired.push(adf::STEALTH_KILL);
                if !weapon_class.is_blade() {
                    desired.push(adf::EXECUTION_KILL);
                }
            }
        }

        // 1. Prolonged blade fights: suppress instant stab executions, stealth kills, and
        //    takedowns on BOTH player and target until the opponent is low HP or already downed
        //    (so ground-stabs on downed NPCs always work cleanly).
        let mut desired_target_flags: Vec<u32> = Vec::with_capacity(4);
        if cfg.prolonged_blade_fights && weapon_class.is_blade() && !target_downed {
            let min_hits = cfg.min_hits_before_ko.max(4) as u32;
            let allow_finisher = target_info.is_some_and(|o| {
                o.hits_taken >= min_hits && (o.last_hp as f32) <= (o.max_hp as f32) * 0.30
            });
            if !allow_finisher {
                desired.push(adf::EXECUTION_KILL);
                desired.push(adf::STEALTH_KILL);
                desired.push(adf::TAKEDOWN);
                desired_target_flags.push(adf::EXECUTION_KILL);
                desired_target_flags.push(adf::STEALTH_KILL);
                desired_target_flags.push(adf::TAKEDOWN);
            }
        }

        // 2. Prevent unarmed-vs-melee-weapon instant grab-disarm-KO (set on BOTH actor and target
        //    so neither side triggers an automatic disarm branch).
        if cfg.prevent_auto_disarm && weapon_class.is_unarmed_or_knuckles() {
            desired.push(adf::DISARM);
            desired_target_flags.push(adf::DISARM);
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

        // 5. Post-KO continuing ground-and-pound & mounted blade stabs: never set
        //    `ADF_GRAPPLE_RELEASE` (bit 34) on the player so the title's own release button
        //    always exits the mount cleanly. Suppress fatal execution finishers during active
        //    mounted blade protection so heavy mounted strikes don't kill prematurely.
        let gp_protect =
            self.ground_pound
                .should_protect(cfg.ground_pound_mode, cfg.ground_pound_hits, now_ms);
        if gp_protect {
            if weapon_class.is_blade() {
                desired.push(adf::EXECUTION_KILL);
            }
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

        // Sync target-side disable flags (`SET_PED_TARGET_ACTION_DISABLE_FLAG`) on the current
        // melee target and clear any previously targeted opponent.
        for (&h, opp) in &mut self.opponents {
            let want: &[u32] = if h == melee_target && !target_spared {
                &desired_target_flags
            } else {
                &[]
            };
            opp.target_flags.sync_desired(
                want,
                |f| n.set_target_action_disable_flag(h, f),
                |f| n.clear_target_action_disable_flag(h, f),
            );
        }

        // 6. Hyper-Environmental Brawling: explicitly clear ambient environmental locks on player
        //    during active melee exchanges against non-spared opponents.
        if cfg.hyper_env_brawling
            && !target_spared
            && (melee_target.is_valid() || n.is_ped_in_melee_combat(player))
        {
            for bit in [
                adf::KNOCKOUT_ENVIRONMENTAL,
                adf::ENVIRONMENTAL_ATTACK,
                adf::ENVIRONMENTAL_WALL,
                adf::ENVIRONMENTAL_KICK,
                adf::ENVIRONMENTAL_THROW,
                adf::ENVIRONMENTAL_TARGET,
                adf::VEHICLE_TARGET,
            ] {
                n.clear_melee_action_disable_flag(player, bit);
            }
        }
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
        assert!(!hs.can_trigger(1000, cfg, 0.25));
        assert!(hs.can_trigger(1000, cfg, 1.0));
        let applied = hs.start(1000, cfg, 1.0, 1.0);
        assert!((applied - cfg.hitstop_time_scale).abs() < 1e-4);
        assert_eq!(hs.poll(1020, applied), HitStopPoll::Active);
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
    fn fight_sweat_fades_releases_and_respects_other_writers() {
        use crate::natives::hash;
        use pengvin_mod::hooks::{Natives, NativesApi};
        use std::cell::Cell;
        thread_local! {
            static AMOUNT: Cell<f32> = const { Cell::new(0.0) };
            static FORCED: Cell<bool> = const { Cell::new(false) };
            static HAIR: Cell<f32> = const { Cell::new(0.0) };
            static WRITES: Cell<usize> = const { Cell::new(0) };
        }
        extern "C" fn resolve(_: pengvin_mod::Utf8) -> u64 {
            0
        }
        extern "C" fn exists(_: u64) -> bool {
            true
        }
        extern "C" fn on_script_thread() -> bool {
            true
        }
        extern "C" fn script_thread() -> usize {
            1
        }
        unsafe extern "C" fn invoke(
            h: u64,
            args: *const u64,
            len: usize,
            out: *mut u64,
            cap: usize,
        ) -> bool {
            let args = unsafe { std::slice::from_raw_parts(args, len) };
            match (h, args) {
                (hash::GET_PED_SWEAT, [1, 2]) if cap == 1 => {
                    unsafe { out.write(AMOUNT.get().to_bits().into()) };
                    return true;
                }
                (hash::SET_PED_SWEAT, [1, 2, value]) => {
                    let v = f32::from_bits(*value as u32);
                    FORCED.set(v >= 0.0);
                    if v >= 0.0 {
                        AMOUNT.set(v);
                    }
                }
                (hash::CLEAR_PED_SWEAT, [1, 2]) => AMOUNT.set(0.0),
                (hash::HAIR_WETNESS, [1, 2, value]) => HAIR.set(f32::from_bits(*value as u32)),
                _ => return false,
            }
            WRITES.set(WRITES.get() + 1);
            true
        }
        let n = TitleNatives::new(Natives::new(NativesApi {
            resolve,
            exists,
            invoke,
            on_script_thread,
            script_thread,
        }));
        let ped = EntityHandle { lo: 1, hi: 2 };
        let mut cfg = Settings {
            sweaty_hair: true,
            ..Settings::default()
        };
        let mut sweat = FightSweat::default();
        for i in 0..3 {
            sweat.apply(n, ped, 0.12, true, i * 100);
        }
        assert!(FORCED.get() && (AMOUNT.get() - 0.36).abs() < 1e-6 && HAIR.get() > 0.0);
        sweat.tick(n, ped, cfg, true, 5000);
        assert!((AMOUNT.get() - 0.36).abs() < 1e-6);
        cfg.sweaty_hair = false;
        sweat.tick(n, ped, cfg, true, 5050);
        assert_eq!(HAIR.get(), 0.0);
        sweat.tick(n, ped, cfg, false, 6050);
        assert!((AMOUNT.get() - 0.27).abs() < 1e-6);
        sweat.tick(n, ped, cfg, false, 10050);
        assert!(!FORCED.get() && AMOUNT.get() == 0.0);
        sweat.apply(n, ped, 0.18, true, 11000);
        sweat.apply(n, ped, 0.18, true, 11500);
        cfg.fight_sweat = false;
        sweat.tick(n, ped, cfg, true, 11501);
        assert!(!FORCED.get() && AMOUNT.get() == 0.0 && HAIR.get() == 0.0);
        let writes = WRITES.get();
        sweat.release(n, ped);
        assert_eq!(WRITES.get(), writes);
        // Natural sweat is a baseline, not a reason to suppress the effect.
        AMOUNT.set(0.15);
        sweat.apply(n, ped, 0.12, false, 12000);
        assert!((AMOUNT.get() - 0.27).abs() < 1e-6);
        sweat.release(n, ped);
        assert!(!FORCED.get() && AMOUNT.get() == 0.15);
        for i in 0..12 {
            sweat.apply(n, ped, 0.12, true, 13000 + i);
        }
        assert!(FORCED.get() && AMOUNT.get() == 1.0 && HAIR.get() == 0.75);
        cfg.fight_sweat = true;
        cfg.sweaty_hair = true;
        sweat.tick(n, ped, cfg, true, 13999);
        assert!(FORCED.get() && HAIR.get() == 0.75);
        // A wardrobe swap can change the value without releasing our override.
        AMOUNT.set(0.55);
        sweat.tick(n, ped, cfg, true, 14000);
        assert!(!FORCED.get() && AMOUNT.get() == 0.55 && HAIR.get() == 0.0);
        sweat.apply(n, ped, 0.12, false, 15000);
        AMOUNT.set(0.0);
        sweat.apply(n, ped, 0.12, false, 15100);
        assert!(!FORCED.get() && AMOUNT.get() == 0.0);
        AMOUNT.set(12.0);
        FORCED.set(true);
        sweat.check_legacy_player(n, ped);
        assert!(!FORCED.get() && AMOUNT.get() == 0.0);
    }

    #[test]
    fn shared_tuning_restores_once_and_respects_external_edits() {
        use crate::natives::hash;
        use pengvin_mod::hooks::{Natives, NativesApi};
        use std::cell::Cell;
        thread_local! {
            static CHARGE: Cell<u64> = const { Cell::new(0) };
            static FLEE: Cell<u64> = const { Cell::new(0.75f32.to_bits() as u64) };
        }
        extern "C" fn resolve(_: pengvin_mod::Utf8) -> u64 {
            0
        }
        extern "C" fn exists(_: u64) -> bool {
            true
        }
        extern "C" fn on_script_thread() -> bool {
            true
        }
        extern "C" fn script_thread() -> usize {
            1
        }
        unsafe extern "C" fn invoke(
            hash: u64,
            args: *const u64,
            len: usize,
            out: *mut u64,
            cap: usize,
        ) -> bool {
            // The mock supports one attribute and one float. Reject all other reads.
            let args = unsafe { std::slice::from_raw_parts(args, len) };
            let (cell, set) = match (hash, args.get(2).copied().map(|v| v as u32)) {
                (hash::GET_PED_COMBAT_ATTRIBUTE, Some(combat_attr::CAN_CHARGE)) => (&CHARGE, false),
                (hash::SET_PED_COMBAT_ATTRIBUTES, Some(combat_attr::CAN_CHARGE)) => (&CHARGE, true),
                (hash::GET_COMBAT_FLOAT, Some(combat_float::CHANCE_LAST_MAN_FLEE)) => {
                    (&FLEE, false)
                }
                (hash::SET_COMBAT_FLOAT, Some(combat_float::CHANCE_LAST_MAN_FLEE)) => (&FLEE, true),
                _ => return false,
            };
            if set && len == 4 {
                cell.set(args[3]);
            } else if !set && cap == 1 {
                unsafe { out.write(cell.get()) };
            } else {
                return false;
            }
            true
        }

        let n = TitleNatives::new(Natives::new(NativesApi {
            resolve,
            exists,
            invoke,
            on_script_thread,
            script_thread,
        }));
        let ped = EntityHandle { lo: 1, hi: 2 };
        let mut tuning = SavedCombatTuning::default();
        let attrs = [
            (combat_attr::CAN_CHARGE, true),
            (combat_attr::ALWAYS_FIGHT, true),
        ];
        let floats = [(combat_float::CHANCE_LAST_MAN_FLEE, 0.0)];
        tuning.apply(n, ped, &attrs, &floats);
        tuning.apply(n, ped, &attrs, &floats);
        assert_eq!(tuning.attrs.len(), 1);
        assert_eq!(tuning.floats.len(), 1);
        assert_eq!((CHARGE.get(), FLEE.get()), (1, 0));
        tuning.restore(n, ped);
        assert_eq!((CHARGE.get(), FLEE.get()), (0, 0.75f32.to_bits() as u64));
        tuning.apply(n, ped, &attrs, &floats);
        FLEE.set(0.25f32.to_bits() as u64);
        tuning.restore(n, ped);
        assert_eq!((CHARGE.get(), FLEE.get()), (0, 0.25f32.to_bits() as u64));
    }

    #[test]
    fn pcf_ownership_snapshots_and_restores_exact_originals() {
        let fake = std::cell::RefCell::new(HashMap::from([(94u32, false), (497u32, true)]));
        let mut po = PcfOwnership::default();

        po.sync_desired(
            &[(94, true), (497, true), (135, true)],
            |f| *fake.borrow().get(&f).unwrap_or(&false),
            |f, v| {
                fake.borrow_mut().insert(f, v);
            },
        );
        assert!(fake.borrow()[&94]);
        assert!(fake.borrow()[&497]);
        assert!(fake.borrow()[&135]);

        // Removing 94 and 497 restores 94->false and keeps 497->true (its exact original!).
        po.sync_desired(
            &[(135, true)],
            |f| *fake.borrow().get(&f).unwrap_or(&false),
            |f, v| {
                fake.borrow_mut().insert(f, v);
            },
        );
        assert!(!fake.borrow()[&94]);
        assert!(fake.borrow()[&497]);
        assert!(fake.borrow()[&135]);

        po.restore_all(|f, v| {
            fake.borrow_mut().insert(f, v);
        });
        assert!(!fake.borrow()[&135]);
    }

    #[test]
    fn ground_pound_modes_respect_cap_release_and_watchdog() {
        let victim = EntityHandle { lo: 1, hi: 2 };
        let mut gp = GroundPoundTracker::default();
        gp.enter(victim, 1000);

        assert!(!gp.should_protect(GroundPoundMode::Off, 5, 1100));

        // Extended mode protects up to cap, never blocks player's own release flag.
        assert!(gp.should_protect(GroundPoundMode::Extended, 2, 1100));
        assert!(!gp.should_hold_release_flag(GroundPoundMode::Extended, 2, 1100));
        gp.on_hit(1200);
        assert!(gp.should_protect(GroundPoundMode::Extended, 2, 1250));
        gp.on_hit(1400);
        assert!(!gp.should_protect(GroundPoundMode::Extended, 2, 1450));
        assert!(!gp.should_hold_release_flag(GroundPoundMode::Extended, 2, 1450));

        // Infinite mode ignores hit cap, never blocks player release, respects cancel & 6s watchdog.
        assert!(gp.should_protect(GroundPoundMode::Infinite, 2, 3000));
        assert!(!gp.should_hold_release_flag(GroundPoundMode::Infinite, 2, 3000));
        assert!(!gp.should_protect(GroundPoundMode::Infinite, 2, 8000));
        gp.on_hit(8100);
        assert!(gp.should_protect(GroundPoundMode::Infinite, 2, 8200));
        gp.release_requested = true;
        assert!(!gp.should_protect(GroundPoundMode::Infinite, 2, 8250));
        assert!(!gp.should_hold_release_flag(GroundPoundMode::Infinite, 2, 8250));
    }
}
