# Changelog

## V1.0 R4 recovery update

- The startup banner identifies the edition and revision. The session log identifies security-recovery-4.
- Keep the downed pose separate from critical engine health. Allow the scenario to exit normally before forcing a reset. Retry a sustained return to lying down once during the movement check.
- Log health changes and the knockdown threshold. Revive health, damage, bleed time and contract limits remain configurable as before.

## Vanguard Security Services V1.0 by Gaikie (security roster and movement update)

- Use six private-security models and two dedicated guard models. Remap corporate and hotel contracts on load. Reject duplicate model selections and retry duplicate appearances when supported.
- Watch for walking, running or sprinting after orders resume. Log the result without overriding hold or cover orders.

## Vanguard Security Services V1.0 by Gaikie (revive and input update)

- Open the service app through the smartphone. The old menu key is ignored, including existing INI overrides.
- Removed the inherited vehicle and driver command prompts and passenger-entry override. Vehicle occupants are excluded from mark and takedown actions.
- The VSS Command Wheel and automatic convoy remain available.
- Keep downed guards stationary on foot. Release the patient and clear the game injury state after player or teammate aid. Check posture before resuming orders.
- Keep the same patient selected during manual aid and allow small animation movements and brief input gaps.


## Vanguard Security Services V1.0 by Gaikie

- Standard costs $3,500 per guard, Tactical costs $6,000 and Elite costs $10,000. A full team costs $28,000, $48,000 or $80,000 respectively. The hire screen shows the per-guard rate and the total.
- Edit Standard, Tactical and Elite under [Prices] in plugins/EliteSecurity/Security.ini using whole dollars without commas. Restart the game after editing. Legacy model prices are ignored. Existing contracts and eligible free recalls are unchanged.
- Removed the testing menu, credit function, manual knockdown and contract reset. Old testing settings have no effect.

## Vanguard Security Services 0.4.1

- Removed forced clothing and all wardrobe requests from hiring, recall and replacement. Each guard uses the game's default outfit for the selected model. No clothing settings are needed.
- During a gunfight, mobile guards look for nearby positions with an obstacle between them and their target. Guards reserve separate destinations, prefer cover and spread out if crowded in the open. A short movement timeout lets them resume fighting when navigation fails.
- Movement is staggered to leave teammates free to return fire. Follow and Spread give guards room to seek cover while you remain nearby. A fresh movement order still takes priority. Hold position, melee, vehicle boarding and medical duties are excluded from automatic cover searches.
- The 10-section wheel and both carry commands are unchanged. Update both ASIs together for bridge channel 8.

## Vanguard Security Services 0.4.0

- Forced suits on new hires, recalls and newly spawned replacements. Six models use a fitted black jacket, slim pressed black trousers, a white shirt and black Oxfords. Two use a black blazer, black suit trousers, a white blouse and black court shoes. Each piece goes onto the existing model. Heads, hair and accessories remain game-controlled. There is no forced tie.
- The bridge checks the game version and clothing routines, waits for streaming and asks the game to equip each piece before dispatch. If any request fails, VSS cancels staging before billing. VSS suit fitting result 2 means all four commands were accepted. It cannot confirm visual fit. Negative codes indicate mismatched build (-1), invalid guard (-2), timeout (-4), wardrobe fault (-7), key (-10 to -13), stream (-20 to -23) or equip (-30 to -33). In each range the order is shirt, trousers, shoes, jacket.
- The VSS Command Wheel has ten sectors. Armed and Hide Weapons apply to the selected callsign or all guards. Carry defaults to hidden on a fresh game session. An all-guards order sets the session default for arriving guards. Individual overrides last until that guard leaves duty. On foot, guards draw their tier weapon in Armed mode. Hide Weapons permits defensive fire and holsters after combat. Both modes keep fistfights unarmed.
- Both plugins must be updated together to use channel 7. Replace the wheel images and sizes.txt. No new INI settings are required.

## Vanguard Security Services 0.3.10

- During a fistfight, automatic spacing stops pulling guards away from their opponents. Explicit movement orders still take priority.
- The guards can recognize an unarmed player initiating a close melee fight against a specific opponent. Directed gun threats still take priority.
- Mobile guards on foot close the gap before trying to fight unarmed. Melee targets expire after four seconds without renewed evidence or at 12 m from the player.
- For testing, use Spread follow, start a close unarmed fight and check EliteSecurity.log for punched=true, VSS melee approach and VSS melee task issued. A task entry confirms an order, not a landed hit.

