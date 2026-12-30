//! Brutal Combat — standalone PengVIn ABI v1.6 melee combat overhaul in pure Rust.
//!
//! Zero VISE dependency: all configuration lives in PengVIn Mod Settings and stays bidirectionally
//! synchronized with `brutal_combat.ini`.

mod combat;
mod config;
mod natives;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use pengvin_mod::config::ConfigId;
use pengvin_mod::{Host, LogLevel, NativeMod, declare_mod};

use crate::combat::CombatEngine;
use crate::config::{
    AiAttackCadence, BrawlerAiTier, CombatStyleMode, GroundPoundMode, INI_FILENAME, IniSync,
    PlayerStylePreset, PollResult, Settings,
};

const VERSION_STR: &str = env!("CARGO_PKG_VERSION");
const INI_POLL_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Default)]
struct ConfigIds {
    enabled: Option<ConfigId>,
    training_mode: Option<ConfigId>,
    spare_story_peds: Option<ConfigId>,

    scaling_enabled: Option<ConfigId>,
    start_damage_pct: Option<ConfigId>,
    step_damage_pct: Option<ConfigId>,
    max_damage_pct: Option<ConfigId>,
    min_hits_before_ko: Option<ConfigId>,
    combo_reset_sec: Option<ConfigId>,
    scale_blunt_weapons: Option<ConfigId>,
    scale_blade_weapons: Option<ConfigId>,

    hitstop_enabled: Option<ConfigId>,
    hitstop_duration_ms: Option<ConfigId>,
    hitstop_time_scale: Option<ConfigId>,
    hitstop_cooldown_ms: Option<ConfigId>,
    controller_rumble: Option<ConfigId>,
    camera_impact_shake: Option<ConfigId>,
    brawl_vocals: Option<ConfigId>,
    knock_off_props: Option<ConfigId>,
    dishevel_hair: Option<ConfigId>,
    fight_sweat: Option<ConfigId>,

    rocked_stagger: Option<ConfigId>,
    concussion_pulse: Option<ConfigId>,
    extended_reach: Option<ConfigId>,
    ruthless_bosses: Option<ConfigId>,
    sweaty_hair: Option<ConfigId>,
    makeup_wear: Option<ConfigId>,
    special_moves: Option<ConfigId>,
    euphoria_stumbles: Option<ConfigId>,
    execution_windows: Option<ConfigId>,
    heavy_hit_disarm: Option<ConfigId>,

    facial_injuries: Option<ConfigId>,
    blood_intensity: Option<ConfigId>,
    bone_bleeding: Option<ConfigId>,
    ground_blood_splats: Option<ConfigId>,

    ground_stabs: Option<ConfigId>,
    ground_pound_mode: Option<ConfigId>,
    ground_pound_hits: Option<ConfigId>,
    ground_pound_include_clinches: Option<ConfigId>,
    longer_knockdowns_ms: Option<ConfigId>,
    grapple_assist: Option<ConfigId>,
    hyper_env_brawling: Option<ConfigId>,

    prolonged_blade_fights: Option<ConfigId>,
    prevent_auto_disarm: Option<ConfigId>,
    combat_style_mode: Option<ConfigId>,
    player_style_preset: Option<ConfigId>,
    force_combat_stance: Option<ConfigId>,

    fair_fistfights: Option<ConfigId>,
    brawler_ai_tier: Option<ConfigId>,
    ai_attack_cadence: Option<ConfigId>,
    crowd_brawl_aggression: Option<ConfigId>,
    ai_melee_damage_scale: Option<ConfigId>,
    second_wind_wakeups: Option<ConfigId>,
    groggy_when_hurt: Option<ConfigId>,
    stamina_drain_mult: Option<ConfigId>,

    debug_log: Option<ConfigId>,
}

struct RuntimeState {
    settings: Settings,
    ini: Option<IniSync>,
    last_ini_poll: Option<Instant>,
    ini_dirty: bool,
    host_synced_once: bool,
    engine: CombatEngine,
}

pub struct BrutalCombatMod {
    host: Host,
    ids: OnceLock<ConfigIds>,
    pending_copy_style: AtomicBool,
    pending_reset_style: AtomicBool,
    state: Mutex<RuntimeState>,
}

fn with_mod<F: FnOnce(&BrutalCombatMod)>(user: usize, f: F) {
    if user == 0 {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `user` is registered from the host-pinned `BrutalCombatMod` instance in `register`.
        let m = unsafe { &*(user as *const BrutalCombatMod) };
        f(m);
    }));
}

unsafe extern "C" fn on_copy_style(user: usize, _id: ConfigId) {
    with_mod(user, |m| {
        m.pending_copy_style.store(true, Ordering::Release);
    });
}

