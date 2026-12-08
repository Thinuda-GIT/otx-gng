//! Sensors without drivers (MASTER_PROMPT Step 9). Read-only.
//!
//! - GPU: `D3DKMTQueryAdapterInfo` with `KMTQAITYPE_ADAPTERPERFDATA` (62), `_ADAPTERPERFDATA_CAPS`
//!   (63) and `KMTQAITYPE_NODEPERFDATA` (61). Temperature is in tenths of °C, power in tenths of a
//!   percent, frequencies in Hz. Drivers that don't report a value leave it 0.
//!   https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdata
//!   https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdatacaps
//!   https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_node_perfdata
//! - CPU: PDH "Processor Information" — `Processor Frequency` (base MHz), `% Processor Performance`
//!   (effective = base × performance / 100), `% Performance Limit` and `Performance Limit Flags`.
//!   Names checked with `typeperf -q "Processor Information"` on Windows 11 24H2/25H2.
//! - CPU temperature: no driver ships with OTX.GNG (rule 3.1.3); see `bridge`.

use otx_protocol::{CpuSensors, GpuSensors};

/// One adapter's raw driver data (only what the parser needs).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GpuRaw {
    pub name: String,
    /// (memory Hz, max memory Hz, fan RPM, power ‰, temperature d°C); None when the query failed.
    pub perf: Option<(u64, u64, u32, u32, u32)>,
    /// (max fan RPM, max temperature d°C, warning temperature d°C).
    pub caps: Option<(u32, u32, u32)>,
    /// (frequency Hz, max frequency Hz) per engine node.
    pub nodes: Vec<(u64, u64)>,
}

fn mhz(hz: u64) -> Option<f32> {
    // Above 100 GHz is garbage, not a clock.
    (hz > 0 && hz < 100_000_000_000).then(|| (hz as f64 / 1e6) as f32)
}

fn deci_c(v: u32) -> Option<f32> {
    // 0 = not reported; above 150 °C is not a real reading.
    (v > 0 && v <= 1500).then(|| v as f32 / 10.0)
}

/// Driver data → what OTX shows. Zero means "not reported", except a fan at 0 RPM when the
/// driver reports a maximum (zero-RPM fan mode).
pub fn gpu_from(raw: &GpuRaw) -> GpuSensors {
    let (mem, mem_max, fan, power, temp) = raw.perf.unwrap_or_default();
    let (fan_max, tmax, twarn) = raw.caps.unwrap_or_default();
    let fan_max = (fan_max > 0 && fan_max < 50_000).then_some(fan_max);
    let fastest = raw
        .nodes
        .iter()
        .filter_map(|n| mhz(n.0))
        .fold(None, |a: Option<f32>, f| Some(a.map_or(f, |a| a.max(f))));
    let max = raw
        .nodes
        .iter()
        .filter_map(|n| mhz(n.1))
        .fold(None, |a: Option<f32>, f| Some(a.map_or(f, |a| a.max(f))));
    GpuSensors {
        name: raw.name.clone(),
        temperature_c: deci_c(temp),
        temperature_max_c: deci_c(tmax),
        temperature_warning_c: deci_c(twarn),
        fan_rpm: if raw.perf.is_some() && (fan > 0 || fan_max.is_some()) && fan < 50_000 {
            Some(fan)
        } else {
            None
        },
        fan_max_rpm: fan_max,
        power_pct: (power > 0 && power <= 2000).then(|| power as f32 / 10.0),
        memory_clock_mhz: mhz(mem),
        memory_max_mhz: mhz(mem_max),
        engine_clock_mhz: fastest,
        engine_max_mhz: max,
    }
}

/// True when the driver reported nothing useful at all.
pub fn gpu_empty(g: &GpuSensors) -> bool {
    g.temperature_c.is_none()
        && g.fan_rpm.is_none()
        && g.power_pct.is_none()
        && g.memory_clock_mhz.is_none()
        && g.engine_clock_mhz.is_none()
}

