//! Verified 1.0.2.1 title native wrappers, melee enums, weapon classification, environmental
//! melee range tuning, and PedPool enumeration for Brutal Combat.

use std::ptr;

use pengvin_mod::Host;
use pengvin_mod::hooks::Natives;

/// Build 1.0.2.1 PE timestamp (`TimeDateStamp`). Direct memory offsets (`PedPool`, environmental
/// melee globals) are strictly gated on this build stamp; all native calls work independently.
pub const K_BUILD_STAMP: u32 = 1_794_606_036;

/// Title damage type `MELEE` (verified in `Damage_ScaleByAttackerModifiers`, `types/structs.h:30869`).
pub const DAMAGE_TYPE_MELEE: u32 = 2;

/// Health states returned by `PED::_GET_PED_HEALTH_STATE` (`0x7B4746AD264EF619`).
#[allow(dead_code)]
pub mod health_state {
    pub const HEALTHY: u32 = 0;
    pub const INJURED: u32 = 1;
    pub const CRITICALLY_INJURED: u32 = 2;
    pub const DOWNED: u32 = 3;
    pub const KNOCKED_OUT: u32 = 4;
    pub const DYING: u32 = 5;
    pub const DEAD: u32 = 6;
}

/// Verified `Enum_3591c854` melee action disable flag indices (`0..62`) for single-flag natives
/// `_SET_PED_MELEE_ACTION_DISABLE_FLAG` / `_CLEAR_PED_MELEE_ACTION_DISABLE_FLAG`.
///
/// NOTE: Never call `*_DISABLE_MASK` with an integer bitmask — those expect a managed script
/// array pointer. Always use the single-flag natives below.
#[allow(dead_code)]
pub mod adf {
    pub const MELEE_ATTACK: u32 = 0;
    pub const MELEE_ATTACK_PUNCH: u32 = 1;
    pub const MELEE_ATTACK_KICK: u32 = 2;
    pub const KNOCKOUT: u32 = 3;
    pub const KNOCKOUT_MELEE: u32 = 4;
    pub const KNOCKOUT_GRAPPLE: u32 = 5;
    pub const KNOCKOUT_ENVIRONMENTAL: u32 = 6;
    pub const TAUNT: u32 = 12;
    pub const COUNTER: u32 = 13;
    pub const DODGE: u32 = 15;
    pub const BLOCKED: u32 = 16;
    pub const PARRY: u32 = 18;
    pub const DISARM: u32 = 20;
    pub const TAKEDOWN: u32 = 22;
    pub const EXECUTION_KILL: u32 = 23;
    pub const STEALTH_KILL: u32 = 25;
    pub const KNOCKDOWN: u32 = 26;
    pub const GRAPPLE: u32 = 27;
    pub const GRAPPLE_ENTRY: u32 = 28;
    pub const GRAPPLE_ATTACK: u32 = 29;
    pub const GRAPPLE_BREAKOUT: u32 = 30;
    pub const GRAPPLE_CHOKE: u32 = 32;
    pub const GRAPPLE_ESCAPE: u32 = 33;
    pub const GRAPPLE_RELEASE: u32 = 34;
    pub const GRAPPLE_REVERSAL: u32 = 35;
    pub const GRAPPLE_STRUGGLE: u32 = 36;
    pub const ENVIRONMENTAL_ATTACK: u32 = 44;
    pub const ENVIRONMENTAL_WALL: u32 = 46;
    pub const ENVIRONMENTAL_KICK: u32 = 48;
    pub const ENVIRONMENTAL_THROW: u32 = 49;
    pub const ENVIRONMENTAL_TARGET: u32 = 50;
    pub const VEHICLE_TARGET: u32 = 53;
}

/// Verified `Enum_8fbdf0c8` ped config flag indices (`0..1115`) for
/// `GET_PED_CONFIG_FLAG` / `SET_PED_CONFIG_FLAG`.
#[allow(dead_code)]
pub mod pcf {
    pub const PREVENT_ALL_MELEE_TAUNTS: u32 = 42;
    pub const SHOUT_TO_GROUP_ON_PLAYER_MELEE: u32 = 91;
    pub const FORCE_IGNORE_MELEE_ACTIVE_COMBATANT: u32 = 93;
    pub const ACTIVATE_RAGDOLL_FROM_MINOR_PLAYER_CONTACT: u32 = 94;
    pub const FORCE_BLEEDING: u32 = 117;
    pub const DISABLE_EVASIVE_STEP: u32 = 135;
    pub const DISABLE_MELEE_KNOCKOUT: u32 = 242;
    pub const FORCE_INJURED_MOVEMENT: u32 = 271;
    pub const CAN_LOSE_PROPS_ON_DAMAGE: u32 = 310;
    pub const ALLOW_MELEE_KNOCKOUT: u32 = 496;
    pub const DISABLE_MELEE_BLOCKING: u32 = 497;
    pub const DISABLE_STAMINA_REGEN: u32 = 635;
}

/// Verified `Enum_5b94b4b3` ragdoll blocking flag bitmasks for `CLEAR_RAGDOLL_BLOCKING_FLAGS`.
pub mod rbf {
    pub const PLAYER_IMPACT: u32 = 1 << 4;
    pub const MELEE: u32 = 1 << 7;
    pub const PLAYER_BUMP: u32 = 1 << 13;
    pub const MELEE_ALL: u32 = PLAYER_IMPACT | MELEE | PLAYER_BUMP;
}

/// Verified `PED::_REQUEST_RAGDOLL_FOR_PED` type hashes (`c_4bde8f0.c:5886-6544`).
#[allow(dead_code)]
pub mod ragdoll_type {
    /// Active Euphoria balance stumble / off-balance fall (`CTaskNMBalance`).
    pub const BALANCE_STUMBLE: u32 = 0x1D38_1118;
    /// Limp ragdoll relax collapse (`joaat("relax")`).
    pub const RELAX: u32 = 0x4349_E22B;
    /// Directional / bone-targeted impulse knockback (`joaat("explosion")`).
    pub const IMPULSE: u32 = 0xDD91_088F;
}

/// Verified `Enum_11286914` combat attribute indices (`0..162`) for `SET_PED_COMBAT_ATTRIBUTES`.
#[allow(dead_code)]
pub mod combat_attr {
    pub const ALWAYS_EQUIP_BEST_WEAPON: u32 = 6;
    pub const ALWAYS_FIGHT: u32 = 7;
    pub const BLOCK_CHANGE_WHILE_INJURED: u32 = 11;
    pub const CAN_CHARGE: u32 = 16;
    pub const CAN_EXECUTE_TARGET: u32 = 22;
    pub const CAN_FIGHT_ARMED_WHEN_UNARMED: u32 = 23;
    pub const DISABLE_FLEE_FROM_COMBAT: u32 = 43;
    pub const PREFER_MELEE: u32 = 85;
    pub const PREFER_NOT_TO_TACKLE: u32 = 87;
    pub const QUIT_WHEN_TARGET_FLEES_FIGHT: u32 = 90;
    pub const ALLOW_TACKLE_RUNNING: u32 = 119;
    pub const ALLOW_PICKUP_BETTER_WEAPONS: u32 = 134;
    pub const DISABLE_FLEE_FROM_MELEE_ARMED: u32 = 141;
    pub const INTIMIDATED_WHEN_DISARMED: u32 = 161;
}

/// Verified combat float indices (`0..84`) for `GET_COMBAT_FLOAT` / `SET_COMBAT_FLOAT`.
pub mod combat_float {
    pub const CHANCE_LAST_MAN_FLEE: u32 = 8;
    pub const MIN_DISTANCE_TO_TARGET: u32 = 44;
    pub const TRIGGER_CHARGE_TIME_NEAR: u32 = 62;
    pub const WEAPON_PICKUP_CHANCE: u32 = 67;
    pub const ESCALATE_MELEE_WHEN_ATTACKED: u32 = 71;
    pub const ESCALATE_MELEE_WHEN_LOSING: u32 = 76;
    pub const ESCALATE_WHEN_ALLY_DOWNED: u32 = 77;
    pub const ESCALATE_NON_BLADE_VS_UNARMED: u32 = 80;
}

/// Verified `combatbehaviour.xml` profile hashes for `PED::_SET_PED_COMBAT_INFO`.
pub mod combat_profile {
    pub const STRONG_MELEE: u32 = 0xF96B_4269; // STRONG_MELEE_STANDARD_PED_AGGRESSIVE
    pub const BOUNCER_STRONG: u32 = super::joaat(b"BOUNCER_STRONG");
    pub const GYM_BRO: u32 = 0xC9B5_0D36; // GYM_BRO
    pub const BOSS_SHACKFIGHT: u32 = 0x3D79_CBF1; // BOSS_SHACKFIGHT
    pub const GANG_STRONG: u32 = 0xFFEB_0DD3; // GANG_STRONG
    pub const AGGRO_STRONG: u32 = 0xFD41_4BDA; // AGGRO_STRONG
    pub const ST3_ENEMY_HEAVY: u32 = 0x8334_CAE2; // ST3_ENEMY_HEAVY
    pub const BOSS_RAINA: u32 = 0x281B_5861; // BOSS_RAINA
    pub const BOSS_COKEHEAD: u32 = 0xE6DB_EAD8; // BOSS_COKEHEAD
    pub const POLICE_TACTICAL: u32 = 0x26A2_AC0A; // Police_Tactical
    pub const MILITARY: u32 = 0xAD7B_8C13; // MILITARY
}

/// Verified melee ability hashes for `PED::_SET_PED_MELEE_ABILITY` (`0x0B0B2E48F90A640D`).
pub mod melee_ability {
    pub const DEFAULT: u32 = 0x0251_DF52;
    pub const TIER1: u32 = 0xFFCB_511A;
    pub const TIER2: u32 = 0x1299_F6B7;
    pub const ELITE: u32 = 0xE3AE_98E1;
    pub const GYM_BRO: u32 = 0x6286_9065;
    pub const SPECIAL: u32 = 0x087E_0870;
}

/// Verified brawling style hash used by boss melee fighters (`SET_PED_BRAWLING_STYLE`).
pub const BRAWLING_STYLE_BOSS: u32 = 0x25B5_F931;

/// Verified melee attack ring hashes for `PED::_SET_PED_MELEE_ATTACK_TIMER`.
pub mod melee_ring {
    pub const PRIMARY: u32 = 0xDD67_6155;
    pub const SECONDARY: u32 = 0x5891_FDA9;
    pub const CHARGING: u32 = 0x0933_CCBB;
    pub const OUTER: u32 = 0x1E12_0BF9;
}

/// Verified grapple posture hashes returned by `PED::_GET_PED_GRAPPLE_ACTION` (`Component0x2A + 0x10888`).
#[allow(dead_code)]
pub mod grapple_posture {
    pub const GS_MOUNTED: u32 = 0xCE44_C7EA;
    pub const GS_BACK: u32 = 0x786B_2FD7;
    pub const GS_ARREST: u32 = 0x98DC_4EBE;
    pub const GS_DRAGGING: u32 = 0x1393_0D00;

    pub const fn name(hash: u32) -> &'static str {
        match hash {
            GS_MOUNTED => "GS_MOUNTED",
            GS_BACK => "GS_BACK",
            GS_ARREST => "GS_ARREST",
            GS_DRAGGING => "GS_DRAGGING",
            0 => "NONE",
            _ => "OTHER",
        }
    }
}

/// Verified camera shake hashes for `CAM::SHAKE_GAMEPLAY_CAM`.
#[allow(dead_code)]
pub mod cam_shake {
    pub const HAND_SHAKE: u32 = 0xEC6A_A82D;
    pub const DRUNK_SHAKE: u32 = 0x3820_8C89;
}

/// Verified speech event IDs for `AUDIO::_SPEECH_EVENT_ADD_SCRIPT_OVERRIDE`.
pub mod speech_event {
    pub const AMBIENT_COMBAT_TAUNT: i32 = 43;
    pub const PLAYER_MELEE_TAUNT: i32 = 44;
    pub const PLAYER_MELEE_VICTORY: i32 = 45;
    pub const COMBAT_RIFF: i32 = 67;
    pub const ALL_BRAWL: [i32; 4] = [
        AMBIENT_COMBAT_TAUNT,
        PLAYER_MELEE_TAUNT,
        PLAYER_MELEE_VICTORY,
        COMBAT_RIFF,
    ];
}

/// Verified query bitmasks for `PED::IS_PED_PERFORMING_MELEE_ACTION(ped, mask, 0)`.
#[allow(dead_code)]
pub mod melee_action_mask {
    pub const ATTACK: u32 = 0x0001;
    pub const TAUNT: u32 = 0x0004;
    pub const STEALTH_KILL: u32 = 0x0008;
    pub const TAKEDOWN: u32 = 0x0010;
    pub const HIT_REACTION: u32 = 0x0200;
    pub const EXECUTION: u32 = 0x0400;
    pub const GRAPPLE_ACTION: u32 = 0x1000;
    pub const GRAPPLE_STRUGGLE: u32 = 0x2000;
    pub const ANY: u32 = 0x8000;
}