unsafe extern "C" fn on_reset_style(user: usize, _id: ConfigId) {
    with_mod(user, |m| {
        m.pending_reset_style.store(true, Ordering::Release);
    });
}

impl BrutalCombatMod {
    fn resolve_ini_path(host: Host) -> PathBuf {
        let data = host.data_dir();
        if !data.is_empty() {
            return PathBuf::from(data).join(INI_FILENAME);
        }
        let mod_dir = host.mod_dir();
        if !mod_dir.is_empty() {
            return PathBuf::from(mod_dir).join(INI_FILENAME);
        }
        PathBuf::from(INI_FILENAME)
    }

    fn read_from_host(&self) -> Settings {
        let Some(ids) = self.ids.get() else {
            return Settings::default();
        };
        let cfg = self.host.config();
        let d = Settings::default();
        let b = |id: Option<ConfigId>, def: bool| id.map_or(def, |id| cfg.get_bool(id));
        let i = |id: Option<ConfigId>, def: i32| id.map_or(def, |id| cfg.get_int(id) as i32);
        let f = |id: Option<ConfigId>, def: f32| id.map_or(def, |id| cfg.get_float(id) as f32);
        let c = |id: Option<ConfigId>, def: u32| id.map_or(def, |id| cfg.get_choice(id));

        Settings {
            enabled: b(ids.enabled, d.enabled),
            training_mode: b(ids.training_mode, d.training_mode),
            spare_story_peds: b(ids.spare_story_peds, d.spare_story_peds),

            scaling_enabled: b(ids.scaling_enabled, d.scaling_enabled),
            start_damage_pct: i(ids.start_damage_pct, d.start_damage_pct),
            step_damage_pct: i(ids.step_damage_pct, d.step_damage_pct),
            max_damage_pct: i(ids.max_damage_pct, d.max_damage_pct),
            min_hits_before_ko: i(ids.min_hits_before_ko, d.min_hits_before_ko),
            combo_reset_sec: f(ids.combo_reset_sec, d.combo_reset_sec),
            scale_blunt_weapons: b(ids.scale_blunt_weapons, d.scale_blunt_weapons),
            scale_blade_weapons: b(ids.scale_blade_weapons, d.scale_blade_weapons),

            hitstop_enabled: b(ids.hitstop_enabled, d.hitstop_enabled),
            hitstop_duration_ms: i(ids.hitstop_duration_ms, d.hitstop_duration_ms),
            hitstop_time_scale: f(ids.hitstop_time_scale, d.hitstop_time_scale),
            hitstop_cooldown_ms: i(ids.hitstop_cooldown_ms, d.hitstop_cooldown_ms),
            controller_rumble: b(ids.controller_rumble, d.controller_rumble),
            camera_impact_shake: b(ids.camera_impact_shake, d.camera_impact_shake),
            brawl_vocals: b(ids.brawl_vocals, d.brawl_vocals),
            knock_off_props: b(ids.knock_off_props, d.knock_off_props),
            dishevel_hair: b(ids.dishevel_hair, d.dishevel_hair),
            fight_sweat: b(ids.fight_sweat, d.fight_sweat),

            rocked_stagger: b(ids.rocked_stagger, d.rocked_stagger),
            concussion_pulse: b(ids.concussion_pulse, d.concussion_pulse),
            extended_reach: b(ids.extended_reach, d.extended_reach),
            ruthless_bosses: b(ids.ruthless_bosses, d.ruthless_bosses),
            sweaty_hair: b(ids.sweaty_hair, d.sweaty_hair),
            makeup_wear: b(ids.makeup_wear, d.makeup_wear),
            special_moves: b(ids.special_moves, d.special_moves),
            euphoria_stumbles: b(ids.euphoria_stumbles, d.euphoria_stumbles),
            execution_windows: b(ids.execution_windows, d.execution_windows),
            heavy_hit_disarm: b(ids.heavy_hit_disarm, d.heavy_hit_disarm),

            facial_injuries: b(ids.facial_injuries, d.facial_injuries),
            blood_intensity: f(ids.blood_intensity, d.blood_intensity),
            bone_bleeding: b(ids.bone_bleeding, d.bone_bleeding),
            ground_blood_splats: b(ids.ground_blood_splats, d.ground_blood_splats),

            ground_stabs: b(ids.ground_stabs, d.ground_stabs),
            ground_pound_mode: GroundPoundMode::from_u32(c(
                ids.ground_pound_mode,
                d.ground_pound_mode as u32,
            )),
            ground_pound_hits: i(ids.ground_pound_hits, d.ground_pound_hits),
            ground_pound_include_clinches: b(
                ids.ground_pound_include_clinches,
                d.ground_pound_include_clinches,
            ),
            longer_knockdowns_ms: i(ids.longer_knockdowns_ms, d.longer_knockdowns_ms),
            grapple_assist: b(ids.grapple_assist, d.grapple_assist),
            hyper_env_brawling: b(ids.hyper_env_brawling, d.hyper_env_brawling),

            prolonged_blade_fights: b(ids.prolonged_blade_fights, d.prolonged_blade_fights),
            prevent_auto_disarm: b(ids.prevent_auto_disarm, d.prevent_auto_disarm),
            combat_style_mode: CombatStyleMode::from_u32(c(
                ids.combat_style_mode,
                d.combat_style_mode as u32,
            )),
            player_style_preset: PlayerStylePreset::from_u32(c(
                ids.player_style_preset,
                d.player_style_preset as u32,
            )),
            force_combat_stance: b(ids.force_combat_stance, d.force_combat_stance),

            fair_fistfights: b(ids.fair_fistfights, d.fair_fistfights),
            brawler_ai_tier: BrawlerAiTier::from_u32(c(
                ids.brawler_ai_tier,
                d.brawler_ai_tier as u32,
            )),
            ai_attack_cadence: AiAttackCadence::from_u32(c(
                ids.ai_attack_cadence,
                d.ai_attack_cadence as u32,
            )),
            crowd_brawl_aggression: b(ids.crowd_brawl_aggression, d.crowd_brawl_aggression),
            ai_melee_damage_scale: f(ids.ai_melee_damage_scale, d.ai_melee_damage_scale),
            second_wind_wakeups: i(ids.second_wind_wakeups, d.second_wind_wakeups),
            groggy_when_hurt: b(ids.groggy_when_hurt, d.groggy_when_hurt),
            stamina_drain_mult: f(ids.stamina_drain_mult, d.stamina_drain_mult),

            debug_log: b(ids.debug_log, d.debug_log),
        }
        .clamp()
    }