/// PDH values → CPU clocks. `cores` are ("0,3", % performance) instance pairs.
pub fn cpu_from(
    base_mhz: Option<f64>,
    perf_pct: Option<f64>,
    limit_pct: Option<f64>,
    flags: Option<f64>,
    cores: &[(String, f64)],
) -> CpuSensors {
    let base = base_mhz.filter(|b| *b > 100.0 && *b < 20_000.0);
    let eff = |p: f64| base.map(|b| (b * p / 100.0) as f32).filter(|v| *v > 0.0 && *v < 20_000.0);
    let mut per: Vec<(u32, u32, f32)> = cores
        .iter()
        .filter_map(|(inst, p)| {
            let (g, c) = inst.split_once(',')?;
            Some((g.parse().ok()?, c.parse().ok()?, eff(*p)?))
        })
        .collect();
    per.sort_by_key(|x| (x.0, x.1));
    CpuSensors {
        base_mhz: base.map(|b| b as f32),
        effective_mhz: perf_pct.and_then(eff),
        per_core_mhz: per.into_iter().map(|x| x.2).collect(),
        performance_limit_pct: limit_pct.filter(|l| (0.0..=100.0).contains(l)).map(|l| l as f32),
        limit_flags: flags.filter(|f| *f >= 0.0).map(|f| f as u32),
    }
}

/* ---------------- Windows ---------------- */

pub mod win {
    use super::*;
    use windows::Wdk::Graphics::Direct3D::*;

