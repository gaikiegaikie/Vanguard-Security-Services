# Vanguard Security Services (VSS)

**V1.0 by Gaikie** · [Download the mod](https://github.com/gaikiegaikie/Vanguard-Security-Services/releases/download/V1.0/Vanguard-Security-Services-V1.0.zip)

Hire up to eight bodyguards from the VSS app on your in-game phone. Choose a security tier and team size, then use the command wheel to give orders to the squad or an individual guard.

## Installation

VSS is for single-player on the Windows VODKA runner with GTA VI Xbox Series build 1.0.2.1. It requires [VISE](https://github.com/letilav0/VISE/releases/tag/v0.9.7) with the overlay enabled and the [ViceHook compatibility DLL](https://github.com/letilav0/VISE/blob/v0.9.7/docs/compat-layer.md).

1. Close the game and extract **Vanguard-Security-Services-V1.0.zip**.
2. Copy the extracted **plugins** folder into the VODKA folder that contains `vise_core.dll`. If Windows asks to merge the folders, choose **Yes**.
3. Launch the game, load a save and open the **VSS** shield on your phone.

## Hiring and prices

VSS charges your BuckMe balance. Each contract lasts seven in-game days by default. You can dismiss a guard and recall them for free while they are alive and their contract is active.

| Tier | Per guard | Weapon | Health | Armor |
| --- | ---: | --- | ---: | ---: |
| Standard | $3,500 | K17 pistol | 400 | 0 |
| Tactical | $6,000 | VF5 SMG | 550 | 150 |
| Elite | $10,000 | Duke 556 rifle | 700 | 300 |

To change prices, edit `[Prices]` in `plugins/EliteSecurity/Security.ini` before launching the game. Enter whole dollars without commas.

## Squad controls

Close the phone and hold the wheel button. Choose an order and release the button to issue it.

| Action | Xbox controller | Keyboard |
| --- | --- | --- |
| Open the command wheel | Hold D-pad Left | Hold Z |
| Select an order | Right stick | Number keys 1–9 or 0 |
| Change recipient | X | C |
| Cancel | B | Backspace |
| Revive a nearby guard | Hold Y | Hold E |

Use **Follow** or **Spread Follow** to set spacing, **Spread Cover** to seek cover, and **Hold Position** to stay put. **Regroup** calls the squad together. **Autonomous** lets guards react to threats on their own.

**Escort** toggles vehicle support. **Armed** and **Hide Weapons** control whether guards carry weapons openly outside combat. **Revive Ally** asks a nearby teammate to help a downed guard when safe.

## Support

<a href="https://ko-fi.com/gkmultimedia"><img src="art/support-me.svg" alt="Support me on Ko-fi" align="middle"></a>&nbsp;&nbsp; <strong>I take custom mod commissions.</strong>

## Source and licensing

The release ZIP includes the source code. To build the plugins, install Rust and run `build.cmd` from the Visual Studio 2022 x64 Native Tools Command Prompt.

VSS is based on Persistent Bodyguard and includes work adapted from [Kerosene](https://github.com/ACDevkit/Kerosene). See [LICENSE](LICENSE), [NOTICE.txt](NOTICE.txt), [UPSTREAM.md](UPSTREAM.md) and the [VISE header license](bridge/LICENSE).
