# Vanguard Security Services (VSS) V1.0 | Windows single-player

**VSS by Gaikie**

<a href="https://ko-fi.com/gkmultimedia"><img src="art/support-me.svg" alt="Support me on Ko-fi" align="middle"></a>&nbsp;&nbsp; <strong>I take custom mod commissions.</strong>

Hire up to eight guards through your in-game smartphone. Manage seven-day contracts, command your team and coordinate SUV escorts.

## Update manually

1. Close the game. Back up your save and the existing plugins/EliteSecurity folder. Keep **EliteSecurity.ini** for key bindings and **contracts-v1.txt** for existing contracts. Old guard posts are ignored.
2. This build targets the Windows runner for GTA VI Xbox Series build 1.0.2.1 with [VISE v0.9.7](https://github.com/letilav0/VISE/releases/tag/v0.9.7), the VISE overlay enabled and its [ViceHook compatibility DLL](https://github.com/letilav0/VISE/blob/v0.9.7/docs/compat-layer.md). The loader is separate.
3. Merge the release's **plugins** folder into the VODKA folder containing vise_core.dll. Replace **plugins/ElitePhone.asi**, **plugins/EliteSecurity.asi** and **plugins/EliteSecurity/Security.ini** together. Include the updated UI folder with vss.png and sizes.txt, and the sounds. Keep the original file and folder names for compatibility. Do not nest plugins inside plugins. Keep the source ZIP outside plugins.
4. With a save loaded, open the smartphone and select the gold shield marked **VSS**. Try closing and reopening the phone if its home screen was already open. Contacts also supports selecting or calling Vanguard Security Services. Only the phone opens the service app. Focusing on vehicles or occupants no longer offers guard orders.
5. If you see **VISE bridge offline**, check vise.log and EliteSecurity.log for both plugins in the same runner. If the bank service is unavailable the mod blocks paid hires. Restart the game after edits. Do not hot reload during transactions.

## Vanguard Security Services V1.0

- Standard costs $3,500 per guard, Tactical costs $6,000 and Elite costs $10,000. A full team costs $28,000, $48,000 or $80,000 respectively. The hire screen shows the per-guard rate and the total.
- Edit Standard, Tactical and Elite under [Prices] in plugins/EliteSecurity/Security.ini using whole dollars without commas. Restart the game after editing. Legacy model prices are ignored. Existing contracts and eligible free recalls are unchanged.
- Removed the testing menu, credit function, manual knockdown and contract reset. Old testing settings have no effect.

## Session logs and revive checks

The mod writes plugins/EliteSecurity.log when the script starts. It rotates previous sessions to EliteSecurity.1.log through EliteSecurity.5.log, newest first. A locked archive can cause the next session to append instead. Look for the VSS session started line and version V1.0. If opening the log fails, check vise.log for a folder permission error.

To investigate a revive, search for the callsign and the VSS casualty entry. Match the patient ID across aid approach, aid started, aid completed, post-revive stand and post-revive orders resumed. The patient position log records anchor and release. Post-revive logs report lying, writhing, ragdoll and get-up checks. VSS retries recovery if the guard remains down. These entries describe tasks and game state reported to VSS. They cannot prove what animation rendered on screen. Other entries cover phone launches, hires and BuckMe results, vehicle seating and recovery, threat detection and VSS Command Wheel orders.

Only guards within 10 m of the casualty can approach for aid. The casualty must be within 15 m of the player for AI assistance. A teammate must stay within 1.2 m of the casualty during treatment, and the player must start within 1.5 m. Once manual aid starts, VSS allows up to 1.85 m for animation movement and tolerates input gaps under 160 ms. Moving out of reach interrupts the revive. When several guards are down, automatic aid selects the closest eligible pair. Revive Ally prioritizes the nearest downed guard to the player.

## VSS Command Wheel

**Update from earlier releases** With the game closed replace both ASIs as a pair and merge the entire plugins/EliteSecurity/ui folder, including sizes.txt and wheel0.png through wheel10.png. The phone and guard plugins now use channel version 8. You can keep your Security.ini and add the optional [CommandWheel] section from this release. Default shortcuts work without it. Keep EliteSecurity.ini, vss-preferences.ini and contracts-v1.txt.

With a contract on the roster, close the phone and return to gameplay. Hold D-pad Left for 400 milliseconds. Aim the right stick at a section, then release D-pad Left to confirm. X cycles through available callsigns and All guards. B cancels. Centering the stick keeps your last highlight. If nothing is highlighted, releasing cancels. Short taps do not send orders. RB remains the game's Weapons and Items control.

On keyboard hold Z. Use the arrows for the original eight commands or number keys 1 to 9 and 0 for all ten. C changes the recipient, Backspace cancels and releasing Z sends the order. Edit WheelButton, WheelHoldMs and WheelKey in Security.ini to change the defaults.

| Direction | Key | Command | Effect |
|---|---|---|---|
| Up | 1 | Follow | Close formation |
| Up right | 2 | Spread follow | Follow with more spacing |
| Right | 3 | Spread cover | Seek spaced cover and hold |
| 5 o’clock | 4 | Hold position | Stay at current position |
| Down | 5 | Regroup | Request squad recovery |
| 7 o’clock | 6 | Autonomous | Use cover, prioritize nearby threats and regroup |
| Left | 7 | Escort | Toggle automatic vehicle escort for the squad |
| Up left | 8 | Revive ally | Ask an available guard to help the nearest casualty when safe, including when Auto revive is off |
| 4 o’clock | 9 | Armed | Carry tier weapon openly on foot |
| 8 o’clock | 0 | Hide Weapons | Holster outside armed combat |

Regroup, Escort and Revive ally are squad actions. The other seven commands use the highlighted recipient. The wheel is a VSS overlay. It does not pause the world. The controller and keyboard may still trigger game actions on some runner configurations.

## Before loading an existing roster

The first time VSS saves an older roster, it keeps the contracts, active status, remaining time and callsigns. Each guard receives a distinct security model. The new roster format adds revive use and time left to bleed out. Importing a pre-0.3.3 contract restores its tier armor once, including armor lost to real damage. Restore your backup before downgrading.

The default **LegacyTier=1** converts existing contracts to Standard. For an existing eight-guard test team, you can set **LegacyTier=3** in Security.ini before the first launch to try Elite without another charge. Use 2 for Tactical. This setting only applies to old rows missing a tier. New contracts use the tier selected in the menu. Dismissing all and selecting Recall all gives an existing team a new dispatch without a charge.

## Menu and contracts

| Action | Xbox 360 | Keyboard defaults |
| --- | --- | --- |
| Move between rows | D-pad Up / Down | Up / Down |
| Change size, tier or selected contract | D-pad Left / Right | Left / Right |
| Confirm | A | Enter |
| Close | B | Backspace |

Release the phone launch button before selecting a row. D-pad Left opens the separate command wheel in gameplay. The phone menu is a fitted overlay on the phone screen. If it drifts, adjust PhoneCenterX, PhoneCenterY, PhoneWidth, PhoneHeight and PhoneSlant in Security.ini.

## Dispatch and tiers

**Hire** charges the displayed BuckMe total once the team has been staged. Only BuckMe is charged. Edit whole-dollar rates under [Prices]. The team is selected randomly without repeating a contracted model. The mod excludes casual, gang, bouncer, military and story characters from the selection. The game chooses the clothes for each model.

| Tier | Primary weapon | Max health | Starting armor |
| --- | --- | ---: | ---: |
| Standard | Klose K17 pistol | 400 | 0 |
| Tactical | Vom Feuer VF5 SMG | 550 | 150 |
| Elite | Duke 556 rifle | 700 | 300 |

Change Tier before hiring. This sets the new team's equipment and health. Existing guards keep their tiers on recall. The roster shows each selected guard's callsign and tier. The blue line below the health bar shows armor.

- One to four guards use one SUV. Five to eight use two. Drivers are part of the team. Gold V markers track the incoming vehicles where supported, with standard markers as a fallback.
- Call from off the road. VSS looks for a pickup road within 38 metres, ranks starting points 21 to 60 metres from you, and favors a short approach with nearby pedestrian access. Both SUVs use the same limits and keep at least 12 metres between selected start points. Height and midpoint checks reduce elevated or disconnected approaches. The game can still choose a highway at street level or a longer driving route.
- When no local vehicle approach passes the checks, VSS tries a pedestrian approach 14 to 45 metres away. Staging can fail without a charge when no suitable location exists. Vehicle recovery allows one local retry for a stalled SUV or a large detour. An obstructed pedestrian approach can use foot recovery after 35 seconds where safe.

## Field controls

1. Hire eight Elite guards from a fresh roster. Check both vehicles, eight distinct callsigns and eight blue armor meters. Elite starts with 300 armor even on models without visible vests. Armor absorbs hits before health. The game chooses clothing and faces. The security models can vary in appearance.
2. Open **HUD settings** and cycle opacity from 100% to Off. The revive prompt remains available. Changes to HUD, medical, escort, recovery and equipment settings are stored in vss-preferences.ini.
3. In **Squad commands**, select All guards or one callsign. Try Follow, Spread out & follow, Spread out & cover, Hold position and Autonomous. Cover depends on game navigation. Autonomous tightens formation at speed and allows more freedom to engage nearby threats. Regroup requests immediate repositioning of eligible guards on foot or recovery of escort vehicles while driving.
4. In **Vehicle escort**, enable Automatic escort and Ride with player. Try a full car and another with two open passenger seats. Guards check the two rear seats when you stop. Up to two four-seat Grangers carry overflow, reusing dispatch vehicles when available. Select Close, Normal or Far. Wait for boarding before speeding off. Exit and check dismounts. SUV color is game-selected.
5. **Automatic recovery** defaults to a 10-second delay for separation beyond 50 m on foot or 150 m by vehicle. Stuck guards and tipped SUVs can also qualify. Recovery looks for clear points, preferring off-camera locations. Orders to hold, active combat and unsafe ground can delay or prevent recovery.
6. Use **Equipment > Suppressors** to request compatible muzzle parts or stock replacements on tier weapons. The VISE item queue cannot confirm that the game actually attached them. Check the muzzle and sound on each tier.
7. Verify that an ordinary nearby armed NPC does not trigger the squad. Test directed gun threats, guard hits, fistfights and player-initiated fire separately.
8. To revive a downed guard stand within 1.5 metres and hold Y or E for five seconds. With Auto revive enabled a nearby teammate can assist once combat clears.

A guard has 60 seconds to receive help, returns with 30% health and no armor, and gets two revives per contract. Bleeding out or another lethal hit after both revives ends the contract. Downed guards cannot be dismissed. VSS uses a hidden 120-point reserve for knockdowns. An instant engine kill can bypass it. The helper kneels and the casualty uses a prone scenario where available. There is no paired lift animation. Adjust [Field] in Security.ini to change the defaults.

## Guard focus and damage

VSS has no focus commands on guards, including those arriving by SUV. Use **Squad commands** in the app. VSS requests that the game disable Greet, Taunt and other social actions on each guard. It also hides vehicle prompts during guard focus. On vehicles themselves, **Orders** and **Driver** are still available. Ordinary NPCs retain their own interactions. 

The following settings belong in **plugins/EliteSecurity/Security.ini**. Both default to zero, including when missing. Restart after editing. The old options.txt is ignored.

```ini
[Combat]
Godmode=0
FriendlyFire=0
```

- **Godmode=1** makes hired guards invincible, including against fire and explosions.
- **FriendlyFire=0** blocks firing a gun while the game detects a guard under your aim, lock or crosshair. Grenades, Molotovs, launchers and enemy shots can still hurt guards. The trigger check cannot intercept bullets already fired, ricochets or stray pellets. **FriendlyFire=1** permits direct shots and allows guards to hurt you.

For a live check, focus on one guard near an SUV with the left trigger, then try right mouse. Check that no social or car prompts appear. Switch focus to a civilian, then the vehicle, to check their usual interactions. Try a pistol and a throwable separately. Game-generated prompts and damage behavior require verification in the runner.

## Recovery and contracts

- **On duty** a living guard who has arrived recovers 1 HP per second after 15 seconds without combat or damage, up to 75% of tier health. New damage, including armor loss, resets the delay. No healing for downed guards. Change HPPerSecond, DelaySeconds and CapPercent under [Recovery]. A rate of 0 disables on-duty regeneration.
- **Off duty** injured guards return to full health after 24 uninterrupted in-game hours. The selected contract shows the remaining medical time. Early recall is free and keeps current HP. A later dismissal restarts the 24-hour countdown. Armor is saved separately and never regenerates.
- Dismiss or recall individual guards or the whole team. All eight slots include off-duty guards. Sleep advances both the medical and contract clocks. The seven-day term continues during treatment. Death or expiry ends a contract. No automatic renewal. Days accepts 1 through 365 for new hires.
- Active guards have callsigns and health bars in two columns above the minimap. Increase BottomPercent to raise them or LeftPercent to move them right. HealthBars=0 hides the bars.

## Save behavior and test limits

The roster in contracts-v1.txt is shared across saves and characters using this installation. Sleep advances the deadline. Loading another save can change time remaining without rolling back the roster. Keep a matching backup of the mod data with each save. To uninstall, close the game, remove both Elite plugins and keep the data folder as a backup.

Unit tests and a simulated VISE host cover input, pricing, contracts, team plans, retaliation checks, phone events and BuckMe transactions. No live game test was performed. Check the phone position, shield icons, controller routing, SUV pathfinding, character appearance, HUD clearance, combat behavior and actual balance changes in the runner.

## Build and licensing

In an x64 Native Tools Command Prompt for VS 2022 with Rust installed, run build.cmd, cargo test --locked --release and test-bridge.cmd. Copy only target/release/EliteSecurity.asi and target/release/ElitePhone.asi into plugins. Copy data/PersistentBodyguards as plugins/EliteSecurity. Never install target/mock. The mock is built for tests only.

The Rust changes are in src/service.rs, src/mods/contracts.rs, src/mods/dispatch.rs, src/mods/recovery.rs, src/menu_input.rs, src/security_ui.rs and the existing guard, menu, key and drawing modules. bridge/security.cpp implements the VISE plugin. The game calendar uses the [VISE 1.0.2.1 clock reference](https://github.com/letilav0/VISE/blob/v0.9.7/docs/re-deep/weather-time-water-1.0.2.1.md). The phone and BuckMe transactions use the [game UI API](https://github.com/letilav0/VISE/blob/v0.9.7/core/include/vise/game_ui.hpp) and the [cash API](https://github.com/letilav0/VISE/blob/v0.9.7/core/include/vise/cash.hpp).

Model IDs were derived from [Kerosene model names](https://github.com/ACDevkit/Kerosene/blob/main/src/models_default.inc) and its [modelKey implementation](https://github.com/ACDevkit/Kerosene/blob/main/src/util.cpp). Armor and injury reserve use a shared health pool managed in src/mods/contracts.rs. The VSS banner was generated for this project.

Modified edition dated 2026-12-23. Distributed under GPL-3.0-only with corresponding source. See LICENSE, NOTICE.txt and UPSTREAM.md for original attribution and licenses. The included VISE headers from v0.9.7 are MIT-licensed by letilav0, see bridge/LICENSE.

## V1.0 security roster and revive checks

The build marker in EliteSecurity.log is security-recovery-4. On the next load, existing corporate and hotel contracts switch to dedicated security models. No contract reset is needed. Each slot uses a different model. VSS retries duplicate appearances when the game reports a usable appearance ID. The game selects faces and clothing, and its appearance ID covers more than the face.

After a revive, give a Follow order and walk away on foot. Search the log for VSS post-revive movement and the callsign. A confirmed=true entry requires at least 0.6 m of horizontal movement across three or more consecutive walking, running or sprinting samples. A confirmed=false entry means that movement was unverified within 25 seconds. A guard who stays in cover, holds position or boards a vehicle can also produce that result.
