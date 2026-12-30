//! Typed settings, bidirectional `brutal_combat.ini` hot-reload, atomic write-back, and
//! field-level merge so live PengVIn Mod Settings edits never overwrite hand-edited INI fields.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const INI_FILENAME: &str = "brutal_combat.ini";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum GroundPoundMode {
    Off = 0,
    Extended = 1,
    Infinite = 2,
}

impl GroundPoundMode {
    pub const LABELS: [&'static str; 3] = [
        "Off (Vanilla)",
        "Extended (Configurable Hits)",
        "Infinite Until Release",
    ];

    pub const fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Off,
            2 => Self::Infinite,
            _ => Self::Extended,
        }
    }

    pub const fn as_ini(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Extended => "extended",
            Self::Infinite => "infinite",
        }
    }

    pub fn from_ini(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "vanilla" | "false" => Some(Self::Off),
            "1" | "extended" | "limited" => Some(Self::Extended),
            "2" | "infinite" | "unlimited" => Some(Self::Infinite),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum CombatStyleMode {
    Standard = 0,
    BoxingOnly = 1,
    KicksOnly = 2,
    StandingSparring = 3,
}

impl CombatStyleMode {
    pub const LABELS: [&'static str; 4] = [
        "Standard",
        "Boxing Only (No Kicks/Grapples)",
        "Kicks Only",
        "Standing Sparring (No Knockdowns)",
    ];

    pub const fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::BoxingOnly,
            2 => Self::KicksOnly,
            3 => Self::StandingSparring,
            _ => Self::Standard,
        }
    }

    pub const fn as_ini(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::BoxingOnly => "boxing",
            Self::KicksOnly => "kicks",
            Self::StandingSparring => "standing",
        }
    }

    pub fn from_ini(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "0" | "standard" | "default" => Some(Self::Standard),
            "1" | "boxing" | "boxing_only" => Some(Self::BoxingOnly),
            "2" | "kicks" | "kicks_only" => Some(Self::KicksOnly),
            "3" | "standing" | "standing_sparring" => Some(Self::StandingSparring),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum BrawlerAiTier {
    Vanilla = 0,
    Aggressive = 1,
    Bouncer = 2,
    GymBro = 3,
    BossFighter = 4,
}

impl BrawlerAiTier {
    pub const LABELS: [&'static str; 5] = [
        "Vanilla",
        "Aggressive Street",
        "Strong Bouncer",
        "Gym Bro",
        "Boss Fighter",
    ];

    pub const fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Aggressive,
            2 => Self::Bouncer,
            3 => Self::GymBro,
            4 => Self::BossFighter,
            _ => Self::Vanilla,
        }
    }

    pub const fn as_ini(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Aggressive => "aggressive",
            Self::Bouncer => "bouncer",
            Self::GymBro => "gym_bro",
            Self::BossFighter => "boss",
        }
    }

    pub fn from_ini(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "0" | "vanilla" | "off" => Some(Self::Vanilla),
            "1" | "aggressive" => Some(Self::Aggressive),
            "2" | "bouncer" => Some(Self::Bouncer),
            "3" | "gym_bro" | "gymbro" => Some(Self::GymBro),
            "4" | "boss" | "boss_fighter" => Some(Self::BossFighter),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    // Master & core
    pub enabled: bool,
    pub training_mode: bool,
    pub spare_story_peds: bool,

    // Dynamic melee damage scaling
    pub scaling_enabled: bool,
    pub start_damage_pct: i32,
    pub step_damage_pct: i32,
    pub max_damage_pct: i32,
    pub min_hits_before_ko: i32,
    pub combo_reset_sec: f32,
    pub scale_blunt_weapons: bool,
    pub scale_blade_weapons: bool,

    // Hit-stop & physical impact
    pub hitstop_enabled: bool,
    pub hitstop_duration_ms: i32,
    pub hitstop_time_scale: f32,
    pub hitstop_cooldown_ms: i32,
    pub controller_rumble: bool,
    pub knock_off_props: bool,
    pub fight_sweat: bool,

    // Injuries & blood
    pub facial_injuries: bool,
    pub blood_intensity: f32,
    pub bone_bleeding: bool,
    pub ground_blood_splats: bool,

    // Ground combat
    pub ground_stabs: bool,
    pub ground_pound_mode: GroundPoundMode,
    pub ground_pound_hits: i32,
    pub longer_knockdowns_ms: i32,

    // Weapon fights & style rules
    pub prolonged_blade_fights: bool,
    pub prevent_auto_disarm: bool,
    pub combat_style_mode: CombatStyleMode,

    // Opponent AI & stamina
    pub fair_fistfights: bool,
    pub brawler_ai_tier: BrawlerAiTier,
    pub ai_melee_damage_scale: f32,
    pub second_wind_wakeups: i32,
    pub groggy_when_hurt: bool,
    pub stamina_drain_mult: f32,

    // Diagnostics
    pub debug_log: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            training_mode: false,
            spare_story_peds: true,

            scaling_enabled: true,
            start_damage_pct: 10,
            step_damage_pct: 5,
            max_damage_pct: 60,
            min_hits_before_ko: 4,
            combo_reset_sec: 8.0,
            scale_blunt_weapons: true,
            scale_blade_weapons: false,

            hitstop_enabled: true,
            hitstop_duration_ms: 55,
            hitstop_time_scale: 0.15,
            hitstop_cooldown_ms: 180,
            controller_rumble: true,
            knock_off_props: true,
            fight_sweat: true,

            facial_injuries: true,
            blood_intensity: 0.65,
            bone_bleeding: false,
            ground_blood_splats: false,

            ground_stabs: true,
            ground_pound_mode: GroundPoundMode::Extended,
            ground_pound_hits: 8,
            longer_knockdowns_ms: 0,

            prolonged_blade_fights: false,
            prevent_auto_disarm: false,
            combat_style_mode: CombatStyleMode::Standard,

            fair_fistfights: false,
            brawler_ai_tier: BrawlerAiTier::Vanilla,
            ai_melee_damage_scale: 1.0,
            second_wind_wakeups: 0,
            groggy_when_hurt: false,
            stamina_drain_mult: 1.0,

            debug_log: false,
        }
    }
}