## Vanguard Security Services 0.3.9

- Removed Lead. Each hire draws from unused models in random order. The price stays tied to that selection through checkout. Former Venue A and B contracts move to Corporate A and B, keeping callsigns and contract dates. Old price keys remain supported.
- Follow and Spread out & follow interrupt combat on foot to reach formation, then re-engage. If navigation stalls for five seconds guards get a chance to fight before trying again.
- Autonomous favors nearby threats with a clear shot, permits cover, and regroups beyond 15 m (10 m while sprinting). Guards resume fighting inside 8 m. Other orders keep their own spacing.
- Guards reassess an assigned gun threat after four seconds without observed fire, even when the engine still reports combat. A clear shot influences target selection. Cover and firing remain under game AI control.
- EliteSecurity.log records model checks, combat regroup, combat retry and observed firing after a pause. Wheel bindings are unchanged.

## Vanguard Security Services 0.3.8

- Use a 38 m pickup target with a 60 m maximum starting distance from the player for both SUV units. Respect settings from 25 to 50 metres and adapt legacy values.
- Check elevation, road continuity, spacing and nearby pedestrian access. Prefer a local foot approach when there is no suitable road.
- Add local pickup and reroute diagnostics. Allow one nearby vehicle recovery for a stalled or diverted pickup.

## Vanguard Security Services 0.3.7

- Keep the current log and up to five previous sessions. Log build version, aid distances, helper and patient, interruptions, stand task, squad orders, seat assignments and checkout results.
- Limit AI response distance to 10 m, with a 15 m radius around the player for the casualty. Require helpers to stay within reach through completion.
- Prefer the closest eligible helper and casualty pair. Keep the 0.3.6 post-revive stand sequence and VSS Command Wheel.

## Vanguard Security Services 0.3.6

- Added the eight-direction VSS Command Wheel with controller and keyboard bindings, callsign selection, cancel and one-time medical assistance.
- Added a post-revive stand task, timed pose cleanup and a delay before resuming orders for both types of revive.
- Detect armed threats directed at the team before damage. Use unarmed combat against fist attacks. Correct the guard faction and interrupt attacks on either protagonist.
- Reserve both front seats. Check passenger capacity, occupancy and speed. Remove driver eviction, uncontrolled group boarding and the forced passenger exit teleport.
- Use bridge protocol 6 to keep the wheel inactive while the phone is open. Update both ASIs and the UI folder together.

## Vanguard Security Services 0.3.5

- Wait for a fresh bridge tick after staging, then recheck funds and submit one debit. Keep a separate timeout for unanswered requests.
- Block test credits during checkout. Added delayed eight-guard checkout and unavailable bridge tests.

## Vanguard Security Services 0.3.4

- Accept one point of health readback variance on deployment. Keep validation before payment.
- Prefer nearby, isolated guard creation points before boarding the distant vehicles. Allow one retry at another location when creation fails.
- Renew VSS overlay ownership after phone grid resets, filter duplicate launch events and request phone and frontend input suppression during model loading and for three ticks after closing.
- Show a hire reminder when issuing orders to an empty roster.

## Vanguard Security Services 0.3.3

- Added team and individual orders, escort vehicles, regroup and automatic recovery.
- Added downed guards, player and ally aid, saved revive counts and a knockdown test.
- Reworked armor, HUD opacity, weapon requests, suppressor options and squad retaliation.
- Reorganized phone and standalone controls. Update both plugins together for bridge protocol 5.
- Existing contracts receive their full tier armor once on import. Back up the roster before upgrading.

## Vanguard Security Services 0.3.2

- Removed guard focus overlays and disabled social actions on active and incoming guards. Suppress vehicle prompts and the marked-target shortcut during guard focus.
- Moved Godmode and FriendlyFire to Security.ini, both off by default. Ignore legacy options.txt.
- Replaced temporary invincibility while aiming with a firearm trigger check. Guards remain vulnerable to fire, explosions and enemy shots.

## Vanguard Security Services 0.3.1

- Added Reset Contracts with a five-second confirmation on both keyboard and Xbox controllers. TestReset controls its visibility separately from TestCredit.

## Vanguard Security Services 0.3.0

