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

/// The DPC/ISR session of PC Checkup's deep check.
pub const LATENCY: &str = "OTX.GNG Latency";

/// Per-routine DPC/ISR stats. `delta` = event time minus start time, both in 100 ns units, plus a
/// constant offset between ETW's FILETIME conversion and the raw QPC start (removed later).
#[derive(Default, Clone, Copy)]
pub struct RoutineStats {
    pub max_delta: i64,
    pub sum_delta: i64,
    pub count: u64,
}

/// Maps routine addresses to drivers and removes the clock offset. The shortest call seen is
/// taken as zero length, so every duration is at most that shortest call's length too high.
pub fn aggregate(
    routines: &std::collections::HashMap<u64, RoutineStats>,
    min_delta: i64,
    drivers: &[(u64, String)],
) -> Vec<otx_checkup::DriverLatency> {
    let mut bases: Vec<&(u64, String)> = drivers.iter().collect();
    bases.sort_by_key(|d| d.0);
    let mut per: std::collections::BTreeMap<String, (f64, f64)> = Default::default();
    for (&addr, st) in routines {
        let name = match bases.partition_point(|d| d.0 <= addr) {
            0 => "unknown".to_string(),
            i => bases[i - 1].1.clone(),
        };
        let max_us = (st.max_delta - min_delta) as f64 / 10.0;
        let total_ms = (st.sum_delta - min_delta * st.count as i64) as f64 / 10_000.0;
        let e = per.entry(name).or_insert((0.0, 0.0));
        e.0 = e.0.max(max_us);
        e.1 += total_ms;
    }
    let mut out: Vec<_> = per
        .into_iter()
        .map(|(driver, (max_us, total_ms))| otx_checkup::DriverLatency { driver, max_us, total_ms })
        .collect();
    out.sort_by(|a, b| b.max_us.total_cmp(&a.max_us));
    out.truncate(10);
    out
}

/// Loaded kernel drivers: (base address, file name). Needs the Core's elevation.
fn kernel_drivers() -> Vec<(u64, String)> {
    use windows::Win32::System::ProcessStatus::{EnumDeviceDrivers, GetDeviceDriverBaseNameW};
    let mut bases = vec![std::ptr::null_mut::<core::ffi::c_void>(); 1024];
    let mut needed = 0u32;
    // SAFETY: the buffer holds `bases.len()` pointers, as passed in bytes.
    if unsafe { EnumDeviceDrivers(bases.as_mut_ptr(), (bases.len() * std::mem::size_of::<usize>()) as u32, &mut needed) }.is_err() {
        return Vec::new();
    }
    bases.truncate((needed as usize / std::mem::size_of::<usize>()).min(1024));
    bases
        .into_iter()
        .filter(|b| !b.is_null())
        .map(|b| {
            let mut name = [0u16; 260];
            // SAFETY: `b` came from EnumDeviceDrivers; `name` is a valid buffer.
            let n = unsafe { GetDeviceDriverBaseNameW(b, &mut name) } as usize;
            (b as u64, String::from_utf16_lossy(&name[..n.min(260)]))
        })
        .collect()
}

/// PC Checkup deep check (Step 7 I, Experimental): a passive kernel trace of DPC and ISR
/// execution times. It changes nothing; the session stops when the time is up.
pub fn dpc_trace(seconds: u32) -> otx_checkup::LatencyFacts {
    let drivers = match dpc_trace_inner(seconds) {
        Ok(d) => d,
        Err(e) => {
            return otx_checkup::LatencyFacts {
                ran: false,
                error: Some(e),
                seconds,
                drivers: Vec::new(),
            }
        }
    };
    otx_checkup::LatencyFacts {
        ran: true,
        error: None,
        seconds,
        drivers,
    }
}

