# Launchers: how OTX.GNG finds and starts games

OTX.GNG reads launcher data and never writes it. Each launcher has its own reader in
`crates/otx-games` (`lib.rs` for Steam, Epic and Riot; `launchers.rs` for the rest). A reader
that fails returns no games for its own launcher only, and its parser is tested with synthetic
files in `crates/otx-games/tests/fixtures` (none copied from a real PC).

**Play** starts a game through its launcher's own mechanism. Launcher games are never started by
their program file, because the launcher and its anti-cheat expect to start them. Only games you
add by hand start their program directly. The commands are built during the scan from the
launcher's own ids; the UI can only ask "play game X" (`game_launch` in
`apps/desktop/src-tauri/src/games.rs`, which checks each command again against an allow-list).

"Verified" below means the format or command is confirmed by the vendor's documentation or by
reading it on a real installation. "Community" means it comes from maintained open-source
launchers (mostly [Playnite](https://github.com/JosefNemec/PlayniteExtensions)) and has not been
confirmed by the vendor. Those are marked **Experimental** in the release notes until a manual
check (L1–L3 in `docs/v0.3/MANUAL_CHECKS.md`) passes on a real install.

| Launcher | Where installed games are read | How Play starts a game | Status and source |
|---|---|---|---|
| Steam | `HKCU\Software\Valve\Steam\SteamPath` → `steamapps\libraryfolders.vdf` → `appmanifest_<id>.acf` | `steam://rungameid/<appid>` | Verified: [Valve, Steam browser protocol](https://developer.valvesoftware.com/wiki/Steam_browser_protocol) |
| Epic Games | `%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests\*.item` (JSON) | `com.epicgames.launcher://apps/<namespace>%3A<item>%3A<app>?action=launch&silent=true` | Community; the URI is what Epic's own desktop shortcuts contain (v0.2.0) |
| Riot | `%ProgramData%\Riot Games\Metadata\<product>.live\*.product_settings.yaml`, client from `RiotClientInstalls.json` | `RiotClientServices.exe --launch-product=<key> --launch-patchline=live` | Community; same arguments as Riot's own desktop shortcuts (v0.2.0) |
| GOG Galaxy | "Apps & features" records named `<gameId>_is1` published by `GOG.com`; `goggame-<id>.info` in the game folder for the program; Galaxy from `HKLM\SOFTWARE\(WOW6432Node\)GOG.com\GalaxyClient\paths` → `client` | `GalaxyClient.exe /launchViaAutostart /gameId=<id> /command=runGame /path="<folder>"` | Community: [Playnite GogLibrary](https://github.com/JosefNemec/PlayniteExtensions/tree/master/source/Libraries/GogLibrary), [GOG forum](https://www.gog.com/forum/general/running_a_game_to_track_playtime_via_the_command_line) |
| EA app | "Apps & features" records published by Electronic Arts | Not available: EA documents no launch command. Play says "Start it from the EA app". | Held back |
| Ubisoft Connect | `HKLM\SOFTWARE\(WOW6432Node\)Ubisoft\Launcher\Installs\<id>` → `InstallDir` | `uplay://launch/<id>` | Community: [Playnite UplayLibrary](https://github.com/JosefNemec/PlayniteExtensions/tree/master/source/Libraries/UplayLibrary) |
| Battle.net | "Apps & features" records whose uninstall command has `--uid=<uid>`; client from the record with `--uid=battle.net` | `Battle.net.exe --exec="launch <product code>"` for known products (table in `launchers.rs`); others: "Start it from Battle.net" | Community: [Playnite BattleNetLibrary](https://github.com/JosefNemec/PlayniteExtensions/tree/master/source/Libraries/BattleNetLibrary). Blizzard has changed launch handling before, so this is Experimental |
| Xbox / Microsoft Store | `<drive>:\XboxGames\<game>\Content\MicrosoftGame.config` (`Identity`, `Executable`, `ShellVisuals`); package family name from `PackageFamilyNameFromId` | `explorer.exe shell:AppsFolder\<PackageFamilyName>!<Executable Id>` | Verified: [MicrosoftGame.config schema](https://learn.microsoft.com/en-us/gaming/gdk/docs/reference/system/microsoftgameconfig/microsoftgameconfig-schema), [PackageFamilyNameFromId](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-packagefamilynamefromid), [Find the AUMID of an installed app](https://learn.microsoft.com/en-us/windows/configuration/store/find-aumid). Read on this PC: the family name matches `Get-AppxPackage` |
| Rockstar Games Launcher | "Apps & features" records whose uninstall command ends with `-uninstall=<titleId>` (known titles only); client from the "Rockstar Games Launcher" record | `Launcher.exe -launchTitleInFolder "<folder>"` | Community: [Playnite RockstarLibrary](https://github.com/JosefNemec/PlayniteExtensions/tree/master/source/Libraries/RockstarLibrary) |
| Amazon Games | `%LOCALAPPDATA%\Amazon Games\Data\Games\Sql\GameInstallInfo.sqlite`, table `DbSet` (`Id`, `ProductTitle`, `InstallDirectory`, `Installed = 1`), opened read-only | `amazon-games://play/<Id>` | Community: [Playnite AmazonGamesLibrary](https://github.com/JosefNemec/PlayniteExtensions/tree/master/source/Libraries/AmazonGamesLibrary) |
| itch.io | `%APPDATA%\itch\db\butler.db` (`caves` → `install_locations`, `games`), opened read-only | Not available: the itch app launches through its own background service. Play says "Start it from the itch app". | Experimental: table names follow [butler's models](https://github.com/itchio/butler/tree/master/database/models); a schema change makes the reader return nothing |
| Added by hand | `%LOCALAPPDATA%\OTX.GNG\manual-games.json` (your list) | The program file itself, in its own folder | Programs in the Windows folder and protected or anti-cheat programs are refused |

## Game art

Only pictures your launchers already keep on this PC are shown, read-only, at most 4 MB:

- **Steam:** named files in `appcache\librarycache` (`<appid>_library_600x900.jpg`, `<appid>_header.jpg`, or `library_600x900.jpg`, `library_capsule.jpg` or `header.jpg` in the app's folder). Newer Steam versions also keep hash-named files there, which aren't used.
- **Xbox / Microsoft Store:** the logo named in the game's `MicrosoftGame.config` (`Square480x480Logo`, else `Square150x150Logo`).

Every other game gets a generated placeholder: a gradient in the game's colour and its initials.
Downloading art from the internet isn't offered in v0.3.0 (privacy; see D-v3-18).

## Anti-cheat badge

From `data/games.json` → `data/anticheat.json` by program name, then by the anti-cheat's own
folder inside the game folder (`EasyAntiCheat`, `EasyAntiCheat_EOS`, `BattlEye`; folder names only,
nothing is opened).
