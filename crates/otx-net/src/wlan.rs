//! Wi-Fi through the Native Wifi API (wlanapi), MASTER_PROMPT Step 11.
//!
//! * Wi-Fi Doctor (read-only, any user): band, channel, signal, link speed, PHY type and the
//!   networks around — `WlanQueryInterface` (current connection, channel, RSSI) and
//!   `WlanGetNetworkBssList` (no scan is triggered; Windows' last results are read).
//! * Wi-Fi game mode (the Core, session scope): `wlan_intf_opcode_background_scan_enabled` off and
//!   `wlan_intf_opcode_media_streaming_mode` on through `WlanSetInterface`. Microsoft documents
//!   that both only apply while connected, that each is a per-client vote ("disabled if at least
//!   one client disables it" / "enabled if at least one client enables it") and that a disconnect
//!   resets them. So the handle that set them stays open for the session ([`GameMode`]); closing it
//!   withdraws the vote, and the saved values are written back too.
//!
//! Docs: https://learn.microsoft.com/windows/win32/api/wlanapi/nf-wlanapi-wlansetinterface

use serde::Serialize;

/// Radio band of a channel centre frequency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    #[serde(rename = "2.4")]
    #[default]
    G2_4,
    #[serde(rename = "5")]
    G5,
    #[serde(rename = "6")]
    G6,
}

/// (band, channel) of a centre frequency in kHz (IEEE 802.11 channel plans).
pub fn channel_of(khz: u32) -> Option<(Band, u32)> {
    let mhz = khz / 1000;
    match mhz {
        2412..=2472 => Some((Band::G2_4, (mhz - 2407) / 5)),
        2484 => Some((Band::G2_4, 14)),
        5150..=5895 => Some((Band::G5, (mhz - 5000) / 5)),
        5955..=7115 => Some((Band::G6, (mhz - 5950) / 5)),
        _ => None,
    }
}