impl Settings {
    pub fn clamp(mut self) -> Self {
        self.start_damage_pct = self.start_damage_pct.clamp(5, 100);
        self.step_damage_pct = self.step_damage_pct.clamp(1, 30);
        self.max_damage_pct = self
            .max_damage_pct
            .clamp(20, 200)
            .max(self.start_damage_pct);
        self.min_hits_before_ko = self.min_hits_before_ko.clamp(0, 15);
        self.combo_reset_sec = clamp_f32(self.combo_reset_sec, 2.0, 30.0, 8.0);
        self.hitstop_duration_ms = self.hitstop_duration_ms.clamp(15, 200);
        self.hitstop_time_scale = clamp_f32(self.hitstop_time_scale, 0.05, 0.80, 0.15);
        self.hitstop_cooldown_ms = self.hitstop_cooldown_ms.clamp(50, 1000);
        self.blood_intensity = clamp_f32(self.blood_intensity, 0.10, 1.00, 0.65);
        self.ground_pound_hits = self.ground_pound_hits.clamp(2, 30);
        self.longer_knockdowns_ms = self.longer_knockdowns_ms.clamp(0, 4000);
        self.ai_melee_damage_scale = clamp_f32(self.ai_melee_damage_scale, 0.25, 3.00, 1.0);
        self.second_wind_wakeups = self.second_wind_wakeups.clamp(0, 3);
        self.stamina_drain_mult = clamp_f32(self.stamina_drain_mult, 0.0, 2.50, 1.0);
        self
    }

