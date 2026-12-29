# Brutal Combat

Standalone pure-PengVIn melee combat overhaul (ABI v1.6, zero VISE dependency) designed to pair cleanly with Overkill VI, Brutal Overkill, Enhanced Gore, or vanilla gameplay.

## Features

- **Dynamic Melee Damage Scaling** — Starts melee damage low and ramps up with each landed strike across one or multiple opponents so brawls actually play out the title's deeper built-in combos, counters, grapples, and ground exchanges. Configurable starting %, ramp per hit, max %, inactivity reset, plus toggles for blunt and blade weapons.
- **Impactful Hit-Stop & Physical Weight** — Brief unscaled hit-stop pulse on landed strikes (coexists cleanly with Focus and external slow-motion mods), scaled gamepad impact rumble, progressive fight sweat, and knocking hats/glasses off on heavy head blows.
- **Progressive Facial & Body Injuries** — Layers verified head/neck and body wound packs as opponents take repeated strikes, plus optional experimental bone-attached bleeding and off-by-default bounded static ground blood splats.
- **Ground-Stabs & Chops Instead of Stomping** — Automatically swaps stomps on downed or dead NPCs into knife ground-stabs or heavy-blade ground-chops (machete/cleaver).
- **Continuing Ground-and-Pound (Configurable)** — Choose between **Off (Vanilla)**, **Extended** (configurable extra mounted hits), or **Infinite Until Release** (press B / Space / C / Esc, or stop striking for 6s to release safely).
- **Prolonged Blade Fights & Disarm Control** — Optional toggles to suppress instant early-fight knife executions (`ADF_EXECUTION_KILL`) and automatic unarmed-vs-weapon disarms (`ADF_DISARM`).
- **Fair Fistfights & Tougher Brawlers** — Optional anti-flee / hand-to-hand escalation lock, built-in tougher brawler AI profiles (Aggressive, Bouncer, Gym Bro, Boss Fighter), opponent melee damage multiplier, Second Wind KO wake-ups, longer knockdowns, groggy hurt stance, and stamina control.
- **Training / Sparring & Style Modes** — Sparring damage compensation, Boxing-Only / Kicks-Only / Standing Sparring rules, and live Opponent Fighting Style copy/reset buttons.

## Configuration

All settings are live-editable inside **PengVIn Mod Settings** and stay bidirectionally synchronized with `brutal_combat.ini` in the mod's data folder.

## Building

```bash
cargo build --release
```

Outputs `target/release/libbrutal_combat.so`. Pair with `mod.toml` inside a `brutal-combat/` folder under your PengVIn mods directory.
