/** Every network request OTX.GNG can make (Step 16), for Settings → Privacy and docs/PRIVACY.md.
 *  `setting` names the switch that allows an optional request; requests without one happen only
 *  when the user starts them (a button press is the consent). A test checks PRIVACY.md lists each. */
import type { Settings } from "../store/settings";

export interface NetRequest {
  id: string;
  /** The fixed host it goes to, or "-" when that depends on you (the detail text says who). */
  host: string;
  /** "auto": may happen without a click (only with its switch on, or the game's own server). */
  when: "click" | "auto" | "never";
  setting?: keyof Settings;
}

export const NETWORK_REQUESTS: NetRequest[] = [
  { id: "updateCheck", host: "-", when: "auto", setting: "updateAutoCheck" },
  { id: "dbip", host: "download.db-ip.com", when: "click" },
  { id: "communityList", host: "raw.githubusercontent.com", when: "click", setting: "communityLists" },
  { id: "gameArt", host: "-", when: "never" },
  { id: "livePingGame", host: "-", when: "auto" },
  { id: "sessionPing", host: "-", when: "auto" },
  { id: "ispHop", host: "-", when: "auto" },
  { id: "livePingIdle", host: "1.1.1.1", when: "auto", setting: "idlePing" },
  { id: "relayPing", host: "-", when: "click" },
  { id: "relayProbe", host: "-", when: "click" },
  { id: "dnsBenchmark", host: "-", when: "click" },
  { id: "checkupDns", host: "-", when: "click" },
  { id: "speedTest", host: "speed.cloudflare.com", when: "click" },
  { id: "icmpProbes", host: "-", when: "click" },
  { id: "hudPing", host: "-", when: "auto" },
  { id: "benchPing", host: "-", when: "click" },
  { id: "lookUpOnline", host: "www.bing.com", when: "click" },
  { id: "crashReports", host: "-", when: "never", setting: "crashReports" },
];