/// Verified 1.0.2.1 ground stomp / stab / chop / 1-hand blunt blow melee action hashes
/// (index-matched 1:1 with `STOMPS` for front/back/side downed postures).
pub const STOMP_ACTIONS: [u32; 3] = [0x8E10_6171, 0xDE10_F0E9, 0x313D_3654];
pub const KNIFE_GROUND_STABS: [u32; 3] = [0x0118_1B90, 0x52B7_3ECD, 0x7326_7FAB];
pub const HEAVY_BLADE_GROUND_CHOPS: [u32; 3] = [0x0C34_2F4E, 0xFA58_8B97, 0x2DE2_72AA];
pub const ONE_HAND_BLUNT_GROUND_BLOWS: [u32; 3] = [0x16B7_61EF, 0xAE9C_91AB, 0xC4CA_BE07];

/// One-handed blunt tools & baton whose vanilla ground attack falls back to stomping
/// (two-handed bats, pipes, shovels, and golf clubs already swing on downed targets).
pub const fn is_one_hand_blunt_tool(hash: u32) -> bool {
    use weapon_hash as w;
    matches!(
        hash,
        w::BATON
            | w::BATON_ALT
            | w::HAMMER_CLAW
            | w::HAMMER_CLUB
            | w::HAMMER_ALT
            | w::CROWBAR
            | w::CROWBAR_ALT
            | w::MALLET
            | w::PIPE_WRENCH
            | w::TORQUE_WRENCH
            | w::WRENCH
            | 0x3BB4_EDF6
            | 0x573F_E73A
            | 0x2ADA_4BA0
            | 0x5357_41A4
    )
}

/// Verified 1.0.2.1 `vfxbloodinfo` / damage pack hashes.
pub const DAMAGE_PACK_HEAD_NECK: u32 = 0xCE0C_A3B7;
pub const DAMAGE_PACK_BODY_ZONES: [u32; 6] = [
    0xDF22_65B3, // UpperTorso
    0xFCAB_007B, // LowerTorso
    0xB07D_2348, // LeftArm
    0xCF08_606E, // RightArm
    0x670B_F1B6, // LeftLeg
    0xF54F_8E33, // RightLeg
];

/// Verified 1.0.2.1 32-bit JOAAT skeleton bone hashes (`GET_PED_LAST_DAMAGE_BONE`,
/// `GET_ENTITY_BONE_INDEX_BY_NAME`, `_SET_BLEEDING_WOUND_EFFECT_ON_PED`).
pub const BONE_HEAD: u32 = joaat(b"SKEL_Head");
pub const BONE_NECK_1: u32 = joaat(b"SKEL_Neck_1");
pub const BONE_NECK0: u32 = joaat(b"SKEL_Neck0");
pub const BONE_NECK1: u32 = joaat(b"SKEL_Neck1");
pub const BONE_SPINE3: u32 = joaat(b"SKEL_Spine3");
pub const BONE_L_FOOT: u32 = joaat(b"SKEL_L_Foot");
pub const BONE_R_FOOT: u32 = joaat(b"SKEL_R_Foot");
pub const BONE_ROOT: u32 = joaat(b"SKEL_ROOT");
pub const INVALID_DAMAGE_BONE: u32 = 0x6686_685C;

pub const fn is_head_or_neck_bone(bone: u32) -> bool {
    matches!(bone, BONE_HEAD | BONE_NECK_1 | BONE_NECK0 | BONE_NECK1)
}

/// Verified melee weapon hashes from 1.0.2.1 `weapons.tsv` and melee catalog.
pub mod weapon_hash {
    // Unarmed
    pub const UNARMED_1021: u32 = 0x5595_784F;
    pub const UNARMED_LEGACY: u32 = 0xA271_9263;

    // Brass knuckles
    pub const KNUCKLES_1021: u32 = 0xE957_8D10;
    pub const KNUCKLES_ALT: u32 = 0xA219_CC0B;

    // Light blades (all 13 verified 1.0.2.1 knives)
    pub const KNIFE: u32 = 0xDB21_AC8C;
    pub const KNIFE_FOLDING: u32 = 0xDCB2_C88F;
    pub const KNIFE_SPRING: u32 = 0x69F8_257C;
    pub const KNIFE_BUSHCRAFT: u32 = 0x8D61_85FC;
    pub const KNIFE_CHEFS: u32 = 0x98E7_9C22;
    pub const KNIFE_COMBAT: u32 = 0x4969_611C;
    pub const KNIFE_DIVING: u32 = 0xEC26_DA4A;
    pub const KNIFE_EDC: u32 = 0xBB98_E9A9;
    pub const KNIFE_FILLET: u32 = 0x1F1A_340C;
    pub const KNIFE_HUNTING: u32 = 0x6B99_2EEE;
    pub const KNIFE_SURVIVAL: u32 = 0xA17B_7528;
    pub const KNIFE_SWITCHBLADE: u32 = 0x3DEF_9F33;
    pub const KNIFE_VEGETABLE: u32 = 0x8A54_5EC9;

    // Heavy blades
    pub const MACHETE: u32 = 0x2895_0C71;
    pub const MACHETE_ALT: u32 = 0xED6E_6008;
    pub const CLEAVER: u32 = 0xD5B2_8DE0;

    // Heavy blunt
    pub const SLEDGEHAMMER: u32 = 0x027D_F103;
    pub const SLEDGEHAMMER_ALT: u32 = 0xE5A9_3A13;
    pub const SHOVEL: u32 = 0xFB1F_3128;
    pub const SPADE: u32 = 0x44B3_E022;

    // Light blunt
    pub const BAT_ALUMINUM: u32 = 0xA856_495A;
    pub const BAT_BASEBALL: u32 = 0x29E4_8687;
    pub const BAT_ALT: u32 = 0x9F87_0712;
    pub const BATON: u32 = 0x3043_58ED;
    pub const BATON_ALT: u32 = 0x42E6_4E68;
    pub const HAMMER_CLAW: u32 = 0xF59F_9D17;
    pub const HAMMER_CLUB: u32 = 0x92B2_4A47;
    pub const HAMMER_ALT: u32 = 0xEE65_5336;
    pub const CROWBAR: u32 = 0xD39B_ACD9;
    pub const CROWBAR_ALT: u32 = 0x0365_E128;
    pub const MALLET: u32 = 0x72E7_B75C;
    pub const PIPE: u32 = 0x2EDA_FB4B;
    pub const PIPE_WRENCH: u32 = 0xDC97_2F17;
    pub const POOLCUE: u32 = 0x25DC_BACC;
    pub const POOLCUE_ALT: u32 = 0x252A_A32C;
    pub const TORQUE_WRENCH: u32 = 0xC64C_C482;
    pub const WRENCH: u32 = 0x6531_E559;
    pub const GOLFCLUB: u32 = 0x0B73_18B4;
    pub const TENNIS_RACKET: u32 = 0x3592_73AB;
}

/// Case-insensitive Jenkins one-at-a-time hash matching title `atStringHash`.
pub const fn joaat(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0;
    let mut i = 0;
    while i < bytes.len() {
        let mut b = bytes[i];
        if b >= b'A' && b <= b'Z' {
            b += 32;
        }
        hash = hash.wrapping_add(b as u32);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
        i += 1;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash = hash.wrapping_add(hash << 15);
    hash
}

/// Melee weapon class used for damage scaling, ground-stab selection, and injury rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeleeClass {
    None,
    Unarmed,
    Knuckles,
    LightBlade,
    HeavyBlade,
    LightBlunt,
    HeavyBlunt,
}

impl MeleeClass {
    pub fn classify(hash: u32, is_engine_melee: bool) -> Self {
        use weapon_hash as w;
        match hash {
            0 | w::UNARMED_1021 | w::UNARMED_LEGACY => Self::Unarmed,
            w::KNUCKLES_1021 | w::KNUCKLES_ALT => Self::Knuckles,
            w::KNIFE
            | w::KNIFE_FOLDING
            | w::KNIFE_SPRING
            | w::KNIFE_BUSHCRAFT
            | w::KNIFE_CHEFS
            | w::KNIFE_COMBAT
            | w::KNIFE_DIVING
            | w::KNIFE_EDC
            | w::KNIFE_FILLET
            | w::KNIFE_HUNTING
            | w::KNIFE_SURVIVAL
            | w::KNIFE_SWITCHBLADE
            | w::KNIFE_VEGETABLE => Self::LightBlade,
            w::MACHETE | w::MACHETE_ALT | w::CLEAVER => Self::HeavyBlade,
            w::SLEDGEHAMMER | w::SLEDGEHAMMER_ALT | w::SHOVEL | w::SPADE => Self::HeavyBlunt,
            w::BAT_ALUMINUM
            | w::BAT_BASEBALL
            | w::BAT_ALT
            | w::BATON
            | w::BATON_ALT
            | w::HAMMER_CLAW
            | w::HAMMER_CLUB
            | w::HAMMER_ALT
            | w::CROWBAR
            | w::CROWBAR_ALT
            | w::MALLET
            | w::PIPE
            | w::PIPE_WRENCH
            | w::POOLCUE
            | w::POOLCUE_ALT
            | w::TORQUE_WRENCH
            | w::WRENCH
            | w::GOLFCLUB
            | w::TENNIS_RACKET => Self::LightBlunt,
            _ if is_engine_melee => Self::LightBlunt,
            _ => Self::None,
        }
    }

    pub const fn is_unarmed_or_knuckles(self) -> bool {
        matches!(self, Self::Unarmed | Self::Knuckles)
    }

    pub const fn is_blade(self) -> bool {
        matches!(self, Self::LightBlade | Self::HeavyBlade)
    }

    pub const fn is_blunt(self) -> bool {
        matches!(self, Self::LightBlunt | Self::HeavyBlunt)
    }
}

/// 16-byte script entity handle (occupies two consecutive 64-bit native VM slots).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct EntityHandle {
    pub lo: u64,
    pub hi: u64,
}

impl EntityHandle {
    pub const ZERO: Self = Self { lo: 0, hi: 0 };

    pub const fn is_valid(self) -> bool {
        self.lo != 0 || self.hi != 0
    }
}

/// 3D world/local vector (occupies two consecutive 64-bit native VM slots).
#[derive(Clone, Copy, Debug, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn to_slots(self) -> [u64; 2] {
        let lo = u64::from(self.x.to_bits()) | (u64::from(self.y.to_bits()) << 32);
        let hi = u64::from(self.z.to_bits());
        [lo, hi]
    }

    pub fn from_slots(lo: u64, hi: u64) -> Self {
        Self {
            x: f32::from_bits((lo & 0xFFFF_FFFF) as u32),
            y: f32::from_bits((lo >> 32) as u32),
            z: f32::from_bits((hi & 0xFFFF_FFFF) as u32),
        }
    }

    pub fn dist_sq(self, other: Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }

    pub fn dist(self, other: Self) -> f32 {
        self.dist_sq(other).sqrt()
    }
}

/// 0x50-byte parameter block consumed by `TASK::TASK_PUT_PED_DIRECTLY_INTO_MELEE`
/// (`0x789001C6E3932EB5`, verified in `c_44c12c0.c:26381` & `c_379c990.c:34343`).
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct PutPedDirectlyIntoMeleeParams {
    pub actor: EntityHandle,      // +0x00
    pub target: EntityHandle,     // +0x10
    pub way: u8,                  // +0x20
    pub immediate: u8,            // +0x21
    pub pad22: u16,               // +0x22
    pub action_hash: u32,         // +0x24
    pub wrapper_flags: u32,       // +0x28
    pub override_f0: f32,         // +0x2C (-1.0 default)
    pub override_f1: f32,         // +0x30 (-1.0 default)
    pub reserved34: u32,          // +0x34
    pub branch_timeout_sec: f32,  // +0x38
    pub desired_tag_hash: u32,    // +0x3C
    pub approach_move_flags: u32, // +0x40
    pub reserved44: [u32; 3],     // +0x44..0x50
}

const _: () = assert!(size_of::<PutPedDirectlyIntoMeleeParams>() == 0x50);

/// 0x44-byte parameter block consumed by `TASK::TASK_GRAPPLE` (`0x310515848865D005`,
/// verified in `c_44c12c0.c:4355` & `c_379c990.c:34343`).
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct TaskGrappleParams {
    pub actor: EntityHandle,      // +0x00
    pub target: EntityHandle,     // +0x10
    pub direct: u8,               // +0x20 (1 = skip combat approach wrapper)
    pub force_immediate: u8,      // +0x21
    pub disable_auto_engage: u8,  // +0x22
    pub pad23: u8,                // +0x23
    pub action_hash: u32,         // +0x24 (0 -> CTaskMelee auto-injects 0x802c4396!)
    pub wrapper_flags: u32,       // +0x28
    pub override_f0: f32,         // +0x2C (-1.0)
    pub override_f1: f32,         // +0x30 (-1.0)
    pub reserved34: u32,          // +0x34
    pub branch_timeout_sec: f32,  // +0x38 (0.0)
    pub desired_tag_hash: u32,    // +0x3C (0)
    pub approach_move_flags: u32, // +0x40 (0)
}