    fn push_to_host(&self, s: Settings) {
        let Some(ids) = self.ids.get() else {
            return;
        };
        let cfg = self.host.config();
        let sb = |id: Option<ConfigId>, v: bool| {
            if let Some(id) = id
                && cfg.get_bool(id) != v
            {
                cfg.set_bool(id, v);
            }
        };
        let si = |id: Option<ConfigId>, v: i32| {
            if let Some(id) = id
                && cfg.get_int(id) != i64::from(v)
            {
                cfg.set_int(id, i64::from(v));
            }
        };
        let sf = |id: Option<ConfigId>, v: f32| {
            if let Some(id) = id
                && (cfg.get_float(id) - f64::from(v)).abs() >= 1e-4
            {
                cfg.set_float(id, f64::from(v));
            }
        };
        let sc = |id: Option<ConfigId>, v: u32| {
            if let Some(id) = id
                && cfg.get_choice(id) != v
            {
                cfg.set_choice(id, v);
            }
        };

        sb(ids.enabled, s.enabled);
        sb(ids.training_mode, s.training_mode);
        sb(ids.spare_story_peds, s.spare_story_peds);

        sb(ids.scaling_enabled, s.scaling_enabled);
        si(ids.start_damage_pct, s.start_damage_pct);
        si(ids.step_damage_pct, s.step_damage_pct);
        si(ids.max_damage_pct, s.max_damage_pct);
        si(ids.min_hits_before_ko, s.min_hits_before_ko);
        sf(ids.combo_reset_sec, s.combo_reset_sec);
        sb(ids.scale_blunt_weapons, s.scale_blunt_weapons);
        sb(ids.scale_blade_weapons, s.scale_blade_weapons);

        sb(ids.hitstop_enabled, s.hitstop_enabled);
        si(ids.hitstop_duration_ms, s.hitstop_duration_ms);
        sf(ids.hitstop_time_scale, s.hitstop_time_scale);
        si(ids.hitstop_cooldown_ms, s.hitstop_cooldown_ms);
        sb(ids.controller_rumble, s.controller_rumble);
        sb(ids.camera_impact_shake, s.camera_impact_shake);
        sb(ids.brawl_vocals, s.brawl_vocals);
        sb(ids.knock_off_props, s.knock_off_props);
        sb(ids.dishevel_hair, s.dishevel_hair);
        sb(ids.fight_sweat, s.fight_sweat);

        sb(ids.rocked_stagger, s.rocked_stagger);
        sb(ids.concussion_pulse, s.concussion_pulse);
        sb(ids.extended_reach, s.extended_reach);
        sb(ids.ruthless_bosses, s.ruthless_bosses);
        sb(ids.sweaty_hair, s.sweaty_hair);
        sb(ids.makeup_wear, s.makeup_wear);
        sb(ids.special_moves, s.special_moves);
        sb(ids.euphoria_stumbles, s.euphoria_stumbles);
        sb(ids.execution_windows, s.execution_windows);
        sb(ids.heavy_hit_disarm, s.heavy_hit_disarm);

        sb(ids.facial_injuries, s.facial_injuries);
        sf(ids.blood_intensity, s.blood_intensity);
        sb(ids.bone_bleeding, s.bone_bleeding);
        sb(ids.ground_blood_splats, s.ground_blood_splats);

        sb(ids.ground_stabs, s.ground_stabs);
        sc(ids.ground_pound_mode, s.ground_pound_mode as u32);
        si(ids.ground_pound_hits, s.ground_pound_hits);
        sb(
            ids.ground_pound_include_clinches,
            s.ground_pound_include_clinches,
        );
        si(ids.longer_knockdowns_ms, s.longer_knockdowns_ms);
        sb(ids.grapple_assist, s.grapple_assist);
        sb(ids.hyper_env_brawling, s.hyper_env_brawling);

        sb(ids.prolonged_blade_fights, s.prolonged_blade_fights);
        sb(ids.prevent_auto_disarm, s.prevent_auto_disarm);
        sc(ids.combat_style_mode, s.combat_style_mode as u32);
        sc(ids.player_style_preset, s.player_style_preset as u32);
        sb(ids.force_combat_stance, s.force_combat_stance);

        sb(ids.fair_fistfights, s.fair_fistfights);
        sc(ids.brawler_ai_tier, s.brawler_ai_tier as u32);
        sc(ids.ai_attack_cadence, s.ai_attack_cadence as u32);
        sb(ids.crowd_brawl_aggression, s.crowd_brawl_aggression);
        sf(ids.ai_melee_damage_scale, s.ai_melee_damage_scale);
        si(ids.second_wind_wakeups, s.second_wind_wakeups);
        sb(ids.groggy_when_hurt, s.groggy_when_hurt);
        sf(ids.stamina_drain_mult, s.stamina_drain_mult);

        sb(ids.debug_log, s.debug_log);
    }