fn dpc_trace_inner(seconds: u32) -> Result<Vec<otx_checkup::DriverLatency>, String> {
    use ferrisetw::parser::{Parser, Pointer};
    use ferrisetw::provider::kernel_providers::{DPC_PROVIDER, INTERRUPT_PROVIDER};
    use ferrisetw::trace::KernelTrace;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use windows::Win32::System::Performance::QueryPerformanceFrequency;

    let mut freq = 0i64;
    // SAFETY: writes one i64.
    unsafe { QueryPerformanceFrequency(&mut freq) }.map_err(|e| e.to_string())?;
    if freq <= 0 {
        return Err("no performance counter".into());
    }
    // (stats, smallest delta, first delta). Deltas carry a huge constant offset (event times are
    // FILETIME, start times raw QPC), so each is stored relative to the first one seen.
    type Acc = (HashMap<u64, RoutineStats>, i64, Option<i64>);
    let acc: Arc<Mutex<Acc>> = Arc::new(Mutex::new((HashMap::new(), i64::MAX, None)));
    let sink = acc.clone();
    let cb = move |rec: &ferrisetw::EventRecord, loc: &ferrisetw::SchemaLocator| {
        // PerfInfo opcodes: 66 threaded DPC, 67 ISR, 68 DPC, 69 timer DPC.
        if !(66..=69).contains(&rec.opcode()) {
            return;
        }
        let Ok(schema) = loc.event_schema(rec) else { return };
        let p = Parser::create(rec, &schema);
        let (Ok(start), Ok(routine)) = (p.try_parse::<u64>("InitialTime"), p.try_parse::<Pointer>("Routine")) else {
            return;
        };
        let start_100ns = (start as i128 * 10_000_000 / freq as i128) as i64;
        let raw = rec.raw_timestamp().wrapping_sub(start_100ns);
        let mut g = sink.lock().unwrap_or_else(|e| e.into_inner());
        let delta = raw.wrapping_sub(*g.2.get_or_insert(raw));
        g.1 = g.1.min(delta);
        if g.0.len() < 50_000 || g.0.contains_key(&(*routine as u64)) {
            let st = g.0.entry(*routine as u64).or_default();
            st.max_delta = st.max_delta.max(delta);
            st.sum_delta = st.sum_delta.saturating_add(delta);
            st.count += 1;
        }
    };
    // Both flags belong to the PerfInfo provider: one provider carries the callback, the other
    // only adds its flag (events are dispatched by GUID, so a second callback would count twice).
    let start = || {
        KernelTrace::new()
            .named(LATENCY.to_string())
            .enable(
                ferrisetw::provider::Provider::kernel(&DPC_PROVIDER)
                    .add_callback(cb.clone())
                    .build(),
            )
            .enable(ferrisetw::provider::Provider::kernel(&INTERRUPT_PROVIDER).build())
            .start_and_process()
    };
    let trace = match start() {
        Ok(t) => t,
        Err(TraceError::EtwNativeError(ferrisetw::native::EvntraceNativeError::AlreadyExist)) => {
            let _ = ferrisetw::trace::stop_trace_by_name(LATENCY);
            start().map_err(|e| format!("could not start the trace: {e:?}"))?
        }
        Err(e) => return Err(format!("could not start the trace: {e:?}")),
    };
    std::thread::sleep(std::time::Duration::from_secs(seconds.into()));
    let _ = trace.stop();
    let g = acc.lock().unwrap_or_else(|e| e.into_inner());
    if g.0.is_empty() {
        return Ok(Vec::new());
    }
    Ok(aggregate(&g.0, g.1, &kernel_drivers()))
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

    #[test]
    fn dpc_aggregation_maps_drivers_and_removes_the_clock_offset() {
        use super::{aggregate, RoutineStats};
        let mut r = std::collections::HashMap::new();
        // Offset 5000 (100 ns units) on every delta; shortest call = offset.
        r.insert(
            0x1010,
            RoutineStats {
                max_delta: 5000 + 14_500,
                sum_delta: 2 * 5000 + 14_500 + 10,
                count: 2,
            },
        );
        r.insert(
            0x2020,
            RoutineStats {
                max_delta: 5000 + 3_000,
                sum_delta: 5000 + 3_000,
                count: 1,
            },
        );
        r.insert(
            0x2030,
            RoutineStats {
                max_delta: 5000 + 1_000,
                sum_delta: 5000 + 1_000,
                count: 1,
            },
        );
        r.insert(
            0x0005,
            RoutineStats {
                max_delta: 5000,
                sum_delta: 5000,
                count: 1,
            },
        );
        let drivers = vec![(0x2000, "dxgkrnl.sys".to_string()), (0x1000, "ndis.sys".to_string())];
        let v = aggregate(&r, 5000, &drivers);
        assert_eq!(v[0].driver, "ndis.sys");
        assert!((v[0].max_us - 1450.0).abs() < 1e-9);
        assert_eq!(v[1].driver, "dxgkrnl.sys");
        assert!((v[1].max_us - 300.0).abs() < 1e-9);
        assert!((v[1].total_ms - 0.4).abs() < 1e-9, "both dxgkrnl routines summed");
        assert_eq!(v[2].driver, "unknown");
    }
}