const _: () = assert!(size_of::<TaskGrappleParams>() == 0x48); // padded to align(8); first 0x44 bytes read

/// 0x80-byte request struct consumed by `PED::_REQUEST_RAGDOLL_FOR_PED`
/// (`0x54B629567F80CD9A`, verified in `c_4bde8f0.c:5886-6544`).
#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct RagdollRequest {
    pub type_hash: u32,            // +0x00
    pub min_time_ms: i32,          // +0x04
    pub max_time_ms: i32,          // +0x08
    pub script_behavior_hash: u32, // +0x0C
    pub impulse1: [f32; 4],        // +0x10
    pub impulse_local_space: u8,   // +0x20
    pub _pad21: [u8; 15],          // +0x21..0x30
    pub impulse2: [f32; 4],        // +0x30
    pub extra_vec: [f32; 4],       // +0x40
    pub bone_hash: u32,            // +0x50
    pub _pad54: [u32; 3],          // +0x54..0x60
    pub local_offset: [f32; 4],    // +0x60
    pub instigator: EntityHandle,  // +0x70
}

const _: () = assert!(size_of::<RagdollRequest>() == 0x80);

// ---------------------------------------------------------------------------
// Verified 1.0.2.1 native hashes
// ---------------------------------------------------------------------------

pub(crate) mod hash {
    // Player / Screen / Session state
    pub const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
    pub const IS_SCREEN_FADED_OUT: u64 = 0x20D0_07B8_0AB8_D37F;
    pub const GET_IS_LOADING_SCREEN_ACTIVE: u64 = 0x6F9A_64F3_8E2B_40A7;
    pub const IS_CUTSCENE_PLAYING: u64 = 0x5729_0336_25ED_A6F2;
    pub const SET_IS_ACTION_MODE_FORCED_FOR_PLAYER: u64 = 0x34F5_6E76_DC3A_A7C8;

    // Entity
    pub const DOES_ENTITY_EXIST: u64 = 0xD1F0_E988_2BD4_2914;
    pub const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
    pub const GET_ENTITY_HEALTH: u64 = 0x158C_3F08_7DC9_7878;
    pub const GET_ENTITY_MAX_HEALTH: u64 = 0x92E8_F3C3_EA28_A89F;
    pub const SET_ENTITY_HEALTH: u64 = 0x7420_54EA_53D8_9812;
    pub const IS_ENTITY_DEAD: u64 = 0x18AF_B445_82A4_E077;
    pub const IS_ENTITY_ON_FIRE: u64 = 0x31DA_83C1_E428_3C8E;
    pub const IS_ENTITY_A_MISSION_ENTITY: u64 = 0xB24B_442E_EC7E_6F09;
    pub const GET_ENTITY_HEIGHT_ABOVE_GROUND: u64 = 0x5F70_9C16_F2C4_A451;
    pub const GET_ENTITY_BONE_INDEX_BY_NAME: u64 = 0x3893_EDB1_4535_7016;
    pub const GET_WORLD_POSITION_OF_ENTITY_BONE: u64 = 0xCB97_E35A_7D30_5AF1;
    pub const HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY_WITH_DAMAGE_TYPE: u64 = 0x887F_389D_DD2C_D743;
    pub const SET_ENTITY_VULNERABLE_TO_EXECUTION: u64 = 0x08AD_EC6B_6C8D_F312;

    // Ped state, config flags & weapons
    pub const IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;
    pub const IS_PED_A_PLAYER: u64 = 0x7393_4974_EDAC_B3CB;
    pub const IS_PED_RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
    pub const IS_PED_IN_MELEE_COMBAT: u64 = 0xE152_AEA6_B1DF_64D3;
    pub const IS_PED_IN_ANY_VEHICLE: u64 = 0xE2DA_35F4_6685_4298;
    pub const IS_PED_DEAD_OR_DYING: u64 = 0x7736_AFC7_CCE8_2124;
    pub const IS_INCAPACITATED: u64 = 0x8DB9_81B6_7C2A_6B29;
    pub const IS_PED_IN_WRITHE: u64 = 0xD918_29BF_2149_2ADE;
    pub const GET_PED_HEALTH_STATE: u64 = 0x7B47_46AD_264E_F619;
    pub const WAS_PED_KNOCKED_OUT: u64 = 0x1531_12DE_9E89_808C;
    pub const GET_PED_LAST_DAMAGE_BONE: u64 = 0x4261_5B63_28A6_9F09;
    pub const GET_SELECTED_PED_WEAPON: u64 = 0xA8FE_D254_7BDA_3A0F;
    pub const IS_WEAPON_MELEE_WEAPON: u64 = 0x2BDF_BF25_6A6C_7C23;
    pub const MAKE_PED_DROP_WEAPON: u64 = 0x1AFD_2C98_310B_39A2;
    pub const GET_PED_CONFIG_FLAG: u64 = 0x376D_4AEC_811A_CEE7;
    pub const SET_PED_CONFIG_FLAG: u64 = 0x40BE_3B9C_E6EC_01B3;

    // Melee targeting, grapple, stance & action disable flags
    pub const GET_MELEE_TARGET_FOR_PED: u64 = 0xED68_02C6_E75C_1611;
    pub const GET_PED_IS_GRAPPLING: u64 = 0xEE44_9C98_F166_1C40;
    pub const GET_PED_IS_BEING_GRAPPLED: u64 = 0x4A74_FBEA_C420_30DA;
    pub const GET_PED_GRAPPLE_STATE: u64 = 0x68E5_597F_DCEE_0EA2;
    pub const GET_PED_GRAPPLE_ACTION: u64 = 0xF029_0C1C_8AC4_EA52;
    pub const GET_PED_GRAPPLER: u64 = 0x9DD6_2CE8_2F48_514A;
    pub const IS_PED_PERFORMING_MELEE_ACTION: u64 = 0x0667_F028_2335_E6E2;
    pub const SET_PED_MELEE_ACTION_DISABLE_FLAG: u64 = 0x9342_9835_3F80_68EE;
    pub const CLEAR_PED_MELEE_ACTION_DISABLE_FLAG: u64 = 0x5117_488E_EC42_0EA9;
    pub const SET_PED_TARGET_ACTION_DISABLE_FLAG: u64 = 0x66E4_AFB2_2913_D6D9;
    pub const CLEAR_PED_TARGET_ACTION_DISABLE_FLAG: u64 = 0xE938_BD84_E5FB_A373;
    pub const TASK_PUT_PED_DIRECTLY_INTO_MELEE: u64 = 0x7890_01C6_E393_2EB5;
    pub const TASK_GRAPPLE: u64 = 0x3105_1584_8865_D005;
    pub const SET_PED_MELEE_ABILITY: u64 = 0x0B0B_2E48_F90A_640D;
    pub const SET_MELEE_ONLY: u64 = 0x00B9_ADCF_9CDA_1D8F;
    pub const SET_MELEE_TARGET_RANGE: u64 = 0x3C23_7D14_184A_9CF6;
    pub const RESET_MELEE_TARGET_RANGE: u64 = 0x70B5_4640_DE6D_2450;
    pub const SET_MELEE_TRIGGER_RANGE: u64 = 0x49BF_8B0B_044F_142F;
    pub const SET_MELEE_ACTION: u64 = 0xC8E3_8BF8_3B75_0BDF;
    pub const PERSCHAR_FROM_PED: u64 = 0xC2AF_EF69_CD5E_1C47;
    pub const PERSCHAR_INFO_HASH: u64 = 0xE14D_40F7_F7B2_B95D;
    pub const MAKEUP_WEAR: u64 = 0xB21E_AEEC_FFE1_B337;
    pub const HAIR_WETNESS: u64 = 0x1012_8FD6_A87E_E4A5;
    pub const SET_MODIFIER: u64 = 0xDF6B_189F_EBC2_F881;
    pub const MODIFIER_INDEX: u64 = 0x6C1D_4C2C_58FA_C6BD;
    pub const MODIFIER_STRENGTH: u64 = 0x3AB3_C0C8_0248_B363;
    pub const CLEAR_MODIFIER: u64 = 0x29CB_6E04_F1C0_B50D;
    pub const SET_PED_MELEE_ATTACK_TIMER: u64 = 0xD97D_0242_193A_B931;
    pub const ENABLE_PED_COMBAT_STANCE: u64 = 0xD7E6_EB2F_7F2A_BEB3;
    pub const CLEAR_PED_COMBAT_STANCE: u64 = 0x1694_9799_D9A3_FD3A;

    // Damage modifiers & stamina
    pub const GET_DAMAGE_MODIFIER_FOR_DAMAGE_TYPE: u64 = 0xF5F8_1D30_CBD8_EC18;
    pub const SET_DAMAGE_MODIFIER_FOR_DAMAGE_TYPE: u64 = 0x3820_10F8_E2E7_29CB;
    pub const SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER: u64 = 0x22BE_8DAB_99B9_F212;
    pub const RESET_AI_MELEE_WEAPON_DAMAGE_MODIFIER: u64 = 0x2E29_C3C0_B91A_9583;
    pub const GET_STAMINA_DEPLETION_MULTIPLIER: u64 = 0xA65F_76A4_7DA0_922A;
    pub const SET_STAMINA_DEPLETION_MULTIPLIER: u64 = 0x7A27_6DB4_10A5_C2DD;

    // Time scale & unscaled timer
    pub const GET_SCRIPT_TIME_SCALE: u64 = 0xAC6F_A543_38A2_1472;
    pub const SET_TIME_SCALE: u64 = 0xAF7A_B7A9_697D_509F;
    pub const GET_GAME_TIMER_NON_SCALED_CLIPPED: u64 = 0xDEFC_528D_B7C4_73AB;

    // Injuries, blood, sweat, hair dishevelment, props, rumble, camera shake, audio
    pub const APPLY_PED_DAMAGE_PACK: u64 = 0x7734_F6C0_B920_6E78;
    pub const SET_BLEEDING_WOUND_EFFECT_ON_PED: u64 = 0x18E4_6995_002A_B260;
    pub const UPDATE_BLEEDING_WOUND_EFFECT_ON_PED: u64 = 0x726E_E0B6_994E_3488;
    pub const ADD_BLOOD_POOL_AT_COORDS_WITH_PARAMS: u64 = 0x8A54_2395_08F7_D679;
    pub const GET_PED_SWEAT: u64 = 0x3EBF_ABE9_D5A7_677E;
    pub const CLEAR_PED_SWEAT: u64 = 0xEBD9_4156_96AC_CF5C;
    pub const SET_PED_SWEAT: u64 = 0xA69C_82E0_D84F_BFA0;
    /// Mislabeled `APPLY_PED_BLOOD_DAMAGE_BY_ZONE` in older lists; binary-verified to drive
    /// `hairmessiness` (`0x90de100d`) — used strictly for fight hair dishevelment.
    pub const SET_PED_HAIR_MESSINESS: u64 = 0x4D5D_9DF5_2545_5468;
    pub const KNOCK_OFF_PED_PROP: u64 = 0xC99E_A0B7_9028_7E95;
    pub const PAD_SET_CONTROL_SHAKE: u64 = 0xECA7_2F2A_B74C_7793;
    pub const SHAKE_GAMEPLAY_CAM: u64 = 0xAFAD_FAD6_264C_E4B9;
    pub const AUDIO_PLAY_PAIN: u64 = 0xFC75_A313_4365_1E99;
    pub const SPEECH_EVENT_ADD_SCRIPT_OVERRIDE: u64 = 0xA029_C510_F280_295A;
    pub const SPEECH_EVENT_REMOVE_SCRIPT_OVERRIDE: u64 = 0x920E_2B07_99F5_7078;

    // Ragdoll, Euphoria balance, drunkness, knockdowns, wake-up count, styles, combat AI
    pub const REQUEST_RAGDOLL_FOR_PED: u64 = 0x54B6_2956_7F80_CD9A;
    pub const CLEAR_RAGDOLL_BLOCKING_FLAGS: u64 = 0x302F_F5B4_2792_EFE0;
    pub const SET_PED_SUPPRESS_LOW_LOD_RAGDOLL: u64 = 0x295D_D864_69A6_A4C9;
    pub const BLOCK_PED_GETUP_FOR_TIME: u64 = 0xC308_5EDD_7CED_87A3;
    pub const IS_RAGDOLL_TIMER_ACTIVE_FOR_PED: u64 = 0x65E4_3BCA_5614_451F;
    pub const SET_PED_KNOCKOUT_THRESHOLD: u64 = 0xEBAC_1F71_D1A4_A2E0;
    pub const FAKE_SET_PED_LOCO_INJURED: u64 = 0xA716_7B7E_74C3_4F7E;
    pub const GET_PED_BRAWLING_STYLE: u64 = 0xBBA0_13AE_1394_A641;
    pub const SET_PED_BRAWLING_STYLE: u64 = 0xD773_2A92_7457_C33B;
    pub const RESET_PED_BRAWLING_STYLE: u64 = 0x1634_B203_6272_01D2;
    pub const GET_PED_COMBAT_ATTRIBUTE: u64 = 0x91D6_1B1C_33D4_DFA6;
    pub const SET_PED_COMBAT_ATTRIBUTES: u64 = 0xF86A_1FE6_6088_6B8C;
    pub const GET_COMBAT_FLOAT: u64 = 0xFAF7_F6F5_AD20_075E;
    pub const SET_COMBAT_FLOAT: u64 = 0xBE12_67E3_00BE_4B4E;
    pub const SET_PED_COMBAT_INFO: u64 = 0x6590_6998_C42C_E8FF;
    pub const GET_PED_COMBAT_MOVEMENT: u64 = 0x0351_4C0A_2156_DBED;
    pub const GET_PED_COMBAT_RANGE: u64 = 0x2471_D05F_0626_080D;
    pub const SET_PED_COMBAT_MOVEMENT: u64 = 0x6504_2FA8_B263_5EFF;
    pub const SET_PED_COMBAT_RANGE: u64 = 0x4DC1_B684_C39F_98B8;
}