    fn sync_settings(&self, st: &mut RuntimeState, now: Instant) {
        if !st.host_synced_once {
            st.host_synced_once = true;
            let host_s = self.read_from_host();
            let defaults = Settings::default();
            let ini_path = Self::resolve_ini_path(self.host);
            let (ini, outcome, existed) = IniSync::open_or_create(ini_path, defaults);
            for w in &outcome.warnings {
                self.host
                    .log(LogLevel::Warn, &format!("{INI_FILENAME}: {w}"));
            }
            let chosen =
                if existed && host_s.approx_eq(defaults) && !outcome.settings.approx_eq(defaults) {
                    self.push_to_host(outcome.settings);
                    outcome.settings
                } else {
                    host_s
                };
            st.settings = chosen;
            st.ini = Some(ini);
            if !chosen.approx_eq(outcome.settings)
                && let Some(ref mut sync) = st.ini
                && let Err(e) = sync.write_back(chosen)
            {
                self.host
                    .log(LogLevel::Warn, &format!("INI write-back: {e}"));
            }
            st.last_ini_poll = Some(now);
            return;
        }

        let host_s = self.read_from_host();
        if !host_s.approx_eq(st.settings) {
            st.settings = host_s;
            st.ini_dirty = true;
        }

        let should_poll = st
            .last_ini_poll
            .is_none_or(|t| now.duration_since(t) >= INI_POLL_INTERVAL);
        if should_poll {
            st.last_ini_poll = Some(now);
            if !st.ini_dirty
                && let Some(ref mut sync) = st.ini
            {
                match sync.poll_reload(st.settings) {
                    PollResult::Unchanged => {}
                    PollResult::Warning(w) => self.host.log(LogLevel::Warn, &w),
                    PollResult::Reloaded(outcome) => {
                        for w in &outcome.warnings {
                            self.host
                                .log(LogLevel::Warn, &format!("{INI_FILENAME}: {w}"));
                        }
                        if !outcome.settings.approx_eq(st.settings) {
                            st.settings = outcome.settings;
                            self.push_to_host(outcome.settings);
                            self.host.log(
                                LogLevel::Info,
                                &format!("Reloaded {}", sync.path().display()),
                            );
                        }
                    }
                }
            }
        }

        if st.ini_dirty {
            st.ini_dirty = false;
            if let Some(ref mut sync) = st.ini
                && let Err(e) = sync.write_back(st.settings)
            {
                self.host
                    .log(LogLevel::Warn, &format!("INI write-back: {e}"));
            }
        }
    }
}