    pub fn approx_eq(self, o: Self) -> bool {
        self.enabled == o.enabled
            && self.training_mode == o.training_mode
            && self.spare_story_peds == o.spare_story_peds
            && self.scaling_enabled == o.scaling_enabled
            && self.start_damage_pct == o.start_damage_pct
            && self.step_damage_pct == o.step_damage_pct
            && self.max_damage_pct == o.max_damage_pct
            && self.min_hits_before_ko == o.min_hits_before_ko
            && (self.combo_reset_sec - o.combo_reset_sec).abs() < 1e-3
            && self.scale_blunt_weapons == o.scale_blunt_weapons
            && self.scale_blade_weapons == o.scale_blade_weapons
            && self.hitstop_enabled == o.hitstop_enabled
            && self.hitstop_duration_ms == o.hitstop_duration_ms
            && (self.hitstop_time_scale - o.hitstop_time_scale).abs() < 1e-3
            && self.hitstop_cooldown_ms == o.hitstop_cooldown_ms
            && self.controller_rumble == o.controller_rumble
            && self.knock_off_props == o.knock_off_props
            && self.fight_sweat == o.fight_sweat
            && self.facial_injuries == o.facial_injuries
            && (self.blood_intensity - o.blood_intensity).abs() < 1e-3
            && self.bone_bleeding == o.bone_bleeding
            && self.ground_blood_splats == o.ground_blood_splats
            && self.ground_stabs == o.ground_stabs
            && self.ground_pound_mode == o.ground_pound_mode
            && self.ground_pound_hits == o.ground_pound_hits
            && self.longer_knockdowns_ms == o.longer_knockdowns_ms
            && self.prolonged_blade_fights == o.prolonged_blade_fights
            && self.prevent_auto_disarm == o.prevent_auto_disarm
            && self.combat_style_mode == o.combat_style_mode
            && self.fair_fistfights == o.fair_fistfights
            && self.brawler_ai_tier == o.brawler_ai_tier
            && (self.ai_melee_damage_scale - o.ai_melee_damage_scale).abs() < 1e-3
            && self.second_wind_wakeups == o.second_wind_wakeups
            && self.groggy_when_hurt == o.groggy_when_hurt
            && (self.stamina_drain_mult - o.stamina_drain_mult).abs() < 1e-3
            && self.debug_log == o.debug_log
    }

    pub fn format_ini(self) -> String {
        let s = self.clamp();
        format!(
            "; Brutal Combat configuration (hot-reloaded automatically).\n\
             ; Edits here stay in sync with PengVIn Mod Settings.\n\n\
             [General]\n\
             Enabled={}\n\
             TrainingMode={}\n\
             SpareStoryPeds={}\n\
             DebugLog={}\n\n\
             [DamageScaling]\n\
             ScalingEnabled={}\n\
             StartDamagePct={}\n\
             StepDamagePct={}\n\
             MaxDamagePct={}\n\
             MinHitsBeforeKo={}\n\
             ComboResetSec={:.1}\n\
             ScaleBluntWeapons={}\n\
             ScaleBladeWeapons={}\n\n\
             [Impact]\n\
             HitStopEnabled={}\n\
             HitStopDurationMs={}\n\
             HitStopTimeScale={:.2}\n\
             HitStopCooldownMs={}\n\
             ControllerRumble={}\n\
             KnockOffProps={}\n\
             FightSweat={}\n\n\
             [Injuries]\n\
             FacialInjuries={}\n\
             BloodIntensity={:.2}\n\
             BoneBleeding={}\n\
             GroundBloodSplats={}\n\n\
             [GroundCombat]\n\
             GroundStabs={}\n\
             GroundPoundMode={}\n\
             GroundPoundHits={}\n\
             LongerKnockdownsMs={}\n\n\
             [MeleeRules]\n\
             ProlongedBladeFights={}\n\
             PreventAutoDisarm={}\n\
             CombatStyleMode={}\n\n\
             [Opponents]\n\
             FairFistfights={}\n\
             BrawlerAiTier={}\n\
             AiMeleeDamageScale={:.2}\n\
             SecondWindWakeups={}\n\
             GroggyWhenHurt={}\n\
             StaminaDrainMult={:.2}\n",
            s.enabled,
            s.training_mode,
            s.spare_story_peds,
            s.debug_log,
            s.scaling_enabled,
            s.start_damage_pct,
            s.step_damage_pct,
            s.max_damage_pct,
            s.min_hits_before_ko,
            s.combo_reset_sec,
            s.scale_blunt_weapons,
            s.scale_blade_weapons,
            s.hitstop_enabled,
            s.hitstop_duration_ms,
            s.hitstop_time_scale,
            s.hitstop_cooldown_ms,
            s.controller_rumble,
            s.knock_off_props,
            s.fight_sweat,
            s.facial_injuries,
            s.blood_intensity,
            s.bone_bleeding,
            s.ground_blood_splats,
            s.ground_stabs,
            s.ground_pound_mode.as_ini(),
            s.ground_pound_hits,
            s.longer_knockdowns_ms,
            s.prolonged_blade_fights,
            s.prevent_auto_disarm,
            s.combat_style_mode.as_ini(),
            s.fair_fistfights,
            s.brawler_ai_tier.as_ini(),
            s.ai_melee_damage_scale,
            s.second_wind_wakeups,
            s.groggy_when_hurt,
            s.stamina_drain_mult,
        )
    }
}