/// Thin, type-safe wrapper over `pengvin_mod::hooks::Natives`.
///
/// Every method must only be called on the title's script tick thread (`tick()`).
#[derive(Clone, Copy)]
pub struct TitleNatives {
    n: Natives,
}

impl TitleNatives {
    pub const fn new(n: Natives) -> Self {
        Self { n }
    }

    pub fn exists(&self, h: u64) -> bool {
        self.n.exists(h)
    }

    fn call_bool(&self, h: u64, args: &[u64]) -> bool {
        unsafe { self.n.call::<1>(h, args) }.is_some_and(|r| (r[0] & 0xFFFF_FFFF) != 0)
    }

    fn call_u32(&self, h: u64, args: &[u64]) -> Option<u32> {
        unsafe { self.n.call::<1>(h, args) }.map(|r| (r[0] & 0xFFFF_FFFF) as u32)
    }

    fn call_i32(&self, h: u64, args: &[u64]) -> Option<i32> {
        self.call_u32(h, args).map(|v| v as i32)
    }

    fn call_f32(&self, h: u64, args: &[u64]) -> Option<f32> {
        self.call_u32(h, args).map(f32::from_bits)
    }

    fn call_handle(&self, h: u64, args: &[u64]) -> EntityHandle {
        unsafe { self.n.call::<2>(h, args) }
            .map(|r| EntityHandle { lo: r[0], hi: r[1] })
            .unwrap_or(EntityHandle::ZERO)
    }

    fn call_void(&self, h: u64, args: &[u64]) -> bool {
        unsafe { self.n.call_void(h, args) }
    }

    // --- Session & Player ---

    pub fn player_ped_id(&self) -> EntityHandle {
        self.call_handle(hash::PLAYER_PED_ID, &[])
    }

    pub fn is_screen_faded_out(&self) -> bool {
        self.call_bool(hash::IS_SCREEN_FADED_OUT, &[])
    }

    pub fn is_loading_screen_active(&self) -> bool {
        self.call_bool(hash::GET_IS_LOADING_SCREEN_ACTIVE, &[])
    }

    pub fn is_cutscene_playing(&self) -> bool {
        self.call_bool(hash::IS_CUTSCENE_PLAYING, &[])
    }

    pub fn set_action_mode_forced_for_player(&self, forced: bool) {
        self.call_void(
            hash::SET_IS_ACTION_MODE_FORCED_FOR_PLAYER,
            &[u64::from(forced)],
        );
    }

    // --- Entity ---

    pub fn does_entity_exist(&self, e: EntityHandle) -> bool {
        e.is_valid() && self.call_bool(hash::DOES_ENTITY_EXIST, &[e.lo, e.hi])
    }

    pub fn get_entity_coords(&self, e: EntityHandle, alive: bool) -> Option<Vec3> {
        if !e.is_valid() {
            return None;
        }
        unsafe {
            self.n
                .call::<2>(hash::GET_ENTITY_COORDS, &[e.lo, e.hi, u64::from(alive)])
        }
        .map(|r| Vec3::from_slots(r[0], r[1]))
    }

    pub fn get_entity_health(&self, e: EntityHandle) -> i32 {
        if !e.is_valid() {
            return 0;
        }
        self.call_i32(hash::GET_ENTITY_HEALTH, &[e.lo, e.hi])
            .unwrap_or(0)
    }

    pub fn get_entity_max_health(&self, e: EntityHandle) -> i32 {
        if !e.is_valid() {
            return 0;
        }
        self.call_i32(hash::GET_ENTITY_MAX_HEALTH, &[e.lo, e.hi])
            .unwrap_or(0)
    }

    pub fn set_entity_health(&self, e: EntityHandle, health: i32) {
        if !e.is_valid() {
            return;
        }
        // Verified 7-slot layout in c_3bf3b90.c:27346: (entity[2], health, killer[2], bool, bool)
        self.call_void(
            hash::SET_ENTITY_HEALTH,
            &[e.lo, e.hi, u64::from(health as u32), 0, 0, 0, 0],
        );
    }

    pub fn is_entity_dead(&self, e: EntityHandle) -> bool {
        !e.is_valid() || self.call_bool(hash::IS_ENTITY_DEAD, &[e.lo, e.hi])
    }

    pub fn is_entity_on_fire(&self, e: EntityHandle) -> bool {
        e.is_valid() && self.call_bool(hash::IS_ENTITY_ON_FIRE, &[e.lo, e.hi])
    }

    pub fn is_entity_a_mission_entity(&self, e: EntityHandle) -> bool {
        e.is_valid() && self.call_bool(hash::IS_ENTITY_A_MISSION_ENTITY, &[e.lo, e.hi])
    }

    pub fn get_entity_height_above_ground(&self, e: EntityHandle) -> f32 {
        if !e.is_valid() {
            return 0.0;
        }
        self.call_f32(hash::GET_ENTITY_HEIGHT_ABOVE_GROUND, &[e.lo, e.hi, 0])
            .unwrap_or(0.0)
    }

    pub fn has_entity_been_damaged_by_with_type(
        &self,
        victim: EntityHandle,
        source: EntityHandle,
        damage_type: i32,
        age_ms: u32,
    ) -> bool {
        if !victim.is_valid() || !source.is_valid() {
            return false;
        }
        self.call_bool(
            hash::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY_WITH_DAMAGE_TYPE,
            &[
                victim.lo,
                victim.hi,
                source.lo,
                source.hi,
                u64::from(damage_type as u32),
                u64::from(age_ms),
                0,
                0,
            ],
        )
    }

