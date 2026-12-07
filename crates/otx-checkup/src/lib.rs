//! PC Checkup (MASTER_PROMPT Step 7).
//!
//! The scan is split in two so that every check can be tested without touching the system:
//! * **Facts** ([`Facts`]) are read-only measurements. The Core gathers the machine-wide ones
//!   (it can read TPM, BCD, the page file and drive health as LocalSystem), the app adds the
//!   per-user ones (Game Mode, windowed-game optimizations, displays, Wi-Fi). Every fact is an
//!   `Option` or a list: a fact that could not be read becomes an "Unknown" finding, never a guess.
//! * **Checks** ([`evaluate`]) are pure functions from facts to [`Finding`]s.
//!
//! Repairs are listed in [`repairs`]; each one is applied by the Core (or, for the per-user ones,
//! by the app), journaled and revertable. "Fix all safe items" applies only repairs that are
//! Safe + Documented ([`Repair::safe_documented`]), after showing the list.

mod checks;

pub use checks::{evaluate, security_sources, speed_in_part};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

// ---------------------------------------------------------------------------------------------
// Findings
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CheckCategory {
    Power,
    Display,
    Memory,
    Storage,
    Drivers,
    Leftovers,
    Security,
    Network,
    Latency,
}

impl CheckCategory {
    pub fn letter(self) -> char {
        (b'A' + self as u8) as char
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CheckStatus {
    Ok,
    /// Informational: nothing to fix, but worth knowing.
    Info,
    CanImprove,
    Problem,
    /// The fact could not be read on this PC (common on VMs).
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Fix {
    /// A one-click, journaled repair (see [`repairs`]).
    Repair { id: RepairId },
    /// Steps the user follows themselves (BIOS, Windows Settings, the launcher's own tools).
    Guided { steps: Vec<String> },
    /// Another OTX page or tab that handles it.
    Page { page: String, tab: Option<String>, label: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Finding {
    /// Stable id, e.g. `power.plan` (used for health scoring and "Fix all").
    pub id: String,
    pub category: CheckCategory,
    pub title: String,
    pub status: CheckStatus,
    /// The measured value in plain words ("Power saver", "60 Hz of 144 Hz", "Not reported").
    pub value: String,
    pub why: String,
    pub fix: Option<Fix>,
    /// Where the advice comes from.
    pub source: Option<String>,
    pub experimental: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CheckupReport {
    #[ts(type = "number")]
    pub finished_unix: u64,
    pub deep: bool,
    #[ts(type = "number")]
    pub duration_ms: u64,
    pub findings: Vec<Finding>,
    /// The facts behind the findings (the refresh-rate repair needs the display's device name).
    pub facts: Facts,
    /// The repair catalogue (titles, risk, restart, what each changes), shown before applying.
    pub repairs: Vec<Repair>,
}

// ---------------------------------------------------------------------------------------------
// Repairs (Appendix A, "Repairs from PC Checkup")
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RepairId {
    TcpAutotuning,
    Trim,
    Pagefile,
    Platformclock,
    Wuauserv,
    DnsAuto,
    RefreshRate,
    PowerSaver,
    GameMode,
    WindowedOptimizations,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RepairRisk {
    Safe,
    Moderate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Repair {
    pub id: RepairId,
    pub title: String,
    pub risk: RepairRisk,
    /// Documented by Microsoft (the evidence label); community fixes are never in "Fix all".
    pub documented: bool,
    pub reboot: bool,
    /// Applied by the app in the user's session (per-user settings, display mode).
    pub user_scope: bool,
    /// What the repair changes, shown before it runs.
    pub explain: String,
}

impl Repair {
    pub fn safe_documented(&self) -> bool {
        self.risk == RepairRisk::Safe && self.documented
    }
}

pub fn repairs() -> Vec<Repair> {
    use RepairId::*;
    let r = |id, title: &str, risk, reboot, user_scope, explain: &str| Repair {
        id,
        title: title.into(),
        risk,
        documented: true,
        reboot,
        user_scope,
        explain: explain.into(),
    };
    vec![
        r(
            TcpAutotuning,
            "TCP receive window auto-tuning back to normal",
            RepairRisk::Safe,
            false,
            false,
            "Sets the TCP auto-tuning level to Windows' default (normal). Undo restores the previous level.",
        ),
        r(
            Trim,
            "Re-enable SSD TRIM",
            RepairRisk::Safe,
            false,
            false,
            "Sets DisableDeleteNotification to 0 (Windows' default), so SSDs are told which blocks are free.",
        ),
        r(
            Pagefile,
            "System-managed page file",
            RepairRisk::Safe,
            true,
            false,
            "Lets Windows size the page file on the system drive. Takes effect after a restart.",
        ),
        r(
            Platformclock,
            "Remove the forced platform clock",
            RepairRisk::Moderate,
            true,
            false,
            "Deletes the useplatformclock value from the boot configuration (Windows' default is to not have it). A restore point is created first. Takes effect after a restart.",
        ),
        r(
            Wuauserv,
            "Windows Update service back to its default start type",
            RepairRisk::Safe,
            false,
            false,
            "Sets the Windows Update service to Manual (trigger start), the Windows 10 and 11 default.",
        ),
        r(
            DnsAuto,
            "Automatic DNS",
            RepairRisk::Safe,
            false,
            false,
            "The configured DNS servers didn't answer. Switches the active adapter back to the DNS servers your network provides.",
        ),
        r(
            RefreshRate,
            "Use the monitor's highest refresh rate",
            RepairRisk::Safe,
            false,
            true,
            "Switches the display to its highest refresh rate at the current resolution. If you don't confirm within 15 seconds, the old mode comes back.",
        ),
        r(
            PowerSaver,
            "Leave the Power saver plan",
            RepairRisk::Safe,
            false,
            false,
            "Switches the active power plan from Power saver to Balanced.",
        ),
        r(
            GameMode,
            "Turn on Game Mode",
            RepairRisk::Safe,
            false,
            true,
            "Turns on Windows Game Mode (the Windows default), which lowers background activity while a game runs.",
        ),
        r(
            WindowedOptimizations,
            "Turn on optimizations for windowed games",
            RepairRisk::Safe,
            false,
            true,
            "DirectX 10 and 11 games in windowed or borderless mode use the flip model (lower latency; needed for Auto HDR and VRR). Other graphics settings are kept. Restart the game afterwards.",
        ),
    ]
}

pub fn repair(id: RepairId) -> Repair {
    repairs().into_iter().find(|r| r.id == id).expect("every RepairId is listed")
}

// ---------------------------------------------------------------------------------------------
// Facts
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PlanKind {
    PowerSaver,
    Balanced,
    High,
    Ultimate,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PowerModeKind {
    BestEfficiency,
    Balanced,
    BestPerformance,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct PowerFacts {
    pub plan: Option<PlanKind>,
    pub plan_name: Option<String>,
    /// Modern Standby (S0 low power idle) systems use power modes, not plans.
    pub modern_standby: Option<bool>,
    pub power_mode: Option<PowerModeKind>,
    pub laptop: Option<bool>,
    pub on_battery: Option<bool>,
    /// From the last sessions; filled by Step 9 sensors.
    pub throttled_under_load: Option<bool>,
    pub game_mode: Option<bool>,
    pub hags: Option<bool>,
    pub windowed_optimizations: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DisplayFact {
    /// GDI device name (for example `\\.\DISPLAY1`), used by the refresh-rate repair.
    pub device: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    /// Highest refresh rate the display offers at this resolution.
    pub max_hz: u32,
    pub primary: bool,
    /// The adapter driving this display is the integrated GPU.
    pub on_integrated: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DisplayFacts {
    pub displays: Vec<DisplayFact>,
    /// Desktop chassis (from SMBIOS chassis type).
    pub desktop: Option<bool>,
    pub discrete_gpu: Option<bool>,
    /// Games the last sessions saw rendering on the integrated GPU of a hybrid laptop.
    pub games_on_integrated: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct RamModule {
    #[ts(type = "number")]
    pub capacity_mb: u64,
    /// `ConfiguredClockSpeed` (what it runs at).
    pub configured_mts: Option<u32>,
    /// `Speed` (what the module reports it is rated for).
    pub rated_mts: Option<u32>,
    pub part_number: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum PageFile {
    SystemManaged,
    Custom {
        #[ts(type = "number")]
        mb: u64,
    },
    Disabled,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct MemoryFacts {
    pub modules: Vec<RamModule>,
    pub page_file: Option<PageFile>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Media {
    Ssd,
    Hdd,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DriveHealth {
    Healthy,
    Warning,
    Unhealthy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Volume {
    /// "C:".
    pub letter: String,
    #[ts(type = "number")]
    pub total_bytes: u64,
    #[ts(type = "number")]
    pub free_bytes: u64,
    pub media: Media,
    pub health: Option<DriveHealth>,
    pub system: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct StorageFacts {
    pub volumes: Vec<Volume>,
    /// Installed games whose folder is on a hard drive.
    pub games_on_hdd: Vec<String>,
    pub trim_enabled: Option<bool>,
    /// Size of the user's and Windows' temporary folders.
    #[ts(type = "number | null")]
    pub temp_bytes: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DriverFact {
    pub name: String,
    pub version: Option<String>,
    /// Driver date (Unix seconds).
    #[ts(type = "number | null")]
    pub date_unix: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DriverFacts {
    /// GPU drivers (discrete first).
    pub gpu: Vec<DriverFact>,
    pub network: Option<DriverFact>,
    /// Other "optimizer" tools running now (by name).
    pub other_optimizers: Vec<String>,
    pub overlays: Vec<String>,
    pub startup_apps: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct LeftoverFacts {
    /// `netsh interface tcp show global` receive-window auto-tuning level ("normal", "disabled"…).
    pub tcp_autotuning: Option<String>,
    /// `useplatformclock` is present in the current boot entry.
    pub useplatformclock: Option<bool>,
    /// BitLocker protects the OS drive (BCD repairs become guidance).
    pub bitlocker_os: Option<bool>,
    /// Windows Update service start type ("automatic", "manual", "disabled").
    pub wuauserv_start: Option<String>,
    /// The configured (non-automatic) DNS servers; empty = automatic.
    pub dns_servers: Vec<String>,
    /// The configured DNS servers answered a test query.
    pub dns_responding: Option<bool>,
    pub defender_off_by_policy: Option<bool>,
    /// Hosts-file entries that block Microsoft update domains.
    pub hosts_update_blocks: Vec<String>,
    /// Every offload on the active adapter is turned off.
    pub offloads_all_off: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SecurityFacts {
    pub uefi: Option<bool>,
    pub secure_boot: Option<bool>,
    pub tpm_present: Option<bool>,
    pub tpm_ready: Option<bool>,
    /// "2.0", "1.2".
    pub tpm_version: Option<String>,
    pub vbs_running: Option<bool>,
    pub hvci_running: Option<bool>,
    /// Kernel DMA Protection (IOMMU) is on, where Windows reports it.
    pub dma_protection: Option<bool>,
    pub windows_name: Option<String>,
    pub windows_build: Option<u32>,
    /// "24H2", "25H2".
    pub display_version: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum NetLink {
    Ethernet,
    WiFi,
    Other,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct NetworkFacts {
    pub link: Option<NetLink>,
    /// "2.4 GHz", "5 GHz", "6 GHz".
    pub wifi_band: Option<String>,
    /// Signal quality 0–100.
    pub wifi_signal: Option<u32>,
    /// Last bufferbloat grade from the Network Analyzer ("A+"…"F").
    pub bufferbloat_grade: Option<String>,
    /// Delivery Optimization may upload updates to PCs on the internet.
    pub do_internet_upload: Option<bool>,
    /// Apps uploading in the background now (by name).
    pub uploaders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DriverLatency {
    pub driver: String,
    /// Longest single DPC or ISR, microseconds.
    pub max_us: f64,
    /// Total execution time during the trace, milliseconds.
    pub total_ms: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct LatencyFacts {
    /// The deep check ran (it is optional).
    pub ran: bool,
    /// Why it couldn't run, if it was requested but failed.
    pub error: Option<String>,
    pub seconds: u32,
    /// Longest drivers first.
    pub drivers: Vec<DriverLatency>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Facts {
    #[ts(type = "number")]
    pub now_unix: u64,
    pub power: PowerFacts,
    pub display: DisplayFacts,
    pub memory: MemoryFacts,
    pub storage: StorageFacts,
    pub drivers: DriverFacts,
    pub leftovers: LeftoverFacts,
    pub security: SecurityFacts,
    pub network: NetworkFacts,
    pub latency: LatencyFacts,
}

impl Facts {
    /// Fills every empty field of `self` from `other` (the app merges its per-user facts into the
    /// Core's machine facts this way). Lists are taken from `other` when `self`'s is empty.
    pub fn merge(&mut self, other: Facts) {
        macro_rules! opt {
            ($($a:ident . $b:ident),* $(,)?) => { $( if self.$a.$b.is_none() { self.$a.$b = other.$a.$b.clone(); } )* };
        }
        macro_rules! list {
            ($($a:ident . $b:ident),* $(,)?) => { $( if self.$a.$b.is_empty() { self.$a.$b = other.$a.$b.clone(); } )* };
        }
        opt!(
            power.plan,
            power.plan_name,
            power.modern_standby,
            power.power_mode,
            power.laptop,
            power.on_battery,
            power.throttled_under_load,
            power.game_mode,
            power.hags,
            power.windowed_optimizations,
            display.desktop,
            display.discrete_gpu,
            memory.page_file,
            storage.trim_enabled,
            storage.temp_bytes,
            drivers.network,
            drivers.startup_apps,
            leftovers.tcp_autotuning,
            leftovers.useplatformclock,
            leftovers.bitlocker_os,
            leftovers.wuauserv_start,
            leftovers.dns_responding,
            leftovers.defender_off_by_policy,
            leftovers.offloads_all_off,
            security.uefi,
            security.secure_boot,
            security.tpm_present,
            security.tpm_ready,
            security.tpm_version,
            security.vbs_running,
            security.hvci_running,
            security.dma_protection,
            security.windows_name,
            security.windows_build,
            security.display_version,
            network.link,
            network.wifi_band,
            network.wifi_signal,
            network.bufferbloat_grade,
            network.do_internet_upload,
        );
        list!(
            display.displays,
            display.games_on_integrated,
            memory.modules,
            storage.volumes,
            storage.games_on_hdd,
            drivers.gpu,
            drivers.other_optimizers,
            drivers.overlays,
            leftovers.dns_servers,
            leftovers.hosts_update_blocks,
            network.uploaders,
        );
        if self.now_unix == 0 {
            self.now_unix = other.now_unix;
        }
        if !self.latency.ran && other.latency.ran || self.latency.error.is_none() && other.latency.error.is_some() {
            self.latency = other.latency;
        }
    }
}