impl NativeMod for BrutalCombatMod {
    fn init(host: Host) -> Result<Self, String> {
        let engine = CombatEngine::new(host);
        host.log(
            LogLevel::Info,
            &format!(
                "Brutal Combat v{VERSION_STR} initialized (ped_pool={}, ground_stab_table={})",
                engine.ped_pool_available(),
                engine.ground_stab_table_available()
            ),
        );
        Ok(Self {
            host,
            ids: OnceLock::new(),
            pending_copy_style: AtomicBool::new(false),
            pending_reset_style: AtomicBool::new(false),
            state: Mutex::new(RuntimeState {
                settings: Settings::default(),
                ini: None,
                last_ini_poll: None,
                ini_dirty: false,
                host_synced_once: false,
                engine,
            }),
        })
    }

    fn register(&self, host: Host) -> Result<(), String> {
        let user = std::ptr::from_ref(self) as usize;
        let cfg = host.config();
        let d = Settings::default();

        let ids = ConfigIds {
            // Master & Core
            enabled: cfg.register_bool(
                "enabled",
                "Enable Brutal Combat",
                "Master toggle for all Brutal Combat melee features.",
                d.enabled,
                None,
                0,
            ),
            training_mode: cfg.register_bool(
                "training_mode",
                "Training / Sparring Mode",
                "Reduces non-fatal melee damage for both you and opponents for long sparring sessions.",
                d.training_mode,
                None,
                0,
            ),
            spare_story_peds: cfg.register_bool(
                "spare_story_peds",
                "Spare Story Characters & Animals",
                "Keep normal 100% melee damage and vanilla AI on mission/story NPCs and animals.",
                d.spare_story_peds,
                None,
                0,
            ),

            // Dynamic Melee Damage Scaling
            scaling_enabled: cfg.register_bool(
                "scaling_enabled",
                "Dynamic Melee Damage Scaling",
                "Start melee damage low and ramp up with each landed strike for longer fights.",
                d.scaling_enabled,
                None,
                0,
            ),
            start_damage_pct: cfg.register_int(
                "start_damage_pct",
                "Starting Melee Damage (%)",
                "Percentage of normal melee damage dealt on your first hit.",
                i64::from(d.start_damage_pct),
                5,
                100,
                5,
                None,
                0,
            ),
            step_damage_pct: cfg.register_int(
                "step_damage_pct",
                "Damage Ramp Per Hit (%)",
                "Percentage points added to melee damage after each landed strike.",
                i64::from(d.step_damage_pct),
                1,
                30,
                1,
                None,
                0,
            ),
            max_damage_pct: cfg.register_int(
                "max_damage_pct",
                "Maximum Melee Damage (%)",
                "Maximum melee damage percentage reached during a combo.",
                i64::from(d.max_damage_pct),
                20,
                200,
                5,
                None,
                0,
            ),
            min_hits_before_ko: cfg.register_int(
                "min_hits_before_ko",
                "Min Hits Before Instant KO",
                "Suppress 1-2 hit instant melee KOs, sprint sucker-punches, and environmental KOs until this many hits land (0 = vanilla).",
                i64::from(d.min_hits_before_ko),
                0,
                15,
                1,
                None,
                0,
            ),
            combo_reset_sec: cfg.register_float(
                "combo_reset_sec",
                "Combo Reset Delay (s)",
                "Seconds without landing a strike before damage scaling resets.",
                f64::from(d.combo_reset_sec),
                2.0,
                30.0,
                1.0,
                None,
                0,
            ),
            scale_blunt_weapons: cfg.register_bool(
                "scale_blunt_weapons",
                "Scale Blunt Weapons",
                "Apply progressive melee scaling to bats, batons, crowbars, hammers, pipes, wrenches, sledges, and shovels.",
                d.scale_blunt_weapons,
                None,
                0,
            ),
            scale_blade_weapons: cfg.register_bool(
                "scale_blade_weapons",
                "Scale Blade Weapons",
                "Apply progressive melee scaling to knives, machetes, and cleavers for longer slash fights.",
                d.scale_blade_weapons,
                None,
                0,
            ),

            // Hit-Stop, Physical Impact & Feedback Juice
            hitstop_enabled: cfg.register_bool(
                "hitstop_enabled",
                "Impactful Hit-Stop",
                "Briefly slows time on landed melee hits for heavier punch and kick impact.",
                d.hitstop_enabled,
                None,
                0,
            ),
            hitstop_duration_ms: cfg.register_int(
                "hitstop_duration_ms",
                "Hit-Stop Duration (ms)",
                "Real-time duration of each hit-stop impact pulse.",
                i64::from(d.hitstop_duration_ms),
                15,
                200,
                5,
                None,
                0,
            ),
            hitstop_time_scale: cfg.register_float(
                "hitstop_time_scale",
                "Hit-Stop Time Scale",
                "Speed multiplier during hit-stop (lower feels heavier).",
                f64::from(d.hitstop_time_scale),
                0.15,
                0.85,
                0.05,
                None,
                0,
            ),
            hitstop_cooldown_ms: cfg.register_int(
                "hitstop_cooldown_ms",
                "Hit-Stop Cooldown (ms)",
                "Minimum time between consecutive hit-stop pulses.",
                i64::from(d.hitstop_cooldown_ms),
                80,
                1000,
                10,
                None,
                0,
            ),
            controller_rumble: cfg.register_bool(
                "controller_rumble",
                "Impact Controller Rumble",
                "Trigger scaled gamepad vibration on punches, heavy weapon blows, and knockouts.",
                d.controller_rumble,
                None,
                0,
            ),
            camera_impact_shake: cfg.register_bool(
                "camera_impact_shake",
                "Camera Impact Shake",
                "Add subtle gameplay camera jolt on heavy blows, head hits, and knockouts.",
                d.camera_impact_shake,
                None,
                0,
            ),
            brawl_vocals: cfg.register_bool(
                "brawl_vocals",
                "Brawl Taunts & Pain Vocals",
                "Enable lively melee banter/victory lines and scaled pain grunts on heavy hits.",
                d.brawl_vocals,
                None,
                0,
            ),
            knock_off_props: cfg.register_bool(
                "knock_off_props",
                "Knock Off Hats & Glasses",
                "Heavy head strikes send hats, caps, and glasses flying off opponents.",
                d.knock_off_props,
                None,
                0,
            ),
            dishevel_hair: cfg.register_bool(
                "dishevel_hair",
                "Dishevel Hair on Heavy Hits",
                "Heavy head blows and knockdowns visibly tousle an opponent's hair.",
                d.dishevel_hair,
                None,
                0,
            ),
            fight_sweat: cfg.register_bool(
                "fight_sweat",
                "Progressive Fight Sweat",
                "Fighters build up visible sweat as an extended brawl goes on.",
                d.fight_sweat,
                None,
                0,
            ),

            // Guard-Break, Euphoria Stumbles & Disarms
            concussion_pulse: cfg.register_bool("concussion_pulse", "Concussion Pulse", "Briefly distort the view after two melee head hits to the player. Yields to active visual effects.", d.concussion_pulse, None, 0),
            extended_reach: cfg.register_bool("extended_reach", "Extended Melee Reach", "Extend player lock-on and strike initiation while fighting on foot. Leaves scripted ranges alone.", d.extended_reach, None, 0),
            ruthless_bosses: cfg.register_bool("ruthless_bosses", "Ruthless Bosses", "Let boss and Relentless Aggro opponents finish downed targets during fights.", d.ruthless_bosses, None, 0),
            sweaty_hair: cfg.register_bool("sweaty_hair", "Sweaty Hair", "With Fight Sweat on, wet hair progressively during extended fights.", d.sweaty_hair, None, 0),
            makeup_wear: cfg.register_bool("makeup_wear", "Player Makeup Wear", "Head blows can wear down the player’s makeup. This cosmetic change can persist after combat.", d.makeup_wear, None, 0),
            special_moves: cfg.register_bool("special_moves", "Experimental Brawl Moves", "Press H in unarmed melee for a wall slam in a grapple, or a ledge kick, shove or object slap standing. Requires suitable surroundings.", d.special_moves, None, 0),
            rocked_stagger: cfg.register_bool(
                "rocked_stagger",
                "Rocked Guard-Break",
                "Stacked head hits temporarily drop an opponent's melee guard, sidestep, and stamina regen (off by default).",
                d.rocked_stagger,
                None,
                0,
            ),
            euphoria_stumbles: cfg.register_bool(
                "euphoria_stumbles",
                "Heavy-Hit Euphoria Stumbles",
                "Heavy strikes on rocked or low-health opponents trigger active Euphoria off-balance stumbles.",
                d.euphoria_stumbles,
                None,
                0,
            ),
            execution_windows: cfg.register_bool(
                "execution_windows",
                "Execution Vulnerability Windows",
                "Rocked or critically hurt opponents become vulnerable to melee execution finishers.",
                d.execution_windows,
                None,
                0,
            ),
            heavy_hit_disarm: cfg.register_bool(
                "heavy_hit_disarm",
                "Heavy-Hit Weapon Disarm",
                "Heavy strikes have a chance to knock held melee weapons or guns out of an opponent's hands.",
                d.heavy_hit_disarm,
                None,
                0,
            ),

            // Injuries & Blood
            facial_injuries: cfg.register_bool(
                "facial_injuries",
                "Progressive Facial & Body Injuries",
                "Layer visible facial bruising and body wounds as opponents take repeated hits.",
                d.facial_injuries,
                None,
                0,
            ),
            blood_intensity: cfg.register_float(
                "blood_intensity",
                "Injury & Blood Intensity",
                "Strength of progressive facial/body wounds and optional blood effects.",
                f64::from(d.blood_intensity),
                0.10,
                1.00,
                0.05,
                None,
                0,
            ),
            bone_bleeding: cfg.register_bool(
                "bone_bleeding",
                "Bone-Attached Bleeding (Experimental)",
                "Attach multi-severity bleeding wound effects to head or torso on severe hits and blade slashes.",
                d.bone_bleeding,
                None,
                0,
            ),
            ground_blood_splats: cfg.register_bool(
                "ground_blood_splats",
                "Ground Blood Splats",
                "Drop small static blood splats on the ground during heavy brawls (off by default).",
                d.ground_blood_splats,
                None,
                0,
            ),

            // Ground & Environmental Combat
            ground_stabs: cfg.register_bool(
                "ground_stabs",
                "Ground-Stabs Instead of Stomping",
                "Replace stomps on downed or dead NPCs with ground-stabs (knives), ground-chops (machete/cleaver), and ground-blows (one-handed tools/baton).",
                d.ground_stabs,
                None,
                0,
            ),
            ground_pound_mode: cfg.register_choice(
                "ground_pound_mode",
                "Continuing Ground-and-Pound",
                "Keep mounted ground-and-pound going for extra hits or until you press release (B / Space / C / Esc).",
                &GroundPoundMode::LABELS,
                d.ground_pound_mode as u32,
                None,
                0,
            ),
            ground_pound_hits: cfg.register_int(
                "ground_pound_hits",
                "Extended Ground-and-Pound Hits",
                "Number of extra mounted strikes allowed in Extended mode before knockout.",
                i64::from(d.ground_pound_hits),
                2,
                30,
                1,
                None,
                0,
            ),
            ground_pound_include_clinches: cfg.register_bool(
                "ground_pound_include_clinches",
                "Include Standing Clinches",
                "Also extend standing clinches (e.g. knee-to-face) when Ground-and-Pound is active (off = mounted ground-and-pound only).",
                d.ground_pound_include_clinches,
                None,
                0,
            ),
            longer_knockdowns_ms: cfg.register_int(
                "longer_knockdowns_ms",
                "Extra Knockdown Stay (ms)",
                "Keep knocked-down enemies on the floor longer for follow-up mounts or stabs (0 = vanilla).",
                i64::from(d.longer_knockdowns_ms),
                0,
                4000,
                250,
                None,
                0,
            ),
            grapple_assist: cfg.register_bool(
                "grapple_assist",
                "Grapple Assist (G / LB + Y)",
                "Press G (keyboard) or LB + Y (gamepad) near an opponent to initiate a direct melee grapple.",
                d.grapple_assist,
                None,
                0,
            ),
            hyper_env_brawling: cfg.register_bool(
                "hyper_env_brawling",
                "Hyper-Environmental Brawling",
                "Unlock environmental melee slams and expand wall, counter, ledge, vehicle, and prop detection ranges.",
                d.hyper_env_brawling,
                None,
                0,
            ),

            // Melee Weapon Fights & Player Fighting Styles
            prolonged_blade_fights: cfg.register_bool(
                "prolonged_blade_fights",
                "Prolonged Blade Fights",
                "Suppress instant knife executions early in a fight so slash exchanges play out longer.",
                d.prolonged_blade_fights,
                None,
                0,
            ),
            prevent_auto_disarm: cfg.register_bool(
                "prevent_auto_disarm",
                "Prevent Instant Unarmed Disarm",
                "Stop automatic unarmed grab-disarms so unarmed vs melee-weapon fights last longer.",
                d.prevent_auto_disarm,
                None,
                0,
            ),
            combat_style_mode: cfg.register_choice(
                "combat_style_mode",
                "Fighting Style Rules",
                "Restrict moveset to Standard, Boxing Only, Kicks Only, or Standing Sparring.",
                &CombatStyleMode::LABELS,
                d.combat_style_mode as u32,
                None,
                0,
            ),
            player_style_preset: cfg.register_choice(
                "player_style_preset",
                "Player Fighting Style Preset",
                "Apply a built-in melee skill tier or stance (including Gym Bro and Boss Brawler) to the player.",
                &PlayerStylePreset::LABELS,
                d.player_style_preset as u32,
                None,
                0,
            ),
            force_combat_stance: cfg.register_bool(
                "force_combat_stance",
                "Force Ready Combat Stance",
                "Keep the player locked in a ready fighting stance throughout active melee encounters.",
                d.force_combat_stance,
                None,
                0,
            ),

            // Opponent AI, Crowd Chaos & Stamina
            fair_fistfights: cfg.register_bool(
                "fair_fistfights",
                "Fair Fistfights & Anti-Flee",
                "Keep street brawlers fighting hand-to-hand instead of fleeing or pulling weapons when losing.",
                d.fair_fistfights,
                None,
                0,
            ),
            brawler_ai_tier: cfg.register_choice(
                "brawler_ai_tier",
                "Tougher Brawler AI Tier",
                "Upgrade engaged street brawlers to tougher built-in melee combat personalities.",
                &BrawlerAiTier::LABELS,
                d.brawler_ai_tier as u32,
                None,
                0,
            ),
            ai_attack_cadence: cfg.register_choice(
                "ai_attack_cadence",
                "Opponent Attack Cadence",
                "Tighten AI melee attack timers across the active, pending, charging and support rings for faster, more aggressive enemies.",
                &AiAttackCadence::LABELS,
                d.ai_attack_cadence as u32,
                None,
                0,
            ),
            crowd_brawl_aggression: cfg.register_bool(
                "crowd_brawl_aggression",
                "Crowd Brawl Aggression",
                "Engaged brawlers close in and bypass the melee queue to attack together.",
                d.crowd_brawl_aggression,
                None,
                0,
            ),
            ai_melee_damage_scale: cfg.register_float(
                "ai_melee_damage_scale",
                "Opponent Melee Damage Scale",
                "Multiplier for enemy melee weapon and punch damage.",
                f64::from(d.ai_melee_damage_scale),
                0.25,
                3.00,
                0.25,
                None,
                0,
            ),
            second_wind_wakeups: cfg.register_int(
                "second_wind_wakeups",
                "Second Wind KO Wake-Ups",
                "How many times a knocked-out brawler can wake back up and rejoin the fight (0 = vanilla).",
                i64::from(d.second_wind_wakeups),
                0,
                3,
                1,
                None,
                0,
            ),
            groggy_when_hurt: cfg.register_bool(
                "groggy_when_hurt",
                "Groggy Hurt Stance",
                "Badly beaten opponents visibly hunch and stagger below 35% health.",
                d.groggy_when_hurt,
                None,
                0,
            ),
            stamina_drain_mult: cfg.register_float(
                "stamina_drain_mult",
                "Player Melee Stamina Drain",
                "Stamina depletion multiplier during melee fights (0.0 = unlimited brawling stamina).",
                f64::from(d.stamina_drain_mult),
                0.0,
                2.5,
                0.25,
                None,
                0,
            ),

            debug_log: cfg.register_bool(
                "debug_log",
                "Verbose Debug Logging",
                "Log hit counts, weapon classes, execution checks, and grapple posture hashes to the mod log.",
                d.debug_log,
                None,
                0,
            ),
        };

        let _ = cfg.register_button(
            "copy_target_style",
            "Copy Opponent Fighting Style",
            "Sample your current opponent's built-in brawling style and apply it to the player.",
            on_copy_style,
            user,
        );
        let _ = cfg.register_button(
            "reset_player_style",
            "Reset Player Fighting Style",
            "Restore the player's default built-in brawling style.",
            on_reset_style,
            user,
        );

        let _ = self.ids.set(ids);
        Ok(())
    }

    fn tick(&self, _frame: u32, _dt: f64, player_ready: bool) {
        let now = Instant::now();
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        self.sync_settings(&mut st, now);

        if self.pending_copy_style.swap(false, Ordering::AcqRel) {
            st.engine.copy_target_fighting_style(self.host);
        }
        if self.pending_reset_style.swap(false, Ordering::AcqRel) {
            st.engine.reset_player_fighting_style(self.host);
        }

        let cfg = st.settings;
        st.engine.tick(self.host, cfg, player_ready);
    }

    fn shutdown(&self) {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.engine.shutdown(self.host);
        self.host
            .log(LogLevel::Info, "Brutal Combat shut down cleanly");
    }
}

declare_mod!(BrutalCombatMod);
