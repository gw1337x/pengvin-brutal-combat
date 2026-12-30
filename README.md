# Brutal Combat

Standalone pure-PengVIn melee combat overhaul (ABI v1.6, zero VISE dependency) designed to pair cleanly with Overkill VI, Brutal Overkill, Enhanced Gore, or vanilla gameplay.

## Features

- **Dynamic Melee Damage Scaling** — Starts melee damage low and ramps up with each landed strike across one or multiple opponents so brawls actually play out the title's deeper built-in combos, counters, grapples, and ground exchanges. Covers every built-in melee weapon class (unarmed, brass knuckles, all 13 knives, machetes, cleavers, bats, batons, crowbars, hammers, pipes, wrenches, sledges, shovels, and more).
- **Impactful Hit-Stop & Combat Juice** — Smoothly eased unscaled hit-stop pulses (coexists cleanly with Focus and external slow-motion mods), scaled gamepad impact rumble, subtle gameplay camera impact shake, brawl taunts/pain vocals, progressive fight sweat, fight hair dishevelment, and knocking hats/glasses off on heavy head strikes.
- **Euphoria Rocked / Guard-Break & Stumble Physics** — Stacked head strikes and low-health brawls visibly rock opponents with decaying Euphoria balance sway while dropping their guard and sidestep, plus opt-in heavy-hit Euphoria stumbles, execution vulnerability windows, and heavy-hit weapon disarms.
- **Progressive Facial & Body Injuries** — Layers verified head/neck and body wound packs as opponents take repeated strikes, plus optional experimental multi-severity bone-attached bleeding and off-by-default bounded static ground blood splats.
- **Ground-Stabs, Continuing Ground-and-Pound & Grapple Assist** — Swaps stomps on downed or dead NPCs into knife ground-stabs or heavy-blade ground-chops, lets you configure continuing ground-and-pound (**Off**, **Extended**, or **Infinite Until Release** with smart posture detection), and includes an optional on-demand grapple assist (`G` / `LB + B`) for initiating clinches and takedowns.
- **Hyper-Environmental Brawling ("Bar Fight Mode")** — Optional toggle that unlocks environmental melee slams and widens wall, counter, ledge, vehicle, and slammable-prop detection ranges for chaotic bar-fight brawls.
- **Fighting Styles & Stance Control** — Choose from 7 built-in player fighting style/ability presets (including **Gym Bro**, **Elite Fighter**, and **Boss Brawler**), copy any opponent's live fighting style with one click, enforce Boxing-Only / Kicks-Only / Standing Sparring rules, or lock ready combat stance during brawls.
- **Fair Fistfights, Tougher Brawlers & Crowd Chaos** — Optional anti-flee hand-to-hand lock, 11 built-in brawler AI profiles (Bouncer, Gym Bro, Gang Heavy, Boss Raina, Boss Cokehead, Heavy Bruiser, Tactical, Military, and more), 3-ring AI attack cadence (`Vanilla` / `Aggressive` / `Relentless`), opt-in Crowd Brawl dogpile aggression, Second Wind KO wake-ups, longer knockdowns, groggy hurt stance, and stamina control.
- **Training / Sparring Mode** — Compensates non-fatal melee damage for both fighters so you can practice combos, counters, and timing in extended sparring sessions.

## Configuration

All settings are live-editable inside **PengVIn Mod Settings** and stay bidirectionally synchronized with `brutal_combat.ini` in the mod's data folder.

## Building

```bash
cargo build --release
```

Outputs `target/release/libbrutal_combat.so`. Pair with `mod.toml` inside a `brutal-combat/` folder under your PengVIn mods directory.