    pub fn set_entity_vulnerable_to_execution(&self, e: EntityHandle, vulnerable: bool) {
        if !e.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_ENTITY_VULNERABLE_TO_EXECUTION,
            &[e.lo, e.hi, u64::from(vulnerable)],
        );
    }

    // --- Ped state, config flags & weapon ---

    pub fn is_ped_human(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_PED_HUMAN, &[ped.lo, ped.hi])
    }

    pub fn is_ped_a_player(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_PED_A_PLAYER, &[ped.lo, ped.hi])
    }

    pub fn is_ped_ragdoll(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_PED_RAGDOLL, &[ped.lo, ped.hi])
    }

    pub fn is_ped_in_melee_combat(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_PED_IN_MELEE_COMBAT, &[ped.lo, ped.hi])
    }

    pub fn is_ped_in_any_vehicle(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_PED_IN_ANY_VEHICLE, &[ped.lo, ped.hi, 0, 0, 0])
    }

    pub fn is_ped_dead_or_dying(&self, ped: EntityHandle) -> bool {
        !ped.is_valid() || self.call_bool(hash::IS_PED_DEAD_OR_DYING, &[ped.lo, ped.hi])
    }

    pub fn is_incapacitated(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_INCAPACITATED, &[ped.lo, ped.hi, 0, 0])
    }

    pub fn is_ped_in_writhe(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_PED_IN_WRITHE, &[ped.lo, ped.hi])
    }

    pub fn get_ped_health_state(&self, ped: EntityHandle) -> u32 {
        if !ped.is_valid() {
            return health_state::DEAD;
        }
        self.call_u32(hash::GET_PED_HEALTH_STATE, &[ped.lo, ped.hi])
            .unwrap_or(health_state::HEALTHY)
    }

    pub fn was_ped_knocked_out(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::WAS_PED_KNOCKED_OUT, &[ped.lo, ped.hi])
    }

    pub fn get_ped_last_damage_bone(&self, ped: EntityHandle) -> Option<u32> {
        if !ped.is_valid() {
            return None;
        }
        let mut bone: u32 = 0;
        let ok = self.call_bool(
            hash::GET_PED_LAST_DAMAGE_BONE,
            &[ped.lo, ped.hi, (&raw mut bone) as usize as u64],
        );
        if ok && bone != 0 && bone != INVALID_DAMAGE_BONE && bone != BONE_ROOT {
            Some(bone)
        } else {
            None
        }
    }

    /// Resolves a 32-bit `joaat("SKEL_*")` bone hash to its world-space position via the verified
    /// 1.0.2.1 `GET_ENTITY_BONE_INDEX_BY_NAME` -> `GET_WORLD_POSITION_OF_ENTITY_BONE` pair.
    pub fn get_bone_world_pos(&self, ped: EntityHandle, bone_hash: u32) -> Option<Vec3> {
        if !ped.is_valid() || bone_hash == 0 {
            return None;
        }
        let idx = self.call_i32(
            hash::GET_ENTITY_BONE_INDEX_BY_NAME,
            &[ped.lo, ped.hi, u64::from(bone_hash)],
        )?;
        if idx < 0 {
            return None;
        }
        let pos = unsafe {
            self.n.call::<2>(
                hash::GET_WORLD_POSITION_OF_ENTITY_BONE,
                &[ped.lo, ped.hi, u64::from(idx as u32)],
            )
        }
        .map(|r| Vec3::from_slots(r[0], r[1]))?;
        if pos.x.is_finite()
            && pos.y.is_finite()
            && pos.z.is_finite()
            && (pos.x != 0.0 || pos.y != 0.0 || pos.z != 0.0)
        {
            Some(pos)
        } else {
            None
        }
    }

    pub fn get_selected_ped_weapon(&self, ped: EntityHandle) -> u32 {
        if !ped.is_valid() {
            return weapon_hash::UNARMED_1021;
        }
        self.call_u32(hash::GET_SELECTED_PED_WEAPON, &[ped.lo, ped.hi])
            .unwrap_or(weapon_hash::UNARMED_1021)
    }

    pub fn is_weapon_melee(&self, weapon: u32) -> bool {
        if weapon == 0
            || weapon == weapon_hash::UNARMED_1021
            || weapon == weapon_hash::UNARMED_LEGACY
        {
            return true;
        }
        if self.exists(hash::IS_WEAPON_MELEE_WEAPON) {
            self.call_bool(hash::IS_WEAPON_MELEE_WEAPON, &[u64::from(weapon)])
        } else {
            false
        }
    }

    pub fn make_ped_drop_weapon(&self, ped: EntityHandle) -> EntityHandle {
        if !ped.is_valid() {
            return EntityHandle::ZERO;
        }
        // Verified 6-slot call -> 2-slot handle return (`script_native_calls.tsv` & c_4a7f7b0.c)
        self.call_handle(hash::MAKE_PED_DROP_WEAPON, &[ped.lo, ped.hi, 1, 0, 0, 0])
    }

    pub fn get_ped_config_flag(&self, ped: EntityHandle, flag: u32) -> bool {
        ped.is_valid()
            && flag < 0x45C
            && self.call_bool(
                hash::GET_PED_CONFIG_FLAG,
                &[ped.lo, ped.hi, u64::from(flag)],
            )
    }

    pub fn set_ped_config_flag(&self, ped: EntityHandle, flag: u32, enabled: bool) {
        if !ped.is_valid() || flag >= 0x45C {
            return;
        }
        self.call_void(
            hash::SET_PED_CONFIG_FLAG,
            &[ped.lo, ped.hi, u64::from(flag), u64::from(enabled)],
        );
    }

    // --- Melee targeting, grapple, stance & action disable flags ---

    pub fn get_melee_target_for_ped(&self, ped: EntityHandle) -> EntityHandle {
        if !ped.is_valid() {
            return EntityHandle::ZERO;
        }
        self.call_handle(hash::GET_MELEE_TARGET_FOR_PED, &[ped.lo, ped.hi])
    }

    pub fn get_ped_is_grappling(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::GET_PED_IS_GRAPPLING, &[ped.lo, ped.hi])
    }

    pub fn get_ped_is_being_grappled(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::GET_PED_IS_BEING_GRAPPLED, &[ped.lo, ped.hi])
    }

    pub fn get_ped_grapple_state(&self, ped: EntityHandle) -> i32 {
        if !ped.is_valid() {
            return -1;
        }
        self.call_i32(hash::GET_PED_GRAPPLE_STATE, &[ped.lo, ped.hi])
            .unwrap_or(-1)
    }

    pub fn get_ped_grapple_action(&self, ped: EntityHandle) -> u32 {
        if !ped.is_valid() {
            return 0;
        }
        self.call_u32(hash::GET_PED_GRAPPLE_ACTION, &[ped.lo, ped.hi])
            .unwrap_or(0)
    }

    pub fn get_ped_grappler(&self, ped: EntityHandle) -> EntityHandle {
        if !ped.is_valid() {
            return EntityHandle::ZERO;
        }
        self.call_handle(hash::GET_PED_GRAPPLER, &[ped.lo, ped.hi])
    }

    pub fn is_ped_performing_melee_action(
        &self,
        ped: EntityHandle,
        query_mask: u32,
        exact_action: u32,
    ) -> bool {
        if !ped.is_valid() {
            return false;
        }
        self.call_bool(
            hash::IS_PED_PERFORMING_MELEE_ACTION,
            &[
                ped.lo,
                ped.hi,
                u64::from(query_mask),
                u64::from(exact_action),
            ],
        )
    }

    pub fn set_melee_action_disable_flag(&self, ped: EntityHandle, flag_index: u32) {
        if !ped.is_valid() || flag_index >= 63 {
            return;
        }
        self.call_void(
            hash::SET_PED_MELEE_ACTION_DISABLE_FLAG,
            &[ped.lo, ped.hi, u64::from(flag_index)],
        );
    }

    pub fn clear_melee_action_disable_flag(&self, ped: EntityHandle, flag_index: u32) {
        if !ped.is_valid() || flag_index >= 63 {
            return;
        }
        self.call_void(
            hash::CLEAR_PED_MELEE_ACTION_DISABLE_FLAG,
            &[ped.lo, ped.hi, u64::from(flag_index)],
        );
    }

    pub fn set_target_action_disable_flag(&self, ped: EntityHandle, flag_index: u32) {
        if !ped.is_valid() || flag_index >= 63 {
            return;
        }
        self.call_void(
            hash::SET_PED_TARGET_ACTION_DISABLE_FLAG,
            &[ped.lo, ped.hi, u64::from(flag_index)],
        );
    }

    pub fn clear_target_action_disable_flag(&self, ped: EntityHandle, flag_index: u32) {
        if !ped.is_valid() || flag_index >= 63 {
            return;
        }
        self.call_void(
            hash::CLEAR_PED_TARGET_ACTION_DISABLE_FLAG,
            &[ped.lo, ped.hi, u64::from(flag_index)],
        );
    }

    pub fn task_put_ped_directly_into_melee(
        &self,
        actor: EntityHandle,
        target: EntityHandle,
        action_hash: u32,
    ) -> bool {
        if !actor.is_valid() || !target.is_valid() || action_hash == 0 {
            return false;
        }
        let params = PutPedDirectlyIntoMeleeParams {
            actor,
            target,
            way: 1,
            immediate: 1,
            pad22: 0,
            action_hash,
            wrapper_flags: 0,
            override_f0: 0.0,
            override_f1: 0.0,
            reserved34: 0,
            branch_timeout_sec: 0.0,
            desired_tag_hash: 0,
            approach_move_flags: 0,
            reserved44: [0; 3],
        };
        self.call_void(
            hash::TASK_PUT_PED_DIRECTLY_INTO_MELEE,
            &[ptr::from_ref(&params) as usize as u64],
        )
    }

    pub fn task_grapple(&self, actor: EntityHandle, target: EntityHandle, direct: bool) -> bool {
        if !actor.is_valid() || !target.is_valid() {
            return false;
        }
        let params = TaskGrappleParams {
            actor,
            target,
            direct: u8::from(direct),
            force_immediate: 0,
            disable_auto_engage: 0,
            pad23: 0,
            action_hash: 0,
            wrapper_flags: 0,
            override_f0: -1.0,
            override_f1: -1.0,
            reserved34: 0,
            branch_timeout_sec: 0.0,
            desired_tag_hash: 0,
            approach_move_flags: 0,
        };
        self.call_bool(
            hash::TASK_GRAPPLE,
            &[ptr::from_ref(&params) as usize as u64],
        )
    }

    pub fn set_ped_melee_ability(&self, ped: EntityHandle, ability_hash: u32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_PED_MELEE_ABILITY,
            &[ped.lo, ped.hi, u64::from(ability_hash)],
        );
    }

    /// Sets per-ring AI melee attack cadence (`(0.0, 0.0)` resets to engine defaults).
    /// Slot 2 packs two `f32` values (`low32 = minMs`, `high32 = maxMs`), verified in `c_4bb68f0.c`.
    pub fn set_ped_melee_attack_timer(
        &self,
        ped: EntityHandle,
        min_ms: f32,
        max_ms: f32,
        ring_hash: u32,
    ) {
        if !ped.is_valid() {
            return;
        }
        let packed = u64::from(min_ms.to_bits()) | (u64::from(max_ms.to_bits()) << 32);
        self.call_void(
            hash::SET_PED_MELEE_ATTACK_TIMER,
            &[ped.lo, ped.hi, packed, u64::from(ring_hash)],
        );
    }

    pub fn enable_ped_combat_stance(&self, ped: EntityHandle, enable: bool) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::ENABLE_PED_COMBAT_STANCE,
            &[ped.lo, ped.hi, u64::from(enable)],
        );
    }

    pub fn clear_ped_combat_stance(&self, ped: EntityHandle) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(hash::CLEAR_PED_COMBAT_STANCE, &[ped.lo, ped.hi]);
    }

    // --- Damage scaling & stamina ---

    pub fn get_damage_modifier_for_type(&self, ped: EntityHandle, dmg_type: u32) -> Option<f32> {
        if !ped.is_valid() {
            return None;
        }
        self.call_f32(
            hash::GET_DAMAGE_MODIFIER_FOR_DAMAGE_TYPE,
            &[ped.lo, ped.hi, u64::from(dmg_type)],
        )
    }

    pub fn set_damage_modifier_for_type(&self, ped: EntityHandle, dmg_type: u32, scale: f32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_DAMAGE_MODIFIER_FOR_DAMAGE_TYPE,
            &[
                ped.lo,
                ped.hi,
                u64::from(dmg_type),
                u64::from(scale.to_bits()),
            ],
        );
    }

    pub fn set_ai_melee_weapon_damage_modifier(&self, scale: f32) {
        self.call_void(
            hash::SET_AI_MELEE_WEAPON_DAMAGE_MODIFIER,
            &[u64::from(scale.to_bits())],
        );
    }

    pub fn reset_ai_melee_weapon_damage_modifier(&self) {
        self.call_void(hash::RESET_AI_MELEE_WEAPON_DAMAGE_MODIFIER, &[]);
    }

    pub fn get_stamina_depletion_multiplier(&self, ped: EntityHandle) -> Option<f32> {
        if !ped.is_valid() {
            return None;
        }
        self.call_f32(hash::GET_STAMINA_DEPLETION_MULTIPLIER, &[ped.lo, ped.hi])
    }

    pub fn set_stamina_depletion_multiplier(&self, ped: EntityHandle, mult: f32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_STAMINA_DEPLETION_MULTIPLIER,
            &[ped.lo, ped.hi, u64::from(mult.max(0.0).to_bits())],
        );
    }

    // --- Time scale & unscaled timer ---

    pub fn get_script_time_scale(&self) -> Option<f32> {
        self.call_f32(hash::GET_SCRIPT_TIME_SCALE, &[])
    }

    pub fn set_time_scale(&self, scale: f32) {
        self.call_void(hash::SET_TIME_SCALE, &[u64::from(scale.to_bits())]);
    }

    pub fn get_unscaled_timer_ms(&self) -> u32 {
        self.call_i32(hash::GET_GAME_TIMER_NON_SCALED_CLIPPED, &[])
            .unwrap_or(0) as u32
    }

    // --- Injuries, blood, sweat, hair, props, rumble, camera shake, audio ---

    pub fn apply_ped_damage_pack(&self, ped: EntityHandle, pack_hash: u32, delay: f32, mult: f32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::APPLY_PED_DAMAGE_PACK,
            &[
                ped.lo,
                ped.hi,
                u64::from(pack_hash),
                u64::from(delay.to_bits()),
                u64::from(mult.to_bits()),
            ],
        );
    }

    pub fn set_bleeding_wound_effect(
        &self,
        ped: EntityHandle,
        variant: i32,
        bone_tag: u32,
        local_pos: Vec3,
        local_axis: Vec3,
        intensity: f32,
    ) {
        if !ped.is_valid() {
            return;
        }
        let pos = local_pos.to_slots();
        let axis = local_axis.to_slots();
        self.call_void(
            hash::SET_BLEEDING_WOUND_EFFECT_ON_PED,
            &[
                ped.lo,
                ped.hi,
                u64::from(variant.clamp(0, 5) as u32),
                u64::from(bone_tag),
                pos[0],
                pos[1],
                axis[0],
                axis[1],
                u64::from(intensity.clamp(0.0, 1.0).to_bits()),
            ],
        );
    }

    pub fn update_bleeding_wound_effect(&self, ped: EntityHandle, intensity: f32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::UPDATE_BLEEDING_WOUND_EFFECT_ON_PED,
            &[
                ped.lo,
                ped.hi,
                u64::from(intensity.clamp(0.0, 1.0).to_bits()),
            ],
        );
    }

    pub fn add_static_blood_splat(&self, pos: Vec3, size: f32) {
        let p = pos.to_slots();
        let clamped = size.clamp(0.06, 0.45);
        // growRate = 0.0 places a fixed-size splat and immediately frees the pool slot.
        self.call_void(
            hash::ADD_BLOOD_POOL_AT_COORDS_WITH_PARAMS,
            &[
                p[0],
                p[1],
                u64::from(clamped.to_bits()),
                u64::from(clamped.to_bits()),
                u64::from(0.0_f32.to_bits()),
                0,
                0,
                0,
            ],
        );
    }

    pub fn ped_sweat(&self, ped: EntityHandle) -> Option<f32> {
        self.call_f32(hash::GET_PED_SWEAT, &[ped.lo, ped.hi])
    }

    pub fn set_ped_sweat(&self, ped: EntityHandle, amount: f32) -> bool {
        self.call_void(
            hash::SET_PED_SWEAT,
            &[ped.lo, ped.hi, amount.clamp(0.0, 1.0).to_bits().into()],
        )
    }

    pub fn release_ped_sweat(&self, ped: EntityHandle, restore: Option<f32>) {
        // CLEAR zeroes the intensity. Only a negative SET releases the override
        // so the title can control sweat again.
        if let Some(amount) = restore {
            if amount > 0.0 {
                self.set_ped_sweat(ped, amount);
            } else {
                self.call_void(hash::CLEAR_PED_SWEAT, &[ped.lo, ped.hi]);
            }
        }
        self.call_void(
            hash::SET_PED_SWEAT,
            &[ped.lo, ped.hi, (-1.0f32).to_bits().into()],
        );
    }

    /// Dishevels the ped's hair (`hairmessiness` `0x90de100d`) on heavy strikes or knockdowns.
    pub fn add_ped_hair_messiness(&self, ped: EntityHandle, delta: f32, blend_sec: f32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_PED_HAIR_MESSINESS,
            &[
                ped.lo,
                ped.hi,
                u64::from(delta.clamp(0.0, 2.0).to_bits()),
                u64::from(blend_sec.clamp(0.05, 2.0).to_bits()),
                u64::from((-1.0_f32).to_bits()),
                u64::from(2.0_f32.to_bits()),
            ],
        );
    }

    pub fn knock_off_ped_prop(&self, ped: EntityHandle, hat: bool, glasses: bool, other: bool) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::KNOCK_OFF_PED_PROP,
            &[
                ped.lo,
                ped.hi,
                0,
                u64::from(hat),
                u64::from(glasses),
                u64::from(other),
            ],
        );
    }

    pub fn set_control_shake(&self, duration_ms: i32, frequency: i32) {
        let dur = duration_ms.clamp(20, 400);
        let freq = frequency.clamp(30, 255);
        self.call_void(
            hash::PAD_SET_CONTROL_SHAKE,
            &[0, u64::from(dur as u32), u64::from(freq as u32)],
        );
    }

    pub fn shake_gameplay_cam(&self, shake_hash: u32, amplitude: f32) {
        self.call_void(
            hash::SHAKE_GAMEPLAY_CAM,
            &[
                u64::from(shake_hash),
                u64::from(amplitude.clamp(0.0, 1.5).to_bits()),
            ],
        );
    }

    pub fn play_pain(&self, ped: EntityHandle, pain_id: u32, dmg: f32) {
        if !ped.is_valid() {
            return;
        }
        // Verified 6-slot layout in c_4bde8f0.c & script_native_calls.tsv
        self.call_void(
            hash::AUDIO_PLAY_PAIN,
            &[
                ped.lo,
                ped.hi,
                u64::from(pain_id.min(13)),
                u64::from(dmg.clamp(0.0, 100.0).to_bits()),
                0,
                0,
            ],
        );
    }

    pub fn add_speech_event_override(&self, event_id: i32, priority: i32, enable: bool) {
        self.call_void(
            hash::SPEECH_EVENT_ADD_SCRIPT_OVERRIDE,
            &[
                u64::from(event_id as u32),
                u64::from(priority as u32),
                u64::from(enable),
            ],
        );
    }

    pub fn remove_speech_event_override(&self, event_id: i32) {
        self.call_void(
            hash::SPEECH_EVENT_REMOVE_SCRIPT_OVERRIDE,
            &[u64::from(event_id as u32)],
        );
    }

    // --- Euphoria ragdoll, drunkness, knockdowns, wake-up count, styles, combat AI ---

    pub fn request_balance_stumble(
        &self,
        ped: EntityHandle,
        instigator: EntityHandle,
        min_ms: i32,
        max_ms: i32,
    ) -> bool {
        if !ped.is_valid() {
            return false;
        }
        let req = RagdollRequest {
            type_hash: ragdoll_type::BALANCE_STUMBLE,
            min_time_ms: min_ms.clamp(150, 2000),
            max_time_ms: max_ms.clamp(min_ms, 3000),
            script_behavior_hash: 0,
            impulse1: [0.0; 4],
            impulse_local_space: 0,
            _pad21: [0; 15],
            impulse2: [0.0; 4],
            extra_vec: [0.0; 4],
            bone_hash: 0,
            _pad54: [0; 3],
            local_offset: [0.0; 4],
            instigator,
        };
        self.call_bool(
            hash::REQUEST_RAGDOLL_FOR_PED,
            &[ped.lo, ped.hi, ptr::from_ref(&req) as usize as u64],
        )
    }

    pub fn clear_ragdoll_blocking_flags(&self, ped: EntityHandle, mask: u32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::CLEAR_RAGDOLL_BLOCKING_FLAGS,
            &[ped.lo, ped.hi, u64::from(mask & 0x001F_FFFF)],
        );
    }

    pub fn set_suppress_low_lod_ragdoll(&self, ped: EntityHandle, suppress: bool) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_PED_SUPPRESS_LOW_LOD_RAGDOLL,
            &[ped.lo, ped.hi, u64::from(suppress)],
        );
    }

    pub fn block_ped_getup_for_time(&self, ped: EntityHandle, ms: i32) {
        if !ped.is_valid() || ms <= 0 {
            return;
        }
        self.call_void(
            hash::BLOCK_PED_GETUP_FOR_TIME,
            &[ped.lo, ped.hi, u64::from(ms as u32)],
        );
    }

    pub fn is_ragdoll_timer_active(&self, ped: EntityHandle) -> bool {
        ped.is_valid() && self.call_bool(hash::IS_RAGDOLL_TIMER_ACTIVE_FOR_PED, &[ped.lo, ped.hi])
    }

    /// Sets `KnockedOutWakeUpCount` (`0..=2000`, verified in `c_14d4010.c:64252`).
    pub fn set_ped_knockout_wakeup_count(&self, ped: EntityHandle, count: u32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_PED_KNOCKOUT_THRESHOLD,
            &[ped.lo, ped.hi, u64::from(count.min(2000))],
        );
    }

    pub fn fake_set_ped_loco_injured(&self, ped: EntityHandle, injured: bool, blend: f32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::FAKE_SET_PED_LOCO_INJURED,
            &[
                ped.lo,
                ped.hi,
                u64::from(injured),
                u64::from(blend.to_bits()),
            ],
        );
    }

    pub fn get_ped_brawling_style(&self, ped: EntityHandle) -> u32 {
        if !ped.is_valid() {
            return 0;
        }
        self.call_u32(hash::GET_PED_BRAWLING_STYLE, &[ped.lo, ped.hi])
            .unwrap_or(0)
    }

    pub fn set_ped_brawling_style(&self, ped: EntityHandle, style_hash: u32) {
        if !ped.is_valid() || style_hash == 0 {
            return;
        }
        self.call_void(
            hash::SET_PED_BRAWLING_STYLE,
            &[ped.lo, ped.hi, u64::from(style_hash)],
        );
    }

    pub fn reset_ped_brawling_style(&self, ped: EntityHandle) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(hash::RESET_PED_BRAWLING_STYLE, &[ped.lo, ped.hi]);
    }

    pub fn try_combat_attribute(&self, ped: EntityHandle, attr: u32) -> Option<bool> {
        self.call_u32(
            hash::GET_PED_COMBAT_ATTRIBUTE,
            &[ped.lo, ped.hi, attr.into()],
        )
        .map(|v| v != 0)
    }

    pub fn get_ped_combat_attribute(&self, ped: EntityHandle, attr: u32) -> bool {
        ped.is_valid()
            && attr < 0xA3
            && self.call_bool(
                hash::GET_PED_COMBAT_ATTRIBUTE,
                &[ped.lo, ped.hi, u64::from(attr)],
            )
    }

    pub fn set_ped_combat_attribute(&self, ped: EntityHandle, attr: u32, enabled: bool) {
        if !ped.is_valid() || attr >= 0xA3 {
            return;
        }
        self.call_void(
            hash::SET_PED_COMBAT_ATTRIBUTES,
            &[ped.lo, ped.hi, u64::from(attr), u64::from(enabled)],
        );
    }

    pub fn get_combat_float(&self, ped: EntityHandle, index: u32) -> Option<f32> {
        if !ped.is_valid() || index >= 0x55 {
            return None;
        }
        self.call_f32(hash::GET_COMBAT_FLOAT, &[ped.lo, ped.hi, u64::from(index)])
    }

    pub fn set_combat_float(&self, ped: EntityHandle, index: u32, value: f32) {
        if !ped.is_valid() || index >= 0x55 {
            return;
        }
        self.call_void(
            hash::SET_COMBAT_FLOAT,
            &[ped.lo, ped.hi, u64::from(index), u64::from(value.to_bits())],
        );
    }

    pub fn set_ped_combat_info(&self, ped: EntityHandle, profile_hash: u32) {
        if !ped.is_valid() || profile_hash == 0 {
            return;
        }
        self.call_void(
            hash::SET_PED_COMBAT_INFO,
            &[ped.lo, ped.hi, u64::from(profile_hash)],
        );
    }

    pub fn combat_movement(&self, h: EntityHandle) -> Option<i32> {
        self.call_i32(hash::GET_PED_COMBAT_MOVEMENT, &[h.lo, h.hi])
            .filter(|v| (0..=3).contains(v))
    }
    pub fn combat_range(&self, h: EntityHandle) -> Option<i32> {
        self.call_i32(hash::GET_PED_COMBAT_RANGE, &[h.lo, h.hi])
            .filter(|v| (0..=3).contains(v))
    }

    pub fn set_ped_combat_movement(&self, ped: EntityHandle, movement: i32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_PED_COMBAT_MOVEMENT,
            &[ped.lo, ped.hi, u64::from(movement as u32)],
        );
    }

    pub fn set_ped_combat_range(&self, ped: EntityHandle, range: i32) {
        if !ped.is_valid() {
            return;
        }
        self.call_void(
            hash::SET_PED_COMBAT_RANGE,
            &[ped.lo, ped.hi, u64::from(range as u32)],
        );
    }
}