fn clamp_f32(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}

fn parse_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

pub struct ParseOutcome {
    pub settings: Settings,
    pub warnings: Vec<String>,
}

pub fn parse_ini(text: &str, base: Settings) -> ParseOutcome {
    let mut s = base;
    let mut warnings = Vec::new();
    for (line_no, raw_line) in text.lines().enumerate() {
        let stripped = raw_line.split([';', '#']).next().unwrap_or("").trim();
        if stripped.is_empty() || stripped.starts_with('[') {
            continue;
        }
        let Some((k, v)) = stripped.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        let mut bad = false;
        match key.as_str() {
            "enabled" => match parse_bool(val) {
                Some(b) => s.enabled = b,
                None => bad = true,
            },
            "trainingmode" => match parse_bool(val) {
                Some(b) => s.training_mode = b,
                None => bad = true,
            },
            "sparestorypeds" => match parse_bool(val) {
                Some(b) => s.spare_story_peds = b,
                None => bad = true,
            },
            "debuglog" => match parse_bool(val) {
                Some(b) => s.debug_log = b,
                None => bad = true,
            },

            "scalingenabled" => match parse_bool(val) {
                Some(b) => s.scaling_enabled = b,
                None => bad = true,
            },
            "startdamagepct" => match val.parse::<i32>() {
                Ok(n) => s.start_damage_pct = n,
                Err(_) => bad = true,
            },
            "stepdamagepct" => match val.parse::<i32>() {
                Ok(n) => s.step_damage_pct = n,
                Err(_) => bad = true,
            },
            "maxdamagepct" => match val.parse::<i32>() {
                Ok(n) => s.max_damage_pct = n,
                Err(_) => bad = true,
            },
            "minhitsbeforeko" => match val.parse::<i32>() {
                Ok(n) => s.min_hits_before_ko = n,
                Err(_) => bad = true,
            },
            "comboresetsec" => match val.parse::<f32>() {
                Ok(n) if n.is_finite() => s.combo_reset_sec = n,
                _ => bad = true,
            },
            "scalebluntweapons" => match parse_bool(val) {
                Some(b) => s.scale_blunt_weapons = b,
                None => bad = true,
            },
            "scalebladeweapons" => match parse_bool(val) {
                Some(b) => s.scale_blade_weapons = b,
                None => bad = true,
            },

            "hitstopenabled" => match parse_bool(val) {
                Some(b) => s.hitstop_enabled = b,
                None => bad = true,
            },
            "hitstopdurationms" => match val.parse::<i32>() {
                Ok(n) => s.hitstop_duration_ms = n,
                Err(_) => bad = true,
            },
            "hitstoptimescale" => match val.parse::<f32>() {
                Ok(n) if n.is_finite() => s.hitstop_time_scale = n,
                _ => bad = true,
            },
            "hitstopcooldownms" => match val.parse::<i32>() {
                Ok(n) => s.hitstop_cooldown_ms = n,
                Err(_) => bad = true,
            },
            "controllerrumble" => match parse_bool(val) {
                Some(b) => s.controller_rumble = b,
                None => bad = true,
            },
            "knockoffprops" => match parse_bool(val) {
                Some(b) => s.knock_off_props = b,
                None => bad = true,
            },
            "fightsweat" => match parse_bool(val) {
                Some(b) => s.fight_sweat = b,
                None => bad = true,
            },

            "facialinjuries" => match parse_bool(val) {
                Some(b) => s.facial_injuries = b,
                None => bad = true,
            },
            "bloodintensity" => match val.parse::<f32>() {
                Ok(n) if n.is_finite() => s.blood_intensity = n,
                _ => bad = true,
            },
            "bonebleeding" => match parse_bool(val) {
                Some(b) => s.bone_bleeding = b,
                None => bad = true,
            },
            "groundbloodsplats" => match parse_bool(val) {
                Some(b) => s.ground_blood_splats = b,
                None => bad = true,
            },

            "groundstabs" => match parse_bool(val) {
                Some(b) => s.ground_stabs = b,
                None => bad = true,
            },
            "groundpoundmode" => match GroundPoundMode::from_ini(val) {
                Some(m) => s.ground_pound_mode = m,
                None => bad = true,
            },
            "groundpoundhits" => match val.parse::<i32>() {
                Ok(n) => s.ground_pound_hits = n,
                Err(_) => bad = true,
            },
            "longerknockdownsms" => match val.parse::<i32>() {
                Ok(n) => s.longer_knockdowns_ms = n,
                Err(_) => bad = true,
            },

            "prolongedbladefights" => match parse_bool(val) {
                Some(b) => s.prolonged_blade_fights = b,
                None => bad = true,
            },
            "preventautodisarm" => match parse_bool(val) {
                Some(b) => s.prevent_auto_disarm = b,
                None => bad = true,
            },
            "combatstylemode" => match CombatStyleMode::from_ini(val) {
                Some(m) => s.combat_style_mode = m,
                None => bad = true,
            },

            "fairfistfights" => match parse_bool(val) {
                Some(b) => s.fair_fistfights = b,
                None => bad = true,
            },
            "brawleraitier" => match BrawlerAiTier::from_ini(val) {
                Some(t) => s.brawler_ai_tier = t,
                None => bad = true,
            },
            "aimeleedamagescale" => match val.parse::<f32>() {
                Ok(n) if n.is_finite() => s.ai_melee_damage_scale = n,
                _ => bad = true,
            },
            "secondwindwakeups" => match val.parse::<i32>() {
                Ok(n) => s.second_wind_wakeups = n,
                Err(_) => bad = true,
            },
            "groggywhenhurt" => match parse_bool(val) {
                Some(b) => s.groggy_when_hurt = b,
                None => bad = true,
            },
            "staminadrainmult" => match val.parse::<f32>() {
                Ok(n) if n.is_finite() => s.stamina_drain_mult = n,
                _ => bad = true,
            },
            _ => {}
        }
        if bad {
            warnings.push(format!(
                "line {}: invalid value '{}' for {}",
                line_no + 1,
                val,
                k.trim()
            ));
        }
    }
    ParseOutcome {
        settings: s.clamp(),
        warnings,
    }
}