/// DOT11_PHY_TYPE → the name people know.
pub fn phy_name(t: i32) -> &'static str {
    match t {
        4 => "802.11a",
        5 => "802.11b",
        6 => "802.11g",
        7 => "Wi-Fi 4 (802.11n)",
        8 => "Wi-Fi 5 (802.11ac)",
        9 => "802.11ad",
        10 => "Wi-Fi 6 (802.11ax)",
        11 => "Wi-Fi 7 (802.11be)",
        _ => "Unknown",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Neighbour {
    pub ssid: String,
    pub band: Band,
    pub channel: u32,
    pub rssi_dbm: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WifiReport {
    /// A Wi-Fi adapter exists.
    pub adapter: bool,
    pub connected: bool,
    pub ssid: Option<String>,
    pub band: Option<Band>,
    pub channel: Option<u32>,
    pub rssi_dbm: Option<i32>,
    /// Windows' 0–100 signal quality.
    pub quality_pct: Option<u32>,
    pub rx_mbps: Option<f64>,
    pub tx_mbps: Option<f64>,
    pub phy: Option<String>,
    /// Other networks on the same channel (strongest first).
    pub same_channel: Vec<Neighbour>,
    /// Networks Windows saw nearby (all channels).
    pub nearby: u32,
    pub advice: Vec<String>,
    /// Why some details are missing (for example Windows' location permission).
    pub note: Option<String>,
}

/// Plain advice from what was measured. Never promises a ping change.
pub fn advise(r: &WifiReport) -> Vec<String> {
    let mut a = Vec::new();
    if !r.connected {
        return a;
    }
    if r.band == Some(Band::G2_4) {
        a.push("You're on 2.4 GHz. If your router offers 5 GHz or 6 GHz, connect to that network: it's usually less crowded and faster at short range.".into());
    }
    if let Some(rssi) = r.rssi_dbm {
        if rssi <= -70 {
            a.push(format!("The signal is weak ({rssi} dBm). Move closer to the router or remove walls between you; below about -70 dBm, games often see lag spikes."));
        } else if rssi <= -60 {
            a.push(format!(
                "The signal is fair ({rssi} dBm). Closer to the router is better for games."
            ));
        }
    }
    let crowded = r.same_channel.iter().filter(|n| n.rssi_dbm > -80).count();
    if crowded >= 3 {
        a.push(format!(
            "{crowded} other networks share your channel. Choosing a less used channel in the router's settings can reduce interference."
        ));
    }
    a.push("For the steadiest ping, use an Ethernet cable when you can.".into());
    a
}

/// Fills the same-channel list from all networks seen and adds advice.
pub fn finish(mut r: WifiReport, all: Vec<Neighbour>) -> WifiReport {
    r.nearby = all.len() as u32;
    if let (Some(b), Some(ch)) = (r.band, r.channel) {
        let mut same: Vec<Neighbour> = all
            .into_iter()
            .filter(|n| n.band == b && n.channel == ch && Some(&n.ssid) != r.ssid.as_ref())
            .collect();
        same.sort_by_key(|n| -n.rssi_dbm);
        same.truncate(12);
        r.same_channel = same;
    }
    r.advice = advise(&r);
    r
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use windows::core::GUID;
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, HANDLE};
    use windows::Win32::NetworkManagement::WiFi::*;

    pub struct Client(pub HANDLE);

    impl Client {
        pub fn open() -> Result<Self, String> {
            let mut ver = 0u32;
            let mut h = HANDLE::default();
            let r = unsafe { WlanOpenHandle(2, None, &mut ver, &mut h) };
            if r != 0 {
                return Err(format!("The WLAN service isn't available (error {r})."));
            }
            Ok(Self(h))
        }

        /// (GUID, connected) of every Wi-Fi interface.
        pub fn interfaces(&self) -> Vec<(GUID, bool)> {
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if unsafe { WlanEnumInterfaces(self.0, None, &mut list) } != 0 || list.is_null() {
                return vec![];
            }
            let out = unsafe {
                let n = (*list).dwNumberOfItems as usize;
                let first = (*list).InterfaceInfo.as_ptr();
                (0..n.min(16))
                    .map(|i| {
                        let it = &*first.add(i);
                        (it.InterfaceGuid, it.isState == wlan_interface_state_connected)
                    })
                    .collect()
            };
            unsafe { WlanFreeMemory(list as *const c_void) };
            out
        }

        /// Raw query; returns the bytes Windows returned, or the error code.
        fn query(&self, g: &GUID, op: WLAN_INTF_OPCODE) -> Result<Vec<u8>, u32> {
            let mut size = 0u32;
            let mut data: *mut c_void = std::ptr::null_mut();
            let r = unsafe { WlanQueryInterface(self.0, g, op, None, &mut size, &mut data, None) };
            if r != 0 || data.is_null() {
                return Err(r);
            }
            let v = unsafe { std::slice::from_raw_parts(data as *const u8, size as usize).to_vec() };
            unsafe { WlanFreeMemory(data) };
            Ok(v)
        }

        pub fn query_bool(&self, g: &GUID, op: WLAN_INTF_OPCODE) -> Result<bool, String> {
            let v = self.query(g, op).map_err(|e| format!("query failed (error {e})"))?;
            Ok(v.len() >= 4 && u32::from_le_bytes([v[0], v[1], v[2], v[3]]) != 0)
        }

        pub fn set_bool(&self, g: &GUID, op: WLAN_INTF_OPCODE, on: bool) -> Result<(), String> {
            let v: u32 = on as u32;
            let r = unsafe { WlanSetInterface(self.0, g, op, 4, &v as *const u32 as *const c_void, None) };
            if r == 0 {
                Ok(())
            } else {
                Err(format!("Windows refused the Wi-Fi setting (error {r})"))
            }
        }

        fn ssid(s: &DOT11_SSID) -> String {
            let n = (s.uSSIDLength as usize).min(32);
            String::from_utf8_lossy(&s.ucSSID[..n]).into_owned()
        }

        pub fn report(&self) -> WifiReport {
            let ifs = self.interfaces();
            let mut r = WifiReport {
                adapter: !ifs.is_empty(),
                ..Default::default()
            };
            let Some((g, _)) = ifs.iter().find(|i| i.1).or(ifs.first()).copied() else {
                return r;
            };
            r.connected = ifs.iter().any(|i| i.0 == g && i.1);
            if r.connected {
                match self.query(&g, wlan_intf_opcode_current_connection) {
                    Ok(v) if v.len() >= std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>() => {
                        let a = unsafe { &*(v.as_ptr() as *const WLAN_CONNECTION_ATTRIBUTES) };
                        let assoc = &a.wlanAssociationAttributes;
                        r.ssid = Some(Self::ssid(&assoc.dot11Ssid)).filter(|s| !s.is_empty());
                        r.quality_pct = Some(assoc.wlanSignalQuality.min(100));
                        r.rx_mbps = Some(assoc.ulRxRate as f64 / 1000.0);
                        r.tx_mbps = Some(assoc.ulTxRate as f64 / 1000.0);
                        r.phy = Some(phy_name(assoc.dot11PhyType.0).to_string());
                    }
                    Err(e) if e == ERROR_ACCESS_DENIED.0 => {
                        r.note = Some(LOCATION_NOTE.into());
                    }
                    _ => {}
                }
                if let Ok(v) = self.query(&g, wlan_intf_opcode_rssi) {
                    if v.len() >= 4 {
                        r.rssi_dbm = Some(i32::from_le_bytes([v[0], v[1], v[2], v[3]])).filter(|d| (-120..0).contains(d));
                    }
                }
            }
            let mut all = Vec::new();
            let mut list: *mut WLAN_BSS_LIST = std::ptr::null_mut();
            let rc = unsafe { WlanGetNetworkBssList(self.0, &g, None, dot11_BSS_type_any, false, None, &mut list) };
            if rc == 0 && !list.is_null() {
                unsafe {
                    let n = (*list).dwNumberOfItems as usize;
                    let first = (*list).wlanBssEntries.as_ptr();
                    for i in 0..n.min(256) {
                        let e = &*first.add(i);
                        if let Some((band, channel)) = channel_of(e.ulChCenterFrequency) {
                            all.push(Neighbour {
                                ssid: Self::ssid(&e.dot11Ssid),
                                band,
                                channel,
                                rssi_dbm: e.lRssi,
                            });
                        }
                        // Our own BSS: its frequency gives the band and channel.
                        if r.connected && r.band.is_none() && r.ssid.as_deref() == Some(Self::ssid(&e.dot11Ssid).as_str()) {
                            if let Some((b, c)) = channel_of(e.ulChCenterFrequency) {
                                if r.rssi_dbm.is_none_or(|d| (d - e.lRssi).abs() <= 6) {
                                    r.band = Some(b);
                                    r.channel = Some(c);
                                }
                            }
                        }
                    }
                    WlanFreeMemory(list as *const c_void);
                }
            } else if rc == ERROR_ACCESS_DENIED.0 {
                r.note = Some(LOCATION_NOTE.into());
            }
            if r.connected && r.channel.is_none() {
                if let Ok(v) = self.query(&g, wlan_intf_opcode_channel_number) {
                    if v.len() >= 4 {
                        let ch = u32::from_le_bytes([v[0], v[1], v[2], v[3]]);
                        r.channel = Some(ch);
                        r.band = Some(if ch <= 14 { Band::G2_4 } else { Band::G5 });
                    }
                }
            }
            finish(r, all)
        }
    }

    impl Drop for Client {
        fn drop(&mut self) {
            unsafe { WlanCloseHandle(self.0, None) };
        }
    }

    const LOCATION_NOTE: &str = "Windows hides Wi-Fi network names from apps unless location access is on (Settings → Privacy & security → Location → Let desktop apps access your location). Signal and speed still show.";

    pub fn report() -> WifiReport {
        match Client::open() {
            Ok(c) => c.report(),
            Err(e) => WifiReport {
                note: Some(e),
                ..Default::default()
            },
        }
    }

    /// One saved setting: interface GUID, which switch, its value before OTX changed it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Saved {
        pub interface: String,
        pub setting: Setting,
        pub was: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Setting {
        BackgroundScan,
        MediaStreaming,
    }

    impl Setting {
        fn opcode(self) -> WLAN_INTF_OPCODE {
            match self {
                Setting::BackgroundScan => wlan_intf_opcode_background_scan_enabled,
                Setting::MediaStreaming => wlan_intf_opcode_media_streaming_mode,
            }
        }
        /// The value Wi-Fi game mode wants.
        pub fn game_value(self) -> bool {
            matches!(self, Setting::MediaStreaming)
        }
    }

    pub fn guid_string(g: &GUID) -> String {
        format!("{{{g:?}}}")
    }

    fn parse_guid(s: &str) -> Option<GUID> {
        let h = s.trim_matches(['{', '}']).replace('-', "");
        (h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| GUID::from_u128(u128::from_str_radix(&h, 16).unwrap_or(0)))
    }

    /// The session's open client handle: while it lives, its votes stand.
    static HELD: std::sync::Mutex<Option<Client>> = std::sync::Mutex::new(None);

    // SAFETY: a WLAN client handle may be used from any thread.
    unsafe impl Send for Client {}

    /// Current values of both settings on every connected Wi-Fi interface (read-only).
    pub fn settings() -> Result<Vec<Saved>, String> {
        let c = Client::open()?;
        let mut out = Vec::new();
        for (g, connected) in c.interfaces() {
            if !connected {
                continue;
            }
            for s in [Setting::BackgroundScan, Setting::MediaStreaming] {
                out.push(Saved {
                    interface: guid_string(&g),
                    setting: s,
                    was: c.query_bool(&g, s.opcode())?,
                });
            }
        }
        Ok(out)
    }

    /// Sets one value through the session's handle, which stays open (its vote stands) until
    /// [`restore`] or [`release`].
    pub fn set(interface: &str, setting: Setting, value: bool) -> Result<(), String> {
        let g = parse_guid(interface).ok_or("bad interface id")?;
        let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
        if held.is_none() {
            *held = Some(Client::open()?);
        }
        held.as_ref().map(|c| c.set_bool(&g, setting.opcode(), value)).unwrap_or(Ok(()))
    }

    /// Closes the session's handle (Windows drops its votes).
    pub fn release() {
        *HELD.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }

    /// Writes a saved value back and lets go of the session's handle.
    pub fn restore(interface: &str, setting: Setting, was: bool) -> Result<(), String> {
        let g = parse_guid(interface).ok_or("bad interface id")?;
        let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
        let r = match held.as_ref() {
            Some(c) => c.set_bool(&g, setting.opcode(), was),
            None => Client::open()?.set_bool(&g, setting.opcode(), was),
        };
        // Both settings reset on disconnect: a disconnected interface counts as restored.
        let r = match r {
            Err(_)
                if !Client::open()
                    .map(|c| c.interfaces().iter().any(|i| i.0 == g && i.1))
                    .unwrap_or(false) =>
            {
                Ok(())
            }
            other => other,
        };
        // Closes the session's handle: its votes are withdrawn. A later restore in the same
        // session opens a short-lived handle of its own.
        *held = None;
        r
    }

    pub fn parse_setting(s: &str) -> Option<Setting> {
        match s {
            "backgroundScan" => Some(Setting::BackgroundScan),
            "mediaStreaming" => Some(Setting::MediaStreaming),
            _ => None,
        }
    }

    pub fn setting_name(s: Setting) -> &'static str {
        match s {
            Setting::BackgroundScan => "backgroundScan",
            Setting::MediaStreaming => "mediaStreaming",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn guids_round_trip() {
            let g = GUID::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
            assert_eq!(parse_guid(&guid_string(&g)), Some(g));
            assert_eq!(parse_guid("not-a-guid"), None);
        }

        /// Read-only: reading the Wi-Fi state never fails hard, with or without an adapter.
        #[test]
        fn report_is_read_only_and_never_panics() {
            let r = report();
            println!("{r:?}");
            assert!(!r.connected || r.adapter);
        }
    }
}

#[cfg(windows)]
pub use win::{guid_string, parse_setting, release, report, restore, set, setting_name, settings, Saved, Setting};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_and_bands() {
        assert_eq!(channel_of(2_412_000), Some((Band::G2_4, 1)));
        assert_eq!(channel_of(2_437_000), Some((Band::G2_4, 6)));
        assert_eq!(channel_of(2_484_000), Some((Band::G2_4, 14)));
        assert_eq!(channel_of(5_180_000), Some((Band::G5, 36)));
        assert_eq!(channel_of(5_745_000), Some((Band::G5, 149)));
        assert_eq!(channel_of(5_955_000), Some((Band::G6, 1)));
        assert_eq!(channel_of(6_115_000), Some((Band::G6, 33)));
        assert_eq!(channel_of(900_000), None);
        assert_eq!(phy_name(10), "Wi-Fi 6 (802.11ax)");
        assert_eq!(phy_name(99), "Unknown");
    }

    fn n(ssid: &str, band: Band, channel: u32, rssi: i32) -> Neighbour {
        Neighbour {
            ssid: ssid.into(),
            band,
            channel,
            rssi_dbm: rssi,
        }
    }

    #[test]
    fn advice_follows_band_signal_and_crowding() {
        let base = WifiReport {
            adapter: true,
            connected: true,
            ssid: Some("Home".into()),
            band: Some(Band::G2_4),
            channel: Some(6),
            rssi_dbm: Some(-74),
            ..Default::default()
        };
        let all = vec![
            n("Home", Band::G2_4, 6, -74),
            n("A", Band::G2_4, 6, -60),
            n("B", Band::G2_4, 6, -70),
            n("C", Band::G2_4, 6, -79),
            n("Far", Band::G2_4, 6, -90),
            n("D", Band::G2_4, 11, -50),
            n("E", Band::G5, 6, -50),
        ];
        let r = finish(base, all);
        assert_eq!(r.nearby, 7);
        assert_eq!(
            r.same_channel.iter().map(|x| x.ssid.as_str()).collect::<Vec<_>>(),
            ["A", "B", "C", "Far"]
        );
        let a = r.advice.join(" ");
        assert!(a.contains("2.4 GHz") && a.contains("weak (-74 dBm)") && a.contains("3 other networks") && a.contains("Ethernet"));
        assert!(!a.to_lowercase().contains("ping will") && !a.contains("faster ping"), "no promises");

        let good = finish(
            WifiReport {
                adapter: true,
                connected: true,
                band: Some(Band::G5),
                channel: Some(36),
                rssi_dbm: Some(-50),
                ..Default::default()
            },
            vec![],
        );
        assert_eq!(good.advice.len(), 1, "only the Ethernet tip: {:?}", good.advice);
        assert!(advise(&WifiReport::default()).is_empty());
    }
}