// ---------------------------------------------------------------------------
// Environmental Melee Range Tuning (1.0.2.1 build-stamp gated, 100% reversible)
// ---------------------------------------------------------------------------

/// Verified 1.0.2.1 Environmental Melee float tunables (`0x148fe3a60..0x148fe3c48`).
const ENV_MELEE_TUNABLES: [(usize, f32); 6] = [
    (0x08FE_3A84, 1.60), // Master max detection range cap
    (0x08FE_3AE0, 1.50), // Drop-off / ledge / rail detector range
    (0x08FE_3B18, 1.50), // Navmesh ledge / rail query range
    (0x08FE_3B78, 1.50), // Interactive cover / window / breakable prop range
    (0x08FE_3BA4, 1.50), // Slammable / throwable prop search radius
    (0x08FE_3C10, 1.60), // Wall / counter / table surface detection range
];

pub struct EnvMeleeGuard {
    supported: bool,
    title_base: usize,
    active: bool,
    originals: [(usize, f32); ENV_MELEE_TUNABLES.len()],
}

impl EnvMeleeGuard {
    pub fn new(host: Host) -> Self {
        let base = host.title_base();
        let supported = base > 0x10000 && host.title_timestamp() == K_BUILD_STAMP;
        Self {
            supported,
            title_base: base,
            active: false,
            originals: [(0, 0.0); ENV_MELEE_TUNABLES.len()],
        }
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_enabled(&mut self, host: Host, enable: bool) {
        if !self.supported || self.active == enable {
            return;
        }
        let mem = host.memory();
        if enable {
            // Snapshot exact original floats and validate they are sane finite positive distances
            // before writing expanded values.
            for (i, &(rva, _)) in ENV_MELEE_TUNABLES.iter().enumerate() {
                let addr = self.title_base + rva;
                let Some(val) = (unsafe { mem.read_val::<f32>(addr) }) else {
                    return;
                };
                if !val.is_finite() || val <= 0.05 || val > 50.0 {
                    return;
                }
                self.originals[i] = (rva, val);
            }
            for (i, &(rva, mult)) in ENV_MELEE_TUNABLES.iter().enumerate() {
                let addr = self.title_base + rva;
                let boosted = (self.originals[i].1 * mult).min(12.0);
                let _ = unsafe { mem.write(addr, &boosted.to_le_bytes()) };
            }
            self.active = true;
        } else {
            self.restore(host);
        }
    }

    pub fn restore(&mut self, host: Host) {
        if !self.active || !self.supported {
            return;
        }
        let mem = host.memory();
        for &(rva, orig) in &self.originals {
            if rva != 0 {
                let _ = unsafe { mem.write(self.title_base + rva, &orig.to_le_bytes()) };
            }
        }
        self.active = false;
    }
}

// ---------------------------------------------------------------------------
// Engine-Native CMeleeAction Ground-Stab Table Swap (1.0.2.1, 100% reversible)
// ---------------------------------------------------------------------------

/// Verified 1.0.2.1 `DAT_14abb6490` (global melee action manager) and `SortedTable_FindPtrByHash`.
const K_MELEE_MOVES_MANAGER_RVA: usize = 0x0ABB_6490;
const K_SORTED_TABLE_FIND_RVA: usize = 0x013D_7DC0;
const K_SORTED_TABLE_SIG: [u8; 13] = [
    0x56, 0x44, 0x0F, 0xB7, 0x81, 0xA8, 0x00, 0x00, 0x00, 0x4D, 0x85, 0xC0, 0x74,
];
const K_MOVE_BODY_OFFSET: usize = 0x20;
const K_MOVE_BODY_SIZE: usize = 0xB0;
const K_MOVE_KIND_OFFSET: usize = 0xA0;
const K_KIND_STOMP: u32 = 0xD588_5313;
const K_KIND_STRIKE: u32 = 0xE510_5CF7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundStrikePool {
    Stabs,
    Chops,
    Blows,
}

impl GroundStrikePool {
    pub const fn hashes(self) -> &'static [u32; 3] {
        match self {
            Self::Stabs => &KNIFE_GROUND_STABS,
            Self::Chops => &HEAVY_BLADE_GROUND_CHOPS,
            Self::Blows => &ONE_HAND_BLUNT_GROUND_BLOWS,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stabs => "knife ground-stabs",
            Self::Chops => "heavy-blade ground-chops",
            Self::Blows => "one-handed blunt ground-blows",
        }
    }
}

#[derive(Clone, Copy)]
struct SavedStompSlot {
    addr: usize,
    was: [u8; K_MOVE_BODY_SIZE],
    now: [u8; K_MOVE_BODY_SIZE],
}

impl Default for SavedStompSlot {
    fn default() -> Self {
        Self {
            addr: 0,
            was: [0u8; K_MOVE_BODY_SIZE],
            now: [0u8; K_MOVE_BODY_SIZE],
        }
    }
}

/// Temporarily swaps the title's 3 stomp `CMeleeAction` definitions (`+0x20..+0xD0`, preserving
/// each entry's name hash at `+0x10` and table order) with the index-matched knife stab,
/// heavy-blade chop, or one-handed blunt blow definitions while the player holds a matching
/// weapon. Cooperates cleanly with other mods (e.g. Enhanced Gore) by checking `+0xA0` before
/// swapping and verifying exact byte ownership before restoring.
pub struct GroundStabTable {
    supported: bool,
    title_base: usize,
    active_pool: Option<GroundStrikePool>,
    saved: [SavedStompSlot; 3],
    logged_once: bool,
    last_check_ms: u32,
}

impl GroundStabTable {
    pub fn new(host: Host) -> Self {
        let base = host.title_base();
        let mut supported = false;
        if base > 0x10000 && host.title_timestamp() == K_BUILD_STAMP {
            let mut sig = [0u8; K_SORTED_TABLE_SIG.len()];
            if host.memory().read(base + K_SORTED_TABLE_FIND_RVA, &mut sig)
                && sig == K_SORTED_TABLE_SIG
            {
                supported = true;
            }
        }
        Self {
            supported,
            title_base: base,
            active_pool: None,
            saved: [SavedStompSlot::default(); 3],
            logged_once: false,
            last_check_ms: 0,
        }
    }

