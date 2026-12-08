//! otx-core: the OTX.GNG Core.
//!
//! Commands (run from an elevated PowerShell unless noted):
//!   otx-core service                   Entry point used by the Service Control Manager.
//!   otx-core console [--dev] [--safe-mode] [--dry-run]
//!                                      Run in the foreground for development. No elevation
//!                                      needed; with --dev any process in your session may connect.
//!   otx-core install | uninstall | start | stop | status
//!   otx-core revert-all [--include-kept]
//!                                      Undo every session change and tweak (used by the uninstaller).
//!                                      Repairs and user choices are kept unless --include-kept.
//!
//! Safe Mode (`--safe-mode` or env OTX_SAFE_MODE=1) disables every privileged module; the
//! Core still answers status and read-only queries. Dry run (`--dry-run`) logs what would change.

mod actions;
mod boost;
mod capture;
mod checkup;
mod dns;
mod etw;
mod install;
mod journal;
mod keep;
mod lifecycle;
mod netif;
mod pipeline;
mod platform;
mod power_mode;
mod process;
mod ram;
mod security;
mod selfmetrics;
mod server;
mod services;
mod session;
mod shaper;
mod startup;
mod state;
mod traffic;

use journal::{Journal, SystemReverter};
use otx_protocol::{CoreMode, SERVICE_NAME};
use state::CoreState;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Debug, Clone, Copy, Default)]
struct Flags {
    dev: bool,
    safe_mode: bool,
    dry_run: bool,
}