- Added VSS branding, a gold shield and banner, and guard orders within the phone menu.
- Limited hires to private and penthouse security. Added tier-based weapons, health, armor and roster conversion.
- Removed the roadside hiring requirement and 90-second cancellation. Added foot approaches for blocked routes.
- Added delayed on-duty recovery and 24-hour medical leave for dismissed guards.

## Elite Security 0.2.0

- Added a shield app and phone overlay, team hiring, SUV dispatch, individual callsigns and two columns of health bars.
- Replaced stationary posts and proactive combat with road arrivals and defensive targeting.
- Added an optional one-dollar BuckMe test action and updated the shared protocol. Replace both plugins together.

# Upstream Persistent Bodyguard

## v1.2.0

- Everything new uses the game's own UI: its aim-menu lines, its list menu (the one a fridge opens) and its "Press"
  prompts.
- LOADOUT: lock on to a guard and press F (a line of the game's menu) to pick that guard's weapons: Default (the menu's
  weapon), one of the game's four weapon sets, or any weapon by class. Each guard keeps its own, saved across loads.
- Car orders: aim at a car with guards along for ORDERS.
  - STEAL IT: a guard pulls the driver out (or gets into a parked car the game's way) and brings the car to you if you
    are far, then opens the door for you.
  - DRIVE ME TO THE WAYPOINT: a guard takes the wheel, you get in as a passenger, and it drives you there carefully.
    While it drives, the DRIVER prompt gives FASTER, SLOWER, STOP / GO ON and NEW WAYPOINT.
  - FOLLOW ME IN THIS CAR: one guard drives that car after you, on foot or driving; the rest stay with you. GET OUT
    (GET OFF on a bike) on its driver or the car ends it.
  - On someone sitting in a car, ORDERS and TAKEDOWN are their lines of the game's menu.
- A small blue dot on the map and minimap for each guard.
- MARK and TAKEDOWN on bartenders and shop staff are added to their own menu lines instead of drawn above them.
- POST (C) is a game line on a posted guard you sent off.
- Fixed: Lucia and the guards could still fight each other; any such fight is now stopped at once.
- Fixed: guards no longer get MARK or TAKEDOWN lines.

## v1.1.2

- Friendly fire off now really protects your guards from you: a guard your aim is on (aim assist too) can't be hurt
  while you aim at it, and for a moment after.
- MARK only shows when you have bodyguards, and never on Jason or Lucia when they're with you as a companion (they
  were only recognised by their usual model before).
- On a guard you greeted, the game's GOODBYE line reads STAY / FOLLOW too (looked up by its likely names; if the game
  names it differently, GOODBYE stays as it is).

## v1.1.1

- MARK and TAKEDOWN stay lines of the game's own menu while you hold a weapon (v1.1.0 drew them on the overlay then).

## v1.1.0

- Guard orders use the game's own aim menu: locked on to a guard, GREET and TAUNT read STAY / FOLLOW and
  HOLSTER / ARM.
- MARK and TAKEDOWN: mark people (pink map marker), then send your guards after one or all of them. On most people
  they are lines of the game's own menu (F and C); on shop staff and bartenders they sit above their own lines.
- New menu rows: any weapon for your guards, godmode, and friendly fire (saved in `options.txt`).
- 32 guard models, up from 8, among them police, gangs, bikers, mafia and cartel.
- Guards walk to your car and get in instead of appearing in their seats. When your car is full or they fall far
  behind, they get a car like yours and drive after you.
- Lucia and Jason are always allies: guards never attack them.
- Protected people (shop staff and the like) can be taken down, and takedown targets no longer stay alive wounded.
- Clearer messages ("Guard staying here", "Marked. Targets: 2").
- Needs ViceHook 0.10 or newer.

## v1.0.2

- Open source under the GPL-3.0: the full source is in this repository (see README, "Build from source").
- The menu opens with F3 by default (F6 clashed with Menyoo). An existing `PersistentBodyguards.ini` keeps its key.
- Every bodyguard fights now: before, each attacker got one guard and the others stood still.
- A posted guard you tell to stay somewhere else stays there; it no longer disappears and comes back on its post.

## v1.0.1

- The order prompts (Stay/Follow, Holster/Arm, Back to post) now line up with the game's own GREET and TAUNT at any
  window size or screen shape. They were off by about 26 px in fullscreen 16:9.

## v1.0.0

- First release.