    pub const fn is_supported(&self) -> bool {
        self.supported
    }

    pub const fn is_swapped(&self) -> bool {
        self.active_pool.is_some()
    }

    fn entries(&self, host: Host) -> Option<(usize, usize)> {
        if !self.supported {
            return None;
        }
        let mem = host.memory();
        let manager =
            unsafe { mem.read_val::<usize>(self.title_base + K_MELEE_MOVES_MANAGER_RVA)? };
        if manager <= 0x10000 {
            return None;
        }
        let table = unsafe { mem.read_val::<usize>(manager + 8)? };
        if table <= 0x10000 {
            return None;
        }
        let count = unsafe { mem.read_val::<u16>(table + 0xA8)? } as usize;
        if count == 0 || count > 32768 {
            return None;
        }
        let entries = unsafe { mem.read_val::<usize>(table + 0xA0)? };
        if entries <= 0x10000 {
            return None;
        }

        Some((entries, count))
    }

    /// Pure read-only binary search matching `SortedTable_FindPtrByHash` (`0x1413D7DC0`)
    /// on `*(DAT_14abb6490 + 8)`: 16-byte entries (`+0x00: u32 hash`, `+0x08: usize ptr`).
    fn lookup_move(&self, host: Host, hash: u32) -> Option<usize> {
        let mem = host.memory();
        let (entries, count) = self.entries(host)?;
        let mut lo = 0usize;
        let mut hi = count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let key = unsafe { mem.read_val::<u32>(entries + mid * 16)? };
            if key < hash {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo >= count {
            return None;
        }
        let key = unsafe { mem.read_val::<u32>(entries + lo * 16)? };
        if key != hash {
            return None;
        }
        let ptr = unsafe { mem.read_val::<usize>(entries + lo * 16 + 8)? };
        if ptr <= 0x10000 {
            return None;
        }
        let stored_hash = unsafe { mem.read_val::<u32>(ptr + 0x10)? };
        (stored_hash == hash).then_some(ptr)
    }

    pub fn sync(
        &mut self,
        host: Host,
        desired: Option<GroundStrikePool>,
        player_performing_melee: bool,
        debug_log: bool,
        now_ms: u32,
    ) {
        if !self.supported || desired == self.active_pool || player_performing_melee {
            return;
        }
        if now_ms.wrapping_sub(self.last_check_ms) < 100 {
            return;
        }
        self.last_check_ms = now_ms;

        self.restore(host);
        let Some(pool) = desired else {
            return;
        };

        let mem = host.memory();
        let strike_hashes = pool.hashes();
        let mut slots = [SavedStompSlot::default(); 3];
        for i in 0..3 {
            let Some(stomp_ptr) = self.lookup_move(host, STOMP_ACTIONS[i]) else {
                return;
            };
            let Some(strike_ptr) = self.lookup_move(host, strike_hashes[i]) else {
                return;
            };
            let Some(stomp_kind) = (unsafe { mem.read_val::<u32>(stomp_ptr + K_MOVE_KIND_OFFSET) })
            else {
                return;
            };
            let Some(strike_kind) =
                (unsafe { mem.read_val::<u32>(strike_ptr + K_MOVE_KIND_OFFSET) })
            else {
                return;
            };
            // If another mod (e.g. Enhanced Gore) already swapped the stomp table to strikes,
            // leave it untouched and cooperate cleanly rather than overwriting or failing.
            if stomp_kind != K_KIND_STOMP || strike_kind != K_KIND_STRIKE {
                return;
            }
            let mut was = [0u8; K_MOVE_BODY_SIZE];
            let mut now = [0u8; K_MOVE_BODY_SIZE];
            if !mem.read(stomp_ptr + K_MOVE_BODY_OFFSET, &mut was)
                || !mem.read(strike_ptr + K_MOVE_BODY_OFFSET, &mut now)
            {
                return;
            }
            slots[i] = SavedStompSlot {
                addr: stomp_ptr,
                was,
                now,
            };
        }

        for slot in &slots {
            let _ = unsafe { mem.write(slot.addr + K_MOVE_BODY_OFFSET, &slot.now) };
        }
        self.saved = slots;
        self.active_pool = Some(pool);

        if !self.logged_once || debug_log {
            self.logged_once = true;
            host.log(
                if debug_log {
                    pengvin_mod::LogLevel::Debug
                } else {
                    pengvin_mod::LogLevel::Info
                },
                &format!("Ground-stab table active: {}", pool.label()),
            );
        }
    }

    pub fn restore(&mut self, host: Host) {
        if self.active_pool.is_none() || !self.supported {
            return;
        }
        self.active_pool = None;
        let mem = host.memory();
        let mut current = [0u8; K_MOVE_BODY_SIZE];
        for slot in &mut self.saved {
            if slot.addr > 0x10000
                && mem.read(slot.addr + K_MOVE_BODY_OFFSET, &mut current)
                && current == slot.now
            {
                let _ = unsafe { mem.write(slot.addr + K_MOVE_BODY_OFFSET, &slot.was) };
            }
            *slot = SavedStompSlot::default();
        }
    }
}

// ---------------------------------------------------------------------------
// PedPool enumeration (1.0.2.1 build-stamp gated, zero VISE dependency)
// ---------------------------------------------------------------------------

const K_POOL_RVA: usize = 0x0ABB_6918;
const K_ENTITY_TO_HANDLE_RVA: usize = 0x01FB_BAC0;
const K_SCRIPT_ENTITY_RESOLVE_RVA: usize = 0x037C_0820;
const K_GET_COMPONENT_0X46_RVA: usize = 0x04DA_10F0;
const K_FIND_TASK_0X8B_RVA: usize = 0x052F_0240;
const K_ENTITY_POS_OFFSET: usize = 0x70;
const K_INVALID_PED: u32 = 0x1FFFF;

/// Active `CMeleeAction` snapshot from `Task 0x8B` (`Ped_IsPerformingMeleeAction` chain).
#[derive(Clone, Copy, Debug)]
pub struct ActiveMeleeAction {
    pub hash: u32,
    #[allow(dead_code)]
    pub is_stomp: bool,
}

pub struct PedPoolReader {
    enabled: bool,
    title_base: usize,
}

impl PedPoolReader {
    pub fn new(host: Host) -> Self {
        let base = host.title_base();
        let enabled = base > 0x10000 && host.title_timestamp() == K_BUILD_STAMP;
        Self {
            enabled,
            title_base: base,
        }
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn entity_id(&self, host: Host, ped: EntityHandle) -> Option<u32> {
        if !self.enabled || !ped.is_valid() {
            return None;
        }
        let mem = host.memory();
        let mut handle = ped;
        let ped_ptr = unsafe {
            mem.call_win64(
                self.title_base + K_SCRIPT_ENTITY_RESOLVE_RVA,
                &[(&raw mut handle) as usize as u64],
            )
            .ok()? as usize
        };
        if ped_ptr <= 0x10000 {
            return None;
        }
        let entity_id = unsafe { mem.read_val::<u32>(ped_ptr + 0x9C)? };
        Some(entity_id)
    }

    /// Reads the ped's active `CMeleeAction` hash (`+0x10`) and `AT_STOMP` bit (`+0x80 & 0x20`,
    /// bit 69) via the exact read-only lookup chain used by `Ped_IsPerformingMeleeAction`.
    pub fn active_melee_action(&self, host: Host, ped: EntityHandle) -> Option<ActiveMeleeAction> {
        let mem = host.memory();
        let entity_id = self.entity_id(host, ped)?;
        let comp46 = unsafe {
            mem.call_win64(
                self.title_base + K_GET_COMPONENT_0X46_RVA,
                &[u64::from(entity_id)],
            )
            .ok()? as usize
        };
        if comp46 <= 0x10000 {
            return None;
        }
        let task_slots = unsafe { mem.read_val::<usize>(comp46 + 0x650)? };
        if task_slots <= 0x10000 {
            return None;
        }
        let task8b = unsafe {
            mem.call_win64(self.title_base + K_FIND_TASK_0X8B_RVA, &[task_slots as u64])
                .ok()? as usize
        };
        if task8b <= 0x10000 {
            return None;
        }
        let action_ptr = unsafe { mem.read_val::<usize>(task8b + 0x128)? };
        if action_ptr <= 0x10000 {
            return None;
        }
        let hash = unsafe { mem.read_val::<u32>(action_ptr + 0x10)? };
        let flags_80 = unsafe { mem.read_val::<u8>(action_ptr + 0x80)? };
        Some(ActiveMeleeAction {
            hash,
            // bit 69 = AT_STOMP (+0x80 & 0x20)
            is_stomp: (flags_80 & 0x20) != 0,
        })
    }

    /// Collects live ped handles within `max_radius` meters of `center` (excluding `player`).
    /// Caps output at `out_limit` entries so every tick stays bounded and fast.
    pub fn collect_nearby_peds(
        &self,
        host: Host,
        player: EntityHandle,
        center: Vec3,
        max_radius: f32,
        out: &mut Vec<EntityHandle>,
        out_limit: usize,
    ) {
        if !self.enabled || out_limit == 0 {
            return;
        }
        let mem = host.memory();
        let pool_ptr: usize = match unsafe { mem.read_val::<usize>(self.title_base + K_POOL_RVA) } {
            Some(p) if p > 0x10000 => p,
            _ => return,
        };
        let (storage, stride, capacity, flags, live_mask) = unsafe {
            let Some(storage) = mem.read_val::<usize>(pool_ptr) else {
                return;
            };
            let Some(stride) = mem.read_val::<u32>(pool_ptr + 8) else {
                return;
            };
            let Some(capacity) = mem.read_val::<u32>(pool_ptr + 12) else {
                return;
            };
            let Some(flags) = mem.read_val::<usize>(pool_ptr + 0x28) else {
                return;
            };
            let Some(live_mask) = mem.read_val::<u32>(pool_ptr + 0x30) else {
                return;
            };
            (storage, stride, capacity, flags, live_mask)
        };
        if storage <= 0x10000
            || flags <= 0x10000
            || stride == 0
            || stride > 0x10000
            || capacity == 0
            || capacity > 0x20000
            || live_mask == 0
        {
            return;
        }

        let max_r2 = max_radius * max_radius;
        let to_handle_fn = self.title_base + K_ENTITY_TO_HANDLE_RVA;

        for idx in 0..capacity {
            if out.len() >= out_limit {
                break;
            }
            let Some(entry) = (unsafe { mem.read_val::<u32>(flags + (idx as usize) * 4) }) else {
                continue;
            };
            if (entry & live_mask) != live_mask {
                continue;
            }
            let id = idx | (entry & 0x07FE_0000);
            if id == K_INVALID_PED {
                continue;
            }
            let ent = storage + (idx as usize) * (stride as usize);

            // Fast spatial pre-filter using packed entity position at +0x70 before invoking
            // `entity_to_handle` (avoids hundreds of Win64 calls per frame).
            let mut packed = [0u8; 16];
            if mem.read(ent + K_ENTITY_POS_OFFSET, &mut packed) {
                let pos = pengvin_mod::title::unpack(&packed);
                let dx = pos[0] - center.x;
                let dy = pos[1] - center.y;
                let dz = pos[2] - center.z;
                if dx * dx + dy * dy + dz * dz > max_r2 {
                    continue;
                }
            }

            let mut handle = EntityHandle::ZERO;
            let call_ok = unsafe {
                mem.call_win64(
                    to_handle_fn,
                    &[ent as u64, (&raw mut handle) as usize as u64, 2],
                )
                .is_ok()
            };
            if call_ok && handle.is_valid() && handle != player && !out.contains(&handle) {
                out.push(handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joaat_matches_known_combat_profiles() {
        assert_eq!(joaat(b"GYM_BRO"), combat_profile::GYM_BRO);
        assert_eq!(joaat(b"BOSS_SHACKFIGHT"), combat_profile::BOSS_SHACKFIGHT);
        assert_eq!(
            joaat(b"STRONG_MELEE_STANDARD_PED_AGGRESSIVE"),
            combat_profile::STRONG_MELEE
        );
        assert_eq!(joaat(b"GANG_STRONG"), combat_profile::GANG_STRONG);
        assert_eq!(joaat(b"BOSS_RAINA"), combat_profile::BOSS_RAINA);
        assert_eq!(joaat(b"BOSS_COKEHEAD"), combat_profile::BOSS_COKEHEAD);
        assert_eq!(joaat(b"MILITARY"), combat_profile::MILITARY);
    }

    #[test]
    fn vec3_slots_round_trip() {
        let v = Vec3::new(-123.5, 456.25, 19.75);
        let slots = v.to_slots();
        let back = Vec3::from_slots(slots[0], slots[1]);
        assert_eq!(back.x, v.x);
        assert_eq!(back.y, v.y);
        assert_eq!(back.z, v.z);
    }

    #[test]
    fn weapon_classification_covers_all_1021_melee_classes() {
        assert_eq!(
            MeleeClass::classify(weapon_hash::UNARMED_1021, true),
            MeleeClass::Unarmed
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::UNARMED_LEGACY, false),
            MeleeClass::Unarmed
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::KNUCKLES_1021, true),
            MeleeClass::Knuckles
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::KNIFE_DIVING, true),
            MeleeClass::LightBlade
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::KNIFE_COMBAT, true),
            MeleeClass::LightBlade
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::KNIFE_SWITCHBLADE, true),
            MeleeClass::LightBlade
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::MACHETE, true),
            MeleeClass::HeavyBlade
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::BAT_ALUMINUM, true),
            MeleeClass::LightBlunt
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::SLEDGEHAMMER, true),
            MeleeClass::HeavyBlunt
        );
        assert_eq!(
            MeleeClass::classify(weapon_hash::SHOVEL, true),
            MeleeClass::HeavyBlunt
        );
        assert_eq!(MeleeClass::classify(0x1234_5678, false), MeleeClass::None);
    }

    #[test]
    fn ground_strike_pools_and_one_hand_blunt_tools() {
        assert_eq!(GroundStrikePool::Stabs.hashes(), &KNIFE_GROUND_STABS);
        assert_eq!(GroundStrikePool::Chops.hashes(), &HEAVY_BLADE_GROUND_CHOPS);
        assert_eq!(
            GroundStrikePool::Blows.hashes(),
            &ONE_HAND_BLUNT_GROUND_BLOWS
        );
        assert!(is_one_hand_blunt_tool(weapon_hash::BATON));
        assert!(is_one_hand_blunt_tool(weapon_hash::HAMMER_CLAW));
        assert!(is_one_hand_blunt_tool(weapon_hash::CROWBAR));
        assert!(is_one_hand_blunt_tool(weapon_hash::WRENCH));
        assert!(!is_one_hand_blunt_tool(weapon_hash::BAT_BASEBALL));
        assert!(!is_one_hand_blunt_tool(weapon_hash::SHOVEL));
        assert!(!is_one_hand_blunt_tool(weapon_hash::KNIFE));
    }
}

