//! ETW sessions the Core owns (MASTER_PROMPT Step 2): named, started only when a feature needs
//! them, and queried for lost events so they can be shown on Settings → Core service.

use ferrisetw::provider::Provider;
use ferrisetw::trace::{TraceError, UserTrace};
use otx_protocol::EtwSessionStats;

/// Per-app network bytes (Kernel-Network). Runs while a network page or a session asks for it.
pub const NETWORK: &str = "OTX.GNG Network";
/// Frame presentation (DXGI) of the game. Runs during captures, benchmarks and the Mini HUD.
pub const FRAMES: &str = "OTX.GNG Frames";

/// Starts a named real-time session. A session of the same name left behind by a crash is
/// stopped first (fixed names would otherwise fail with "already exists").
pub fn start(name: &str, provider: impl Fn() -> Provider) -> Result<UserTrace, String> {
    let attempt = || UserTrace::new().named(name.to_string()).enable(provider()).start_and_process();
    match attempt() {
        Ok(t) => Ok(t),
        Err(TraceError::EtwNativeError(ferrisetw::native::EvntraceNativeError::AlreadyExist)) => {
            tracing::warn!(name, "stale ETW session from an earlier run; restarting it");
            let _ = ferrisetw::trace::stop_trace_by_name(name);
            attempt().map_err(|e| format!("could not start {name}: {e:?}"))
        }
        Err(e) => Err(format!("could not start {name}: {e:?}")),
    }
}

/// Lost-event counters of a running session (`ControlTraceW` with EVENT_TRACE_CONTROL_QUERY).
/// `None` when the session is not running.
/// Source: https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-controltracew
pub fn stats(name: &str) -> EtwSessionStats {
    use windows::core::HSTRING;
    use windows::Win32::System::Diagnostics::Etw::{
        ControlTraceW, CONTROLTRACE_HANDLE, EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_PROPERTIES, WNODE_FLAG_TRACED_GUID,
    };
    // Properties plus room for the logger and log-file names that Windows copies back.
    const NAMES: usize = 2 * 1024 * 2;
    #[repr(C)]
    struct Buf {
        props: EVENT_TRACE_PROPERTIES,
        names: [u8; NAMES],
    }
    let mut buf = Buf {
        props: EVENT_TRACE_PROPERTIES::default(),
        names: [0; NAMES],
    };
    buf.props.Wnode.BufferSize = std::mem::size_of::<Buf>() as u32;
    buf.props.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    buf.props.LoggerNameOffset = std::mem::size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    buf.props.LogFileNameOffset = (std::mem::size_of::<EVENT_TRACE_PROPERTIES>() + NAMES / 2) as u32;
    // SAFETY: `buf` is large enough for the properties and both names, as declared in BufferSize.
    let err = unsafe {
        ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            &HSTRING::from(name),
            &mut buf.props,
            EVENT_TRACE_CONTROL_QUERY,
        )
    };
    let running = err.is_ok();
    EtwSessionStats {
        name: name.to_string(),
        running,
        events_lost: if running { buf.props.EventsLost } else { 0 },
        buffers_lost: if running {
            buf.props.RealTimeBuffersLost + buf.props.LogBuffersLost
        } else {
            0
        },
    }
}

#[cfg(test)]
mod tests {
    /// Read-only: querying a session that does not exist reports "not running".
    #[test]
    fn missing_session_is_not_running() {
        let s = super::stats("OTX.GNG test session that does not exist");
        assert!(!s.running);
        assert_eq!((s.events_lost, s.buffers_lost), (0, 0));
    }
}