fn parse_flags(args: &[String]) -> Flags {
    Flags {
        dev: args.iter().any(|a| a == "--dev"),
        safe_mode: args.iter().any(|a| a == "--safe-mode") || std::env::var("OTX_SAFE_MODE").map(|v| v == "1").unwrap_or(false),
        dry_run: args.iter().any(|a| a == "--dry-run"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let result = match cmd {
        "service" => service::run(),
        "console" => run_console(parse_flags(&args)),
        "install" => install::install(),
        "uninstall" => install::uninstall(),
        "start" => install::start(),
        "stop" => install::stop(),
        "status" => install::status().map(|s| println!("{s}")),
        "revert-all" => revert_all(args.iter().any(|a| a == "--include-kept")),
        "cleanup" => cleanup(),
        "kept" => kept(),
        _ => {
            println!("usage: otx-core <service|console [--dev] [--safe-mode] [--dry-run]|install|uninstall|start|stop|status|revert-all [--include-kept]|kept|cleanup>");
            Ok(())
        }
    };
    if let Err(e) = result {
        eprintln!("otx-core {cmd}: {e:#}");
        std::process::exit(1);
    }
}

/// Where logs and the journal live.
/// * Service / elevated: %ProgramData%\OTX.GNG, with a protected DACL.
/// * Development console without elevation: %LOCALAPPDATA%\OTX.GNG\dev.
fn data_dir(service_mode: bool) -> anyhow::Result<PathBuf> {
    if service_mode || security::is_elevated() {
        let base = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        let dir = base.join("OTX.GNG");
        security::secure_directory(&dir)?;
        Ok(dir)
    } else {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .ok_or_else(|| anyhow::anyhow!("LOCALAPPDATA not set"))?;
        let dir = base.join("OTX.GNG").join("dev");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

/// Daily files `logs/core.YYYY-MM-DD.log`, the last `KEPT_LOG_FILES` kept (3.5). Logs hold no
/// secrets (no tokens or keys ever reach the Core) and user names in paths are redacted.
const KEPT_LOG_FILES: usize = 7;

fn log_file(dir: &std::path::Path) -> Result<tracing_appender::rolling::RollingFileAppender, tracing_appender::rolling::InitError> {
    tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("core")
        .filename_suffix("log")
        .max_log_files(KEPT_LOG_FILES)
        .build(dir.join("logs"))
}

fn init_logging(dir: &std::path::Path, to_stdout: bool) -> tracing_appender::non_blocking::WorkerGuard {
    use tracing_subscriber::prelude::*;
    let file = log_file(dir);
    // A log folder that cannot be written must not stop the Core: log to nowhere instead.
    let (writer, guard) = match file {
        Ok(f) => tracing_appender::non_blocking(Box::new(f) as Box<dyn std::io::Write + Send>),
        Err(e) => {
            eprintln!("logging disabled: {e}");
            tracing_appender::non_blocking(Box::new(std::io::sink()) as Box<dyn std::io::Write + Send>)
        }
    };
    let filter = tracing_subscriber::EnvFilter::try_from_env("OTX_LOG").unwrap_or_else(|_| "info".into());
    let file_layer = tracing_subscriber::fmt::layer().with_ansi(false).with_writer(writer);
    let stdout_layer = to_stdout.then(|| tracing_subscriber::fmt::layer().with_target(false));
    tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stdout_layer)
        .init();
    guard
}

/// Shared startup: open the journal, run the watchdog recovery, build state.
fn build_state(mode: CoreMode, flags: Flags, dir: PathBuf) -> anyhow::Result<Arc<CoreState>> {
    let core_dir = std::env::current_exe()?.parent().map(PathBuf::from).unwrap_or_default();
    crate::selfmetrics::mark_start();
    // Before anything else runs: remove every privilege the Core does not use (3.5).
    match security::drop_privileges() {
        Ok(removed) => {
            tracing::info!(?removed, kept = ?security::held_privileges().unwrap_or_default(), "privileges removed from the Core token")
        }
        Err(e) => tracing::error!(error = %e, "could not drop privileges"),
    }
    let mut journal = Journal::open(&dir)?;
    let reverter = SystemReverter { dry_run: flags.dry_run };
    let recovered = journal.recover(&reverter)?;
    if recovered > 0 {
        tracing::warn!(recovered, "watchdog reverted session changes left from a previous session");
    }
    let elevated = security::is_elevated();
    tracing::info!(?mode, dev = flags.dev, safe_mode = flags.safe_mode, dry_run = flags.dry_run, elevated, data = %security::redact(&dir.display().to_string()), "OTX.GNG Core {} starting", env!("CARGO_PKG_VERSION"));
    if flags.dev {
        tracing::warn!("DEV MODE: any process in an interactive session may connect. Never use --dev on a normal install.");
    }
    Ok(Arc::new(CoreState::new(
        mode,
        flags.dev,
        flags.safe_mode,
        flags.dry_run,
        elevated,
        core_dir,
        dir,
        recovered,
        journal,
    )))
}

fn run_console(flags: Flags) -> anyhow::Result<()> {
    let dir = data_dir(false)?;
    let _guard = init_logging(&dir, true);
    let state = build_state(CoreMode::Console, flags, dir)?;
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async move {
        let (tx, rx) = watch::channel(false);
        tokio::spawn(async move {
            let _ = tokio::signal::ctrl_c().await;
            let _ = tx.send(true);
        });
        server::serve(state, rx).await
    })
}

fn revert_all(include_kept: bool) -> anyhow::Result<()> {
    let dir = data_dir(true)?;
    let _guard = init_logging(&dir, true);
    let mut j = Journal::open(&dir)?;
    let (ok, failed) = j.revert_where(&SystemReverter { dry_run: false }, |e| {
        include_kept || e.scope.reverted_by_default()
    })?;
    println!(
        "Reverted {ok} change(s); {failed} failed (see the log in {}).",
        dir.join("logs").display()
    );
    Ok(())
}

/// For the uninstaller's question: the repairs and user choices that are kept by default
/// (Step 1 policy), one title per line, at most `KEPT_SHOWN` lines. Prints nothing when none.
fn kept() -> anyhow::Result<()> {
    // Read-only: never create or re-secure the data folder just to list what is kept.
    let dir = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join("OTX.GNG");
    if !dir.is_dir() {
        return Ok(());
    }
    let j = Journal::open(&dir)?;
    print!("{}", kept_summary(j.entries()));
    Ok(())
}

/// The installer's message box string is capped at NSIS_MAX_STRLEN (1024): 8 lines of at most
/// 60 characters plus the "and N more" line stay well under it with the surrounding text.
const KEPT_SHOWN: usize = 8;
const KEPT_LINE_CHARS: usize = 60;

fn kept_summary(entries: &[journal::Entry]) -> String {
    let kept: Vec<&journal::Entry> = entries.iter().filter(|e| !e.scope.reverted_by_default()).collect();
    let mut out = String::new();
    for e in kept.iter().take(KEPT_SHOWN) {
        // One line each; control characters would break the installer's message box.
        let title: String = e.title.chars().filter(|c| !c.is_control()).take(KEPT_LINE_CHARS).collect();
        out.push_str(&format!("- {title}\r\n"));
    }
    if kept.len() > KEPT_SHOWN {
        out.push_str(&format!("- and {} more\r\n", kept.len() - KEPT_SHOWN));
    }
    out
}

/// Uninstaller step after `revert-all`: removes any OTX.GNG firewall rule or QoS policy still
/// present (for example after a lost journal). OTX.GNG creates no scheduled tasks of its own;
/// startup items it turned off are user choices and follow the uninstall policy (D-v3-30).
fn cleanup() -> anyhow::Result<()> {
    let (rules, policies) = shaper::sweep();
    println!("Removed {rules} leftover firewall rule(s) and {policies} QoS policy(ies).");
    Ok(())
}

mod service {
    //! Windows service host (Service Control Manager integration).
    use super::*;
    use std::ffi::OsString;
    use std::time::Duration;
    use windows_service::service::{ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType};
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
    use windows_service::{define_windows_service, service_dispatcher};

    define_windows_service!(ffi_service_main, service_main);

    pub fn run() -> anyhow::Result<()> {
        service_dispatcher::start(SERVICE_NAME, ffi_service_main)?;
        Ok(())
    }

    fn service_main(_args: Vec<OsString>) {
        if let Err(e) = run_service() {
            tracing::error!(error = %e, "service failed");
        }
    }

    fn run_service() -> anyhow::Result<()> {
        use windows_service::service::{PowerEventParam, SessionChangeReason};
        let (tx, rx) = watch::channel(false);
        // The handler runs on the SCM's thread; the state exists only after start-up finishes.
        let shared: Arc<std::sync::OnceLock<Arc<CoreState>>> = Arc::default();
        let st = shared.clone();
        let event = move |ev: lifecycle::Event| {
            if let Some(state) = st.get() {
                lifecycle::handle(state, ev);
            }
        };
        // Stop and shutdown: the handler only records why and wakes the main thread, which
        // reports STOP_PENDING and then reverts (Windows waits up to the preshutdown timeout).
        let stopping: Arc<std::sync::Mutex<Option<lifecycle::Event>>> = Arc::default();
        let why = stopping.clone();
        let handler = move |c: ServiceControl| match c {
            ServiceControl::Stop | ServiceControl::Preshutdown | ServiceControl::Shutdown => {
                why.lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .get_or_insert(if c == ServiceControl::Stop {
                        lifecycle::Event::Stop
                    } else {
                        lifecycle::Event::Preshutdown
                    });
                let _ = tx.send(true);
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::SessionChange(p) if p.reason == SessionChangeReason::SessionLogoff => {
                event(lifecycle::Event::SignOut);
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::PowerEvent(PowerEventParam::ResumeAutomatic) => {
                event(lifecycle::Event::Resume);
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate | ServiceControl::SessionChange(_) | ServiceControl::PowerEvent(_) => {
                ServiceControlHandlerResult::NoError
            }
            _ => ServiceControlHandlerResult::NotImplemented,
        };
        let status = service_control_handler::register(SERVICE_NAME, handler)?;
        let set = |state: ServiceState, accept: ServiceControlAccept, code: u32| {
            status.set_service_status(ServiceStatus {
                service_type: ServiceType::OWN_PROCESS,
                current_state: state,
                controls_accepted: accept,
                exit_code: ServiceExitCode::Win32(code),
                checkpoint: 0,
                wait_hint: Duration::from_secs(15),
                process_id: None,
            })
        };
        set(ServiceState::StartPending, ServiceControlAccept::empty(), 0)?;

        // A failed start-up must still tell the SCM the service stopped (review finding).
        let started = (|| {
            let dir = data_dir(true)?;
            let guard = init_logging(&dir, false);
            let flags = Flags {
                dev: false,
                safe_mode: std::env::var("OTX_SAFE_MODE").map(|v| v == "1").unwrap_or(false),
                dry_run: false,
            };
            anyhow::Ok((build_state(CoreMode::Service, flags, dir)?, guard))
        })();
        let (state, _guard) = match started {
            Ok(s) => s,
            Err(e) => {
                tracing::error!(error = %e, "start-up failed");
                set(ServiceState::Stopped, ServiceControlAccept::empty(), 1064)?; // ERROR_EXCEPTION_IN_SERVICE
                return Err(e);
            }
        };
        let _ = shared.set(state.clone());

        set(
            ServiceState::Running,
            ServiceControlAccept::STOP
                | ServiceControlAccept::PRESHUTDOWN
                | ServiceControlAccept::SHUTDOWN
                | ServiceControlAccept::SESSION_CHANGE
                | ServiceControlAccept::POWER_EVENT,
            0,
        )?;
        let rt = tokio::runtime::Runtime::new()?;
        let result = rt.block_on(server::serve(state.clone(), rx));
        if let Err(e) = &result {
            tracing::error!(error = %e, "pipe server stopped with an error");
        }
        set(ServiceState::StopPending, ServiceControlAccept::empty(), 0)?;
        let ev = stopping
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
            .unwrap_or(lifecycle::Event::Stop);
        lifecycle::handle(&state, ev);
        set(
            ServiceState::Stopped,
            ServiceControlAccept::empty(),
            if result.is_ok() { 0 } else { 1 },
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod log_tests {
    /// 3.5: logs rotate daily and old files are deleted beyond the limit.
    #[test]
    fn logs_rotate_and_keep_a_bounded_number_of_files() {
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        let logs = d.path().join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        // Ten old daily files from earlier runs.
        for day in 1..=10 {
            std::fs::write(logs.join(format!("core.2026-01-{day:02}.log")), "old").unwrap();
        }
        let mut f = super::log_file(d.path()).unwrap();
        f.write_all(
            b"hello
",
        )
        .unwrap();
        f.flush().unwrap();
        let files: Vec<_> = std::fs::read_dir(&logs)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        assert!(files.iter().all(|n| n.starts_with("core.") && n.ends_with(".log")), "{files:?}");
        assert!(files.len() <= super::KEPT_LOG_FILES, "kept {} files: {files:?}", files.len());
    }
}

#[cfg(test)]
mod uninstall_tests {
    use crate::journal::{ChangeScope, Entry, RevertOp};

    fn entry(title: &str, scope: ChangeScope) -> Entry {
        Entry {
            id: title.into(),
            created_unix: 0,
            title: title.into(),
            detail: String::new(),
            scope,
            revert: RevertOp::Marker { note: String::new() },
        }
    }

    /// The uninstaller lists only what it keeps by default, one clean line each, capped.
    #[test]
    fn kept_summary_lists_repairs_and_choices_only() {
        let mut es = vec![
            entry("Game DVR off", ChangeScope::Persistent),
            entry("Session priority", ChangeScope::Session),
            entry("Refresh rate set to 144 Hz", ChangeScope::Repair),
            entry("Startup: Spotify\noff", ChangeScope::UserChoice),
        ];
        let s = super::kept_summary(&es);
        assert_eq!(s, "- Refresh rate set to 144 Hz\r\n- Startup: Spotifyoff\r\n");
        assert_eq!(super::kept_summary(&es[..2]), "");
        for i in 0..20 {
            es.push(entry(&format!("Repair {i}"), ChangeScope::Repair));
        }
        let s = super::kept_summary(&es);
        assert_eq!(s.lines().count(), super::KEPT_SHOWN + 1);
        assert!(s.ends_with("- and 14 more\r\n"), "{s}");
        es.insert(0, entry(&"x".repeat(500), ChangeScope::Repair));
        let s = super::kept_summary(&es);
        assert!(s.len() < 700, "{} bytes", s.len());
        assert!(s.lines().next().unwrap().chars().count() <= super::KEPT_LINE_CHARS + 2);
    }
}