// The setters don't return the old values. Only claim unoccupied fields on this build.
impl PedPoolReader {
    fn melee_component(&self, host: Host, ped: EntityHandle) -> Option<usize> {
        let id = self.entity_id(host, ped)?;
        let ptr = unsafe {
            host.memory()
                .call_win64(self.title_base + 0x04ED_A700, &[id.into()])
                .ok()?
        } as usize;
        (ptr > 0x10000).then_some(ptr)
    }

    pub fn claim_melee_only(&self, host: Host, n: TitleNatives, ped: EntityHandle) -> bool {
        let Some(ptr) = self.melee_component(host, ped) else {
            return false;
        };
        let mem = host.memory();
        let flags = unsafe { mem.read_val::<u8>(ptr + 0x10da9) };
        let tracked = unsafe { mem.read_val::<u32>(ptr + 0x10dac) };
        flags.is_some_and(|v| v & 4 == 0)
            && tracked.is_some_and(|v| v & 16 == 0)
            && n.set_melee_only(ped, true)
    }
}

#[derive(Default)]
pub struct PlayerReach {
    target: bool,
    trigger: bool,
}

impl PlayerReach {
    pub fn active(&self) -> bool {
        self.target || self.trigger
    }

    pub fn sync(
        &mut self,
        host: Host,
        pool: &PedPoolReader,
        n: TitleNatives,
        ped: EntityHandle,
        enable: bool,
    ) {
        const TARGET: f32 = 3.0;
        const TRIGGER: f32 = 2.1;
        if enable == self.active() {
            return;
        }
        let Some(ptr) = pool.melee_component(host, ped) else {
            *self = Self::default();
            return;
        };
        let mem = host.memory();
        let target = unsafe { mem.read_val::<f32>(ptr + 0x10d9c) };
        let trigger = unsafe { mem.read_val::<f32>(ptr + 0xf86c) };
        if enable {
            if target == Some(0.0)
                && trigger == Some(0.0)
                && unsafe { mem.read_val::<u32>(ptr + 0x10dac) }.is_some_and(|v| v & (1 << 11) == 0)
                && n.exists(hash::RESET_MELEE_TARGET_RANGE)
            {
                self.target = n.call_void(
                    hash::SET_MELEE_TARGET_RANGE,
                    &[ped.lo, ped.hi, TARGET.to_bits().into()],
                );
                self.trigger = n.call_void(
                    hash::SET_MELEE_TRIGGER_RANGE,
                    &[ped.lo, ped.hi, TRIGGER.to_bits().into()],
                );
            }
        } else {
            if self.target && target == Some(TARGET) {
                n.call_void(hash::RESET_MELEE_TARGET_RANGE, &[ped.lo, ped.hi]);
            }
            if self.trigger && trigger == Some(TRIGGER) {
                n.call_void(hash::SET_MELEE_TRIGGER_RANGE, &[ped.lo, ped.hi, 0]);
            }
            *self = Self::default();
        }
    }
}

impl TitleNatives {
    pub fn set_melee_only(&self, ped: EntityHandle, enabled: bool) -> bool {
        self.does_entity_exist(ped)
            && self.call_void(hash::SET_MELEE_ONLY, &[ped.lo, ped.hi, enabled.into()])
    }

    pub fn wear_makeup(&self, host: Host, player: EntityHandle) {
        // The native takes a 32-bit persistent character info hash and a rank. An unknown rank
        // falls back to clean, so check the live wear levels before requesting it.
        if host.title_timestamp() != K_BUILD_STAMP || host.title_base() <= 0x10000 {
            return;
        }
        let id = self.call_handle(hash::PERSCHAR_FROM_PED, &[player.lo, player.hi]);
        if !id.is_valid() {
            return;
        }
        let Some(info) = self
            .call_u32(hash::PERSCHAR_INFO_HASH, &[id.lo, id.hi])
            .filter(|&v| v != 0)
        else {
            return;
        };
        let mem = host.memory();
        let table = host.title_base() + 0x078A_BA48;
        let Some(pairs) = (unsafe { mem.read_val::<usize>(table) }).filter(|&p| p > 0x10000) else {
            return;
        };
        let Some(count) = (unsafe { mem.read_val::<u16>(table + 8) }).filter(|&n| n <= 64) else {
            return;
        };
        for i in 0..usize::from(count) {
            if let Some([key, 1]) = unsafe { mem.read_val::<[u32; 2]>(pairs + i * 8) } {
                if key != 0 && key != 0x44E2_1C90 {
                    self.call_void(hash::MAKEUP_WEAR, &[info.into(), 1]);
                }
                break;
            }
        }
    }

    pub fn set_hair_wetness(&self, ped: EntityHandle, sweat: f32) -> bool {
        let intensity = (sweat * 0.75).clamp(0.0, 0.75);
        self.call_void(
            hash::HAIR_WETNESS,
            &[ped.lo, ped.hi, intensity.to_bits().into()],
        )
    }

    pub fn try_special_move(&self, ped: EntityHandle, action: u32) -> bool {
        self.call_bool(hash::SET_MELEE_ACTION, &[ped.lo, ped.hi, action.into()])
    }
}

#[derive(Default)]
pub struct Concussion {
    last_hit: Option<u32>,
    pulse: Option<(i32, u32)>,
}

impl Concussion {
    pub fn active(&self) -> bool {
        self.pulse.is_some() || self.last_hit.is_some()
    }

    fn transition_idle(host: Host) -> bool {
        if host.title_timestamp() != K_BUILD_STAMP || host.title_base() <= 0x10000 {
            return false;
        }
        let mem = host.memory();
        unsafe {
            mem.read_val::<i32>(host.title_base() + 0x0AB4_BB0C) == Some(-1)
                && mem.read_val::<u8>(host.title_base() + 0x0AB4_BB18) == Some(0)
        }
    }

    pub fn hit(&mut self, host: Host, n: TitleNatives, now: u32) {
        let prev = self.last_hit.replace(now);
        if self.pulse.is_some()
            || !prev.is_some_and(|at| now.wrapping_sub(at) <= 3500)
            || !Self::transition_idle(host)
            || !n.exists(hash::CLEAR_MODIFIER)
            || !n.exists(hash::MODIFIER_STRENGTH)
            || n.call_i32(hash::MODIFIER_INDEX, &[]) != Some(-1)
        {
            return;
        }
        if n.call_void(hash::SET_MODIFIER, &[0x3352_1483])
            && let Some(index) = n.call_i32(hash::MODIFIER_INDEX, &[]).filter(|i| *i >= 0)
        {
            self.pulse = Some((index, now));
            self.last_hit = None;
            self.tick(host, n, now, true);
        }
    }

    fn strength(ms: u32) -> f32 {
        let t = (ms as f32 / 120.0)
            .min(1.0)
            .min(700u32.saturating_sub(ms) as f32 / 580.0);
        0.3 * t * t * (3.0 - 2.0 * t)
    }

    pub fn tick(&mut self, host: Host, n: TitleNatives, now: u32, enable: bool) {
        if !enable || self.last_hit.is_some_and(|at| now.wrapping_sub(at) > 3500) {
            self.last_hit = None;
        }
        let Some((index, start)) = self.pulse else {
            return;
        };
        // On shutdown release bookkeeping even if the native context has gone away.
        if !enable {
            self.pulse = None;
        }
        let Some(current) = n.call_i32(hash::MODIFIER_INDEX, &[]) else {
            return;
        };
        let age = now.wrapping_sub(start);
        if current != index || !Self::transition_idle(host) {
            self.pulse = None;
        } else if !enable || age >= 700 {
            if n.call_void(hash::CLEAR_MODIFIER, &[]) {
                self.pulse = None;
            }
        } else {
            n.call_void(
                hash::MODIFIER_STRENGTH,
                &[Self::strength(age).to_bits().into()],
            );
        }
    }
}

// Read a small slice per tick. Retain hashes only, never engine pointers to actions.
#[derive(Default)]
pub struct BrawlMoves {
    entries: usize,
    next: usize,
    found: [Option<u32>; 4],
    cycle: usize,
}

impl BrawlMoves {
    const BITS: [usize; 4] = [36, 50, 51, 59];

    fn eligible(words: [u32; 3], bit: usize) -> bool {
        // Action tags occupy 81 bits. Exclude finishers, stealth and victim actions.
        let has = |i: usize| words[i / 32] & (1 << (i % 32)) != 0;
        has(bit) && ![5, 22, 49, 62, 68, 69, 71, 74, 80].into_iter().any(has)
    }

    pub fn scan(&mut self, host: Host, table: &GroundStabTable) -> Option<()> {
        let (entries, count) = table.entries(host)?;
        if self.entries != entries {
            *self = Self {
                entries,
                ..Default::default()
            };
        }
        let mem = host.memory();
        let end = (self.next + 24).min(count);
        while self.next < end {
            let offset = entries + self.next * 16;
            self.next += 1;
            let (key, ptr) = unsafe {
                (
                    mem.read_val::<u32>(offset)?,
                    mem.read_val::<usize>(offset + 8)?,
                )
            };
            if key == 0 || ptr <= 0x10000 || unsafe { mem.read_val::<u32>(ptr + 0x10) } != Some(key)
            {
                continue;
            }
            let flags = unsafe { mem.read_val::<[u32; 3]>(ptr + 0x78)? };
            for (i, bit) in Self::BITS.iter().enumerate() {
                if Self::eligible(flags, *bit) {
                    self.found[i].get_or_insert(key);
                }
            }
        }
        Some(())
    }

    pub fn choose(&mut self, host: Host, table: &GroundStabTable, grapple: bool) -> Option<u32> {
        for _ in 0..if grapple { 1 } else { 3 } {
            let i = if grapple {
                0
            } else {
                self.cycle = self.cycle % 3 + 1;
                self.cycle
            };
            let Some(key) = self.found[i] else { continue };
            let ptr = table.lookup_move(host, key)?;
            let flags = unsafe { host.memory().read_val::<[u32; 3]>(ptr + 0x78)? };
            if Self::eligible(flags, Self::BITS[i]) {
                return Some(key);
            }
        }
        None
    }
}

#[cfg(test)]
mod brawl_tests {
    use super::*;
    #[test]
    fn pulse_fades_and_is_bounded() {
        assert_eq!(Concussion::strength(0), 0.0);
        assert_eq!(Concussion::strength(120), 0.3);
        assert_eq!(Concussion::strength(700), 0.0);
        assert!((0..800).all(|t| (0.0..=0.3).contains(&Concussion::strength(t))));
    }

    #[test]
    fn special_move_mask_excludes_executions_and_targets() {
        for bit in BrawlMoves::BITS {
            let mut action = [0; 3];
            action[bit / 32] = 1 << (bit % 32);
            assert!(BrawlMoves::eligible(action, bit));
            for excluded in [5, 22, 49, 62, 68, 69, 71, 74, 80] {
                let mut flags = action;
                flags[excluded / 32] |= 1 << (excluded % 32);
                assert!(!BrawlMoves::eligible(flags, bit));
            }
            assert!(!BrawlMoves::eligible([1 << 11, 0, 0], bit));
        }
    }
}
