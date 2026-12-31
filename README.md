# Brutal Combat

Standalone pure-PengVIn melee combat overhaul (ABI v1.6, zero VISE dependency) designed to pair cleanly with Overkill VI, Brutal Overkill, Enhanced Gore, or vanilla gameplay.

## Features

- **Dynamic Melee Damage Scaling** — Starts melee damage low and ramps up with each landed strike across one or multiple opponents so brawls actually play out the title's deeper built-in combos, counters, grapples, and ground exchanges. Covers every built-in melee weapon class (unarmed, brass knuckles, all 13 knives, machetes, cleavers, bats, batons, crowbars, hammers, pipes, wrenches, sledges, shovels, and more).
- **Impactful Hit-Stop & Combat Juice** — Smoothly eased unscaled hit-stop pulses (coexists cleanly with Focus and external slow-motion mods), scaled gamepad impact rumble, subtle gameplay camera impact shake, brawl taunts/pain vocals, progressive fight sweat, fight hair dishevelment, and knocking hats/glasses off on heavy head strikes.
- **Euphoria Rocked / Guard-Break & Stumble Physics** — Stacked head strikes and low-health brawls visibly rock opponents with decaying Euphoria balance sway while dropping their guard and sidestep, plus opt-in heavy-hit Euphoria stumbles, execution vulnerability windows, and heavy-hit weapon disarms.
- **Progressive Facial & Body Injuries** — Layers verified head/neck and body wound packs as opponents take repeated strikes, plus optional experimental multi-severity bone-attached bleeding and off-by-default bounded static ground blood splats.
- **Ground-Stabs, Continuing Ground-and-Pound & Grapple Assist** — Swaps stomps on downed or dead NPCs into knife ground-stabs or heavy-blade ground-chops, lets you configure continuing ground-and-pound (**Off**, **Extended**, or **Infinite Until Release** with smart posture detection), and includes an optional on-demand grapple assist (`G` / `LB + Y`) for initiating clinches and takedowns.
- **Hyper-Environmental Brawling ("Bar Fight Mode")** — Optional toggle that unlocks environmental melee slams and widens wall, counter, ledge, vehicle, and slammable-prop detection ranges for chaotic bar-fight brawls.
- **Fighting Styles & Stance Control** — Choose from 7 built-in player fighting style/ability presets (including **Gym Bro**, **Elite Fighter**, and **Boss Brawler**), copy any opponent's live fighting style with one click, enforce Boxing-Only / Kicks-Only / Standing Sparring rules, or lock ready combat stance during brawls.
- **Fair Fistfights, Tougher Brawlers & Crowd Chaos** — Optional anti-flee hand-to-hand lock, 24 built-in brawler AI profiles (Bouncer, Gym Bro, Gang Heavy, Boss Raina, Boss Cokehead, Heavy Bruiser, Tactical, Military, and more), 4-ring AI attack cadence (`Vanilla` / `Aggressive` / `Relentless`), opt-in Crowd Brawl dogpile aggression, Second Wind KO wake-ups, longer knockdowns, groggy hurt stance, and stamina control.
- **Training / Sparring Mode** — Compensates non-fatal melee damage for both fighters so you can practice combos, counters, and timing in extended sparring sessions.

## New in 1.1.0

- **Progressive Fight Sweat** now builds gradually on top of natural sweat and fades on both fighters after combat. The mod clears out-of-range player sweat left by older versions on load. Turning it off clears the sweat and hair wetness applied by the mod and gives control back to the title.

- **Crowd Brawl Aggression** lets engaged fighters bypass the attack queue. The cadence presets now include charging attackers. The AI picker adds 10 gang profiles, two aggressor profiles and a less athletic police profile. Existing preset numbers stay the same.
- **Extended Reach** gives the player a 3 m target range and a 2.1 m strike trigger during melee. **Ruthless Bosses** allows boss and Relentless Aggro fighters to finish downed targets.
- **Concussion Pulse** fades over 700 ms after two confirmed melee head or neck hits within 3.5 seconds. It yields to existing script grading and transitions.
- **Sweaty Hair** follows Fight Sweat. **Player Makeup Wear** asks the title for the first wear level on a head hit. This cosmetic change can persist. Leave it off if using Persistent Makeup.
- **Experimental Brawl Moves** uses the title’s action table on build 1.0.2.1. With Standard rules and Training off, tap **H** during an unarmed fight to request a grapple wall slam or cycle through available standing ledge kicks, shoves and object slaps. The title can decline an action. Try near a wall, ledge or prop. H also controls Toucan HUD, Homestead and OfHorse.

The new switches default to off. Choose **Vanilla** before engaging new fighters to leave their profiles alone. An already assigned AI profile can last for that opponent’s lifetime.

## Configuration

All settings are live-editable inside **PengVIn Mod Settings** and stay bidirectionally synchronized with `brutal_combat.ini` in the mod's data folder.

## Building

```bash
cargo build --release
```

Outputs `target/release/libbrutal_combat.so`. Pair with `mod.toml` inside a `brutal-combat/` folder under your PengVIn mods directory.