    fn query<T>(h: u32, kind: KMTQUERYADAPTERINFOTYPE, data: &mut T) -> bool {
        let mut q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: h,
            Type: kind,
            pPrivateDriverData: (data as *mut T).cast(),
            PrivateDriverDataSize: std::mem::size_of::<T>() as u32,
        };
        unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok()
    }

    /// Hardware adapters (software renderers are skipped), read once each call.
    pub fn gpus() -> Vec<GpuRaw> {
        let mut e = D3DKMT_ENUMADAPTERS2::default();
        if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_err() || e.NumAdapters == 0 {
            return vec![];
        }
        let mut list = vec![D3DKMT_ADAPTERINFO::default(); e.NumAdapters as usize];
        e.pAdapters = list.as_mut_ptr();
        if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_err() {
            return vec![];
        }
        list.truncate(e.NumAdapters as usize);
        let mut out = Vec::new();
        for a in &list {
            let h = a.hAdapter;
            let mut kind = D3DKMT_ADAPTERTYPE::default();
            // Bits: 0 RenderSupported, 2 SoftwareDevice (d3dkmthk.h D3DKMT_ADAPTERTYPE).
            let software = query(h, KMTQAITYPE_ADAPTERTYPE, &mut kind) && {
                let v = unsafe { kind.Anonymous.Value };
                v & 0x4 != 0 || v & 0x1 == 0
            };
            if !software {
                let mut reg = D3DKMT_ADAPTERREGISTRYINFO::default();
                let name = if query(h, KMTQAITYPE_ADAPTERREGISTRYINFO, &mut reg) {
                    let end = reg.AdapterString.iter().position(|&c| c == 0).unwrap_or(260);
                    String::from_utf16_lossy(&reg.AdapterString[..end]).trim().to_string()
                } else {
                    String::new()
                };
                let mut perf = D3DKMT_ADAPTER_PERFDATA::default();
                let perf = query(h, KMTQAITYPE_ADAPTERPERFDATA, &mut perf).then_some((
                    perf.MemoryFrequency,
                    perf.MaxMemoryFrequency,
                    perf.FanRPM,
                    perf.Power,
                    perf.Temperature,
                ));
                let mut caps = D3DKMT_ADAPTER_PERFDATACAPS::default();
                let caps = query(h, KMTQAITYPE_ADAPTERPERFDATA_CAPS, &mut caps).then_some((
                    caps.MaxFanRPM,
                    caps.TemperatureMax,
                    caps.TemperatureWarning,
                ));
                let mut nodes = Vec::new();
                for ordinal in 0..64 {
                    let mut n = D3DKMT_NODE_PERFDATA {
                        NodeOrdinal: ordinal,
                        ..Default::default()
                    };
                    if !query(h, KMTQAITYPE_NODEPERFDATA, &mut n) {
                        break;
                    }
                    nodes.push((n.Frequency, n.MaxFrequency));
                }
                out.push(GpuRaw { name, perf, caps, nodes });
            }
            let close = D3DKMT_CLOSEADAPTER { hAdapter: h };
            let _ = unsafe { D3DKMTCloseAdapter(&close) };
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_values_are_scaled_and_zero_means_not_reported() {
        let g = gpu_from(&GpuRaw {
            name: "GPU".into(),
            perf: Some((8_001_000_000, 9_001_000_000, 1650, 734, 652)),
            caps: Some((3200, 870, 830)),
            nodes: vec![(1_890_000_000, 2_520_000_000), (0, 0), (405_000_000, 1_200_000_000)],
        });
        assert_eq!(g.temperature_c, Some(65.2));
        assert_eq!((g.temperature_max_c, g.temperature_warning_c), (Some(87.0), Some(83.0)));
        assert_eq!((g.fan_rpm, g.fan_max_rpm), (Some(1650), Some(3200)));
        assert_eq!(g.power_pct, Some(73.4));
        assert_eq!(g.memory_clock_mhz, Some(8001.0));
        assert_eq!((g.engine_clock_mhz, g.engine_max_mhz), (Some(1890.0), Some(2520.0)));
        assert!(!gpu_empty(&g));

        // A driver that reports nothing: every value is "not reported".
        let none = gpu_from(&GpuRaw {
            name: "Old GPU".into(),
            perf: Some((0, 0, 0, 0, 0)),
            caps: None,
            nodes: vec![],
        });
        assert!(gpu_empty(&none) && none.fan_rpm.is_none() && none.temperature_max_c.is_none());
        // Queries that failed outright.
        assert!(gpu_empty(&gpu_from(&GpuRaw::default())));
    }

    #[test]
    fn zero_rpm_fans_and_garbage_values() {
        // Fan stopped (zero-RPM mode) is a real 0 when the driver reports a maximum.
        let g = gpu_from(&GpuRaw {
            perf: Some((0, 0, 0, 0, 450)),
            caps: Some((3000, 0, 0)),
            ..Default::default()
        });
        assert_eq!(g.fan_rpm, Some(0));
        // Nonsense: 500 °C, power 900 %, 4 billion RPM.
        let bad = gpu_from(&GpuRaw {
            perf: Some((u64::MAX, 0, u32::MAX, 9000, 5000)),
            caps: Some((u32::MAX, 0, 0)),
            ..Default::default()
        });
        assert!(gpu_empty(&bad), "{bad:?}");
    }

    #[test]
    fn cpu_effective_clock_from_base_and_performance() {
        let cores = vec![
            ("0,1".to_string(), 140.0),
            ("0,0".to_string(), 136.0),
            ("0,_Total".to_string(), 138.0),
            ("_Total".to_string(), 138.0),
        ];
        let c = cpu_from(Some(3201.0), Some(136.0), Some(100.0), Some(0.0), &cores);
        assert_eq!(c.base_mhz, Some(3201.0));
        assert!((c.effective_mhz.unwrap() - 4353.36).abs() < 0.1);
        assert_eq!(c.per_core_mhz.len(), 2);
        assert!(c.per_core_mhz[0] < c.per_core_mhz[1], "sorted by core number");
        assert_eq!((c.performance_limit_pct, c.limit_flags), (Some(100.0), Some(0)));
        // Counters missing: nothing is invented.
        let none = cpu_from(None, Some(130.0), None, None, &cores);
        assert!(none.effective_mhz.is_none() && none.per_core_mhz.is_empty());
    }

    /// Read-only on this PC: prints what the driver reports (no assertion on values).
    #[test]
    fn reads_gpu_sensors_read_only() {
        for raw in win::gpus() {
            let g = gpu_from(&raw);
            assert!(!g.name.contains('\0'));
            eprintln!("{g:?} nodes={}", raw.nodes.len());
        }
    }
}

/// Optional Sensor bridge (Step 9, off by default, read-only). LibreHardwareMonitor's own
/// "Remote web server" (Options → Remote web server → Run) serves its sensor tree at
/// `http://localhost:<port>/data.json` (default port 8085). OTX.GNG only connects to 127.0.0.1,
/// never sends credentials, and never installs or starts the tool or its driver.
/// HWiNFO's shared memory is held back: its interface headers are proprietary and the layout
/// is only known from reverse engineering (rule 2.5), and it is a paid feature.
pub mod bridge {
    use otx_protocol::BridgeReading;
    use serde_json::Value;

    fn number(v: &Value) -> Option<f32> {
        let s = v.as_str()?;
        let t: String = s
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',' || *c == '-')
            .collect();
        t.replace(',', ".").parse().ok()
    }

    fn walk<'a>(n: &'a Value, out: &mut Vec<&'a Value>) {
        if n.get("SensorId").is_some() {
            out.push(n);
        }
        if let Some(c) = n.get("Children").and_then(Value::as_array) {
            for x in c {
                walk(x, out);
            }
        }
    }

    /// CPU package temperature and power from LibreHardwareMonitor's data.json.
    pub fn parse_lhm(json: &str) -> Option<BridgeReading> {
        let root: Value = serde_json::from_str(json).ok()?;
        let mut sensors = Vec::new();
        walk(&root, &mut sensors);
        let cpu = |kind: &str| -> Vec<(&str, f32)> {
            sensors
                .iter()
                .filter_map(|s| {
                    let id = s.get("SensorId")?.as_str()?.to_ascii_lowercase();
                    let is_cpu = id.starts_with("/intelcpu/") || id.starts_with("/amdcpu/") || id.starts_with("/cpu/");
                    (is_cpu && id.contains(&format!("/{kind}/"))).then_some(())?;
                    Some((s.get("Text")?.as_str()?, number(s.get("Value")?)?))
                })
                .collect()
        };
        let pick = |v: Vec<(&str, f32)>, plausible: fn(f32) -> bool| -> Option<f32> {
            let v: Vec<_> = v.into_iter().filter(|x| plausible(x.1)).collect();
            let named = ["CPU Package", "Package", "Core (Tctl/Tdie)", "Core (Tctl)", "Tdie"];
            named
                .iter()
                .find_map(|n| v.iter().find(|x| x.0.eq_ignore_ascii_case(n)).map(|x| x.1))
                .or_else(|| v.iter().map(|x| x.1).reduce(f32::max))
        };
        let temp = pick(cpu("temperature"), |t| t > 0.0 && t < 125.0);
        let power = pick(cpu("power"), |p| p > 0.0 && p < 1000.0);
        (temp.is_some() || power.is_some()).then(|| BridgeReading {
            source: "LibreHardwareMonitor".into(),
            cpu_temperature_c: temp,
            cpu_package_power_w: power,
        })
    }

    fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
        hay.windows(needle.len()).position(|w| w == needle)
    }

    fn body(resp: &[u8]) -> Result<String, String> {
        // Work on bytes: chunk sizes come from the other process and may cut through a
        // multi-byte character; text is decoded once at the end (no slicing panics).
        let split = find(resp, b"\r\n\r\n").ok_or("LibreHardwareMonitor sent an incomplete reply")?;
        let head = String::from_utf8_lossy(&resp[..split]);
        let rest = &resp[split + 4..];
        let status = head.lines().next().unwrap_or_default();
        if status.contains(" 401") {
            return Err("LibreHardwareMonitor's web server asks for a password; OTX.GNG doesn't send one. Turn off its authentication to use the bridge.".into());
        }
        if !status.contains(" 200") {
            return Err(format!("LibreHardwareMonitor replied {status}"));
        }
        if !head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
            return Ok(String::from_utf8_lossy(rest).into_owned());
        }
        // Chunked: size line, data, CRLF … 0.
        let mut out = Vec::new();
        let mut r = rest;
        while let Some(eol) = find(r, b"\r\n") {
            let size = std::str::from_utf8(&r[..eol]).map_err(|_| "bad chunk")?;
            let n = usize::from_str_radix(size.trim(), 16).map_err(|_| "bad chunk")?;
            let after = &r[eol + 2..];
            if n == 0 || after.len() < n {
                break;
            }
            out.extend_from_slice(&after[..n]);
            r = &after[n..];
            while r.starts_with(b"\r\n") {
                r = &r[2..];
            }
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// Reads data.json from LibreHardwareMonitor on this PC (127.0.0.1 only, 1 s timeout).
    pub fn read_lhm(port: u16) -> Result<BridgeReading, String> {
        use std::io::{Read, Write};
        use std::time::Duration;
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let mut s = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(500)).map_err(|_| {
            format!("LibreHardwareMonitor isn't answering on port {port}. Start it and turn on Options → Remote web server → Run.")
        })?;
        s.set_read_timeout(Some(Duration::from_secs(1))).map_err(|e| e.to_string())?;
        s.write_all(format!("GET /data.json HTTP/1.0\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n").as_bytes())
            .map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        let _ = s.take(8 * 1024 * 1024).read_to_end(&mut buf);
        parse_lhm(&body(&buf)?).ok_or_else(|| "LibreHardwareMonitor reports no CPU temperature or power".into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        const SAMPLE: &str = r#"{"id":0,"Text":"Sensor","Children":[{"id":1,"Text":"PC","Children":[
          {"id":2,"Text":"AMD Ryzen 7 7840HS","Children":[
            {"id":3,"Text":"Temperatures","Children":[
              {"id":4,"Text":"Core (Tctl/Tdie)","Value":"71,3 °C","Type":"Temperature","SensorId":"/amdcpu/0/temperature/2","Children":[]},
              {"id":5,"Text":"CCD1 (Tdie)","Value":"68.0 °C","Type":"Temperature","SensorId":"/amdcpu/0/temperature/3","Children":[]}]},
            {"id":6,"Text":"Powers","Children":[
              {"id":7,"Text":"Package","Value":"35.2 W","Type":"Power","SensorId":"/amdcpu/0/power/0","Children":[]}]}]},
          {"id":8,"Text":"NVIDIA GeForce","Children":[
            {"id":9,"Text":"GPU Core","Value":"60.0 °C","Type":"Temperature","SensorId":"/gpu-nvidia/0/temperature/0","Children":[]}]}]}]}"#;

        #[test]
        fn parses_cpu_package_values_only() {
            let r = parse_lhm(SAMPLE).unwrap();
            assert_eq!(r.cpu_temperature_c, Some(71.3), "Tctl/Tdie wins; comma decimals parse");
            assert_eq!(r.cpu_package_power_w, Some(35.2));
            assert_eq!(r.source, "LibreHardwareMonitor");
            // GPU-only or broken data is not a CPU reading.
            assert!(parse_lhm(r#"{"Children":[{"Text":"GPU Core","Value":"60 °C","SensorId":"/gpu-nvidia/0/temperature/0"}]}"#).is_none());
            assert!(parse_lhm("not json").is_none());
            assert!(parse_lhm(r#"{"Children":[{"Text":"Package","Value":"900 °C","SensorId":"/intelcpu/0/temperature/0"}]}"#).is_none());
        }

        #[test]
        fn http_replies() {
            let ok = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"a\":1}";
            assert_eq!(body(ok).unwrap(), "{\"a\":1}");
            let chunked = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\n{\"a\"\r\n3\r\n:1}\r\n0\r\n\r\n";
            assert_eq!(body(chunked).unwrap(), "{\"a\":1}");
            assert!(body(b"HTTP/1.1 401 Unauthorized\r\n\r\n").unwrap_err().contains("password"));
            // A chunk boundary inside a multi-byte character (é = C3 A9) must not panic.
            let split = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\n\xc3\r\n1\r\n\xa9\r\n0\r\n\r\n";
            assert_eq!(body(split).unwrap(), "\u{e9}");
            assert!(body(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffff\r\nx").is_ok());
            // Nothing listening on a closed port: a plain message, no panic.
            assert!(read_lhm(1).is_err());
        }
    }
}
