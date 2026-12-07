/** Sample startup items for the browser preview (Step 8.4). Nothing on the PC is read. */
import type { StartupItem } from "./generated/StartupItem";

const item = (x: Partial<StartupItem> & Pick<StartupItem, "location" | "name" | "control">): StartupItem => ({
  display: x.name,
  command: "",
  exe: null,
  enabled: true,
  signer: null,
  delayed: null,
  ...x,
});

export function mockStartupItems(): StartupItem[] {
  return [
    item({ location: "runUser", name: "Discord", control: "approved", command: String.raw`"C:\Users\You\AppData\Local\Discord\Update.exe" --processStart Discord.exe`, exe: String.raw`C:\Users\You\AppData\Local\Discord\Update.exe`, signer: "Discord Inc." }),
    item({ location: "runUser", name: "Steam", control: "approved", command: String.raw`"C:\Program Files (x86)\Steam\steam.exe" -silent`, exe: String.raw`C:\Program Files (x86)\Steam\steam.exe`, signer: "Valve Corp." }),
    item({ location: "runUser", name: "Spotify", control: "approved", enabled: false, command: String.raw`"C:\Users\You\AppData\Roaming\Spotify\Spotify.exe" --autostart`, exe: String.raw`C:\Users\You\AppData\Roaming\Spotify\Spotify.exe`, signer: "Spotify AB" }),
    item({ location: "startupFolderUser", name: "OneNote Clipper.lnk", display: "OneNote Clipper", control: "approved", command: String.raw`C:\Tools\clipper.exe`, exe: String.raw`C:\Tools\clipper.exe` }),
    item({ location: "runMachine", name: "RtkAudUService", display: "Realtek Audio", control: "approved", command: String.raw`"C:\Windows\System32\DriverStore\RtkAudUService64.exe" -background`, exe: String.raw`C:\Windows\System32\DriverStore\RtkAudUService64.exe`, signer: "Realtek Semiconductor Corp." }),
    item({ location: "task", name: String.raw`\GoogleUpdaterTaskSystem`, display: "GoogleUpdaterTaskSystem", control: "task", command: String.raw`C:\Program Files (x86)\Google\GoogleUpdater\updater.exe --wake`, exe: String.raw`C:\Program Files (x86)\Google\GoogleUpdater\updater.exe`, signer: "Google LLC" }),
    item({ location: "runOnceUser", name: "CleanupAfterUpdate", control: "viewOnly", command: String.raw`C:\Users\You\AppData\Local\Temp\cleanup.exe` }),
    item({ location: "service", name: "EpicOnlineServices", display: "Epic Online Services", control: "delayedStart", delayed: false, command: String.raw`"C:\Program Files (x86)\Epic Games\Epic Online Services\EpicOnlineServices.exe"`, exe: String.raw`C:\Program Files (x86)\Epic Games\Epic Online Services\EpicOnlineServices.exe`, signer: "Epic Games Inc." }),
    item({ location: "service", name: "NVDisplay.ContainerLocalSystem", display: "NVIDIA Display Container LS", control: "delayedStart", delayed: false, signer: "NVIDIA Corporation" }),
    item({ location: "packaged", name: "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!SpotifyStartupTask", display: "SpotifyAB.SpotifyMusic", control: "viewOnly", enabled: false }),
  ];
}