/// Manages hot-reload polling and atomic write-back of `brutal_combat.ini`.
pub struct IniSync {
    path: PathBuf,
    last_stamp: Option<(SystemTime, u64)>,
}

pub enum PollResult {
    Unchanged,
    Reloaded(ParseOutcome),
    Warning(String),
}

impl IniSync {
    pub fn open_or_create(path: PathBuf, defaults: Settings) -> (Self, ParseOutcome, bool) {
        let mut sync = Self {
            path,
            last_stamp: None,
        };
        if let Ok(text) = fs::read_to_string(&sync.path) {
            sync.last_stamp = file_stamp(&sync.path);
            let outcome = parse_ini(&text, defaults);
            (sync, outcome, true)
        } else {
            let _ = sync.write_back(defaults);
            (
                sync,
                ParseOutcome {
                    settings: defaults,
                    warnings: Vec::new(),
                },
                false,
            )
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn poll_reload(&mut self, current: Settings) -> PollResult {
        let stamp = file_stamp(&self.path);
        if stamp.is_none() || stamp == self.last_stamp {
            return PollResult::Unchanged;
        }
        match fs::read_to_string(&self.path) {
            Ok(text) => {
                self.last_stamp = stamp;
                PollResult::Reloaded(parse_ini(&text, current))
            }
            Err(err) => PollResult::Warning(format!("read {}: {err}", self.path.display())),
        }
    }

    pub fn write_back(&mut self, settings: Settings) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        let tmp = self.path.with_extension("ini.tmp");
        let content = settings.format_ini();
        fs::write(&tmp, content).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        fs::rename(&tmp, &self.path)
            .map_err(|e| format!("rename {} -> {}: {e}", tmp.display(), self.path.display()))?;
        self.last_stamp = file_stamp(&self.path);
        Ok(())
    }
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_round_trip_preserves_all_fields() {
        let custom = Settings {
            enabled: false,
            training_mode: true,
            spare_story_peds: false,
            scaling_enabled: false,
            start_damage_pct: 15,
            step_damage_pct: 12,
            max_damage_pct: 140,
            min_hits_before_ko: 6,
            combo_reset_sec: 12.5,
            scale_blunt_weapons: false,
            scale_blade_weapons: true,
            hitstop_enabled: false,
            hitstop_duration_ms: 85,
            hitstop_time_scale: 0.25,
            hitstop_cooldown_ms: 300,
            controller_rumble: false,
            knock_off_props: false,
            fight_sweat: false,
            facial_injuries: false,
            blood_intensity: 0.90,
            bone_bleeding: true,
            ground_blood_splats: true,
            ground_stabs: false,
            ground_pound_mode: GroundPoundMode::Infinite,
            ground_pound_hits: 14,
            longer_knockdowns_ms: 1500,
            prolonged_blade_fights: true,
            prevent_auto_disarm: true,
            combat_style_mode: CombatStyleMode::BoxingOnly,
            fair_fistfights: true,
            brawler_ai_tier: BrawlerAiTier::BossFighter,
            ai_melee_damage_scale: 1.75,
            second_wind_wakeups: 2,
            groggy_when_hurt: true,
            stamina_drain_mult: 0.5,
            debug_log: true,
        };
        let ini = custom.format_ini();
        let parsed = parse_ini(&ini, Settings::default());
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
        assert!(custom.approx_eq(parsed.settings));
    }

    #[test]
    fn invalid_values_warn_and_keep_base_clamped() {
        let text = "StartDamagePct=999\nGroundPoundMode=nonsense\nBloodIntensity=NaN\n";
        let out = parse_ini(text, Settings::default());
        assert_eq!(out.warnings.len(), 2);
        assert_eq!(out.settings.start_damage_pct, 100);
        assert_eq!(out.settings.ground_pound_mode, GroundPoundMode::Extended);
        assert!((out.settings.blood_intensity - 0.65).abs() < 1e-4);
    }
}
