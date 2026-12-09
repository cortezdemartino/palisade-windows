#![cfg_attr(windows, windows_subsystem = "windows")]
use palisade_assist_guardian::{
    framing::{read_frame, write_frame},
    grant::{Expected, SignedGrant, decode, verify},
    guard::Watchdog,
};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::Write,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    sequence: u32,
    command: Command,
}
#[derive(Deserialize)]
#[serde(tag = "type", deny_unknown_fields, rename_all = "kebab-case")]
enum Command {
    Hello {
        protocol: String,
        version: u32,
        challenge: String,
    },
    Status,
    InspectLocalIce {
        ports: Vec<u16>,
    },
    VerifyGrant {
        signed: Box<SignedGrant>,
        issuer: String,
        expected: Box<Expected>,
    },
    Stop,
    Shutdown,
}
fn wall() -> Result<u64, &'static str> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "clock-invalid")?
        .as_millis()
        .try_into()
        .map_err(|_| "clock-invalid")
}
fn main() {
    if let Err(error) = run() {
        // Only fixed internal error codes, never input payloads, identities or keys.
        // The application/monitor may already be gone. A broken diagnostic
        // pipe must not panic and replace the deliberate fail-closed exit.
        let _ = writeln!(std::io::stderr().lock(), "guardian: {error}");
        std::process::exit(125)
    }
}
#[cfg(not(windows))]
fn run() -> Result<(), &'static str> {
    Err("windows-only")
}

#[cfg(windows)]
fn run() -> Result<(), &'static str> {
    use palisade_assist_guardian::windows::{lifecycle::NativeStop, parent::Parent};
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--build-info"] {
        palisade_assist_guardian::qualification::target()?;
        let mut value = serde_json::json!({"protocol":"palisade.assist.build","version":1,
            "origin":palisade_assist_guardian::qualification::ORIGIN,
            "namespace":palisade_assist_guardian::qualification::namespace()?,
            "issuerFingerprint":palisade_assist_guardian::qualification::issuer_pin()?,
            "nativeInput":false,"localYield":false,
            "compiledNativeInput":cfg!(feature="native-input"),
            "compiledNativeResources":cfg!(feature="native-resources"),
            "compiledSharedControl":cfg!(feature="native-shared-control"),
            "productionAssist":palisade_assist_guardian::qualification::production_assist(),
            "releaseIssuer":palisade_assist_guardian::qualification::production_assist()
                .then_some(palisade_assist_guardian::qualification::RELEASE_ISSUER_FINGERPRINT)});
        if cfg!(feature = "native-clipboard-extended") {
            value["compiledClipboardExtended"] = true.into();
        }
        if cfg!(feature = "native-file-transfer") {
            value["compiledFileTransfer"] = true.into();
        }
        return writeln!(std::io::stdout().lock(), "{value}").map_err(|_| "build-info-output");
    }
    if args.len() == 4 && ["--tree-endpoint", "--tree-endpoint-probe"].contains(&args[0].as_str()) {
        return palisade_assist_guardian::windows::process_monitor::run_endpoint(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[0] == "--tree-endpoint-probe",
            palisade_assist_guardian::windows::image::ImageManifest {
                filename: "Palisade-Assist.exe".into(),
                protocol: "palisade.assist.guardian".into(),
                version: 1,
                size: args[2].parse().map_err(|_| "helper-integrity")?,
                sha256: args[3].clone(),
            },
        );
    }
    if args.len() == 8
        && args[0] == "--endpoint-coordinator"
        && ["normal", "probe"].contains(&args[4].as_str())
    {
        return palisade_assist_guardian::windows::process_monitor::endpoint_coordinator(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[4] == "probe",
            args[2].parse().map_err(|_| "tree-handles")?,
            args[3].parse().map_err(|_| "tree-handles")?,
            args[5].parse().map_err(|_| "custody-handles")?,
            args[6].parse().map_err(|_| "custody-handles")?,
            args[7].parse().map_err(|_| "custody-handles")?,
        );
    }
    if args.len() == 2 && args[0] == "--custody-coordinator-probe" {
        return palisade_assist_guardian::windows::custody_probe::run_coordinator_probe(
            args[1].parse().map_err(|_| "invalid-parent")?,
        );
    }
    if args.len() == 5 && args[0] == "--custody-monitor-probe" {
        return palisade_assist_guardian::windows::custody_probe::run_monitor_probe(
            args[1].parse().map_err(|_| "invalid-parent")?,
            palisade_assist_guardian::windows::image::ImageManifest {
                filename: "Palisade-Assist.exe".into(),
                protocol: "palisade.assist.guardian".into(),
                version: 1,
                size: args[2].parse().map_err(|_| "helper-integrity")?,
                sha256: args[3].clone(),
            },
            &args[4],
        );
    }
    if args.len() == 2 && args[0] == "--custody-executor-probe" {
        return palisade_assist_guardian::windows::custody_probe::run_probe(
            args[1].parse().map_err(|_| "invalid-parent")?,
        );
    }
    if args.len() == 2 && args[0] == "--tree-stop-probe" {
        return palisade_assist_guardian::windows::process_monitor::stop_probe(
            args[1].parse().map_err(|_| "invalid-parent")?,
        );
    }
    if args.len() == 4 && ["--tree-live", "--tree-live-probe"].contains(&args[0].as_str()) {
        return palisade_assist_guardian::windows::process_monitor::run(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[0] == "--tree-live-probe",
            palisade_assist_guardian::windows::image::ImageManifest {
                filename: "Palisade-Assist.exe".into(),
                protocol: "palisade.assist.guardian".into(),
                version: 1,
                size: args[2].parse().map_err(|_| "helper-integrity")?,
                sha256: args[3].clone(),
            },
        );
    }
    if args.len() == 5
        && args[0] == "--tree-coordinator"
        && ["probe", "normal"].contains(&args[4].as_str())
    {
        return palisade_assist_guardian::windows::process_monitor::coordinator(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[4] == "probe",
            args[2].parse().map_err(|_| "tree-handles")?,
            args[3].parse().map_err(|_| "tree-handles")?,
        );
    }
    if args.len() == 3 && args[0] == "--tree-release-probe" {
        return palisade_assist_guardian::windows::process_monitor::release_probe(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[2].parse().map_err(|_| "invalid-probe")?,
        );
    }
    if args.len() == 2 && args[0] == "--cleanup-probe" {
        return palisade_assist_guardian::windows::live::cleanup_probe(
            args[1].parse().map_err(|_| "invalid-parent")?,
        );
    }
    if args.len() == 2 && ["--live", "--live-probe"].contains(&args[0].as_str()) {
        return palisade_assist_guardian::windows::live::run(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[0] == "--live-probe",
        );
    }
    if args.len() == 3
        && args[0] == "--owned-executor"
        && ["probe", "native"].contains(&args[2].as_str())
    {
        return palisade_assist_guardian::windows::process_input::run_owned_child(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[2] == "probe",
        );
    }
    if (args.len() == 3 || args.len() == 4) && args[0] == "--executor-probe" {
        return palisade_assist_guardian::windows::process_input::run_child(
            args[1].parse().map_err(|_| "invalid-parent")?,
            args[2].parse().map_err(|_| "invalid-tag")?,
            true,
            args.get(3).cloned(),
        );
    }
    if args.len() != 2 || !["--guardian", "--probe"].contains(&args[0].as_str()) {
        return Err("invalid-launch");
    }
    let probe = args[0] == "--probe";
    let parent = Parent::validate(args[1].parse().map_err(|_| "invalid-parent")?, probe)?;
    let parent_pid = parent.pid();
    let stopped = Arc::new(AtomicBool::new(false));
    let guard = Arc::new(Mutex::new(Watchdog::new(
        stopped.clone(),
        wall()?,
        Instant::now(),
    )));
    let _native_stop = NativeStop::start(stopped.clone(), probe)?;
    let watch = guard.clone();
    let watch_stop = stopped.clone();
    // This thread never waits for a frame, stdout, or the renderer.
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(25));
            let invalid = wall()
                .map(|time| {
                    watch
                        .lock()
                        .unwrap()
                        .check(time, Instant::now(), parent.alive())
                })
                .unwrap_or(true);
            if invalid || watch_stop.load(Ordering::SeqCst) {
                std::process::exit(125)
            }
        }
    });
    let (send, receive) = mpsc::sync_channel(1);
    let read_stop = stopped.clone();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        loop {
            match read_frame(&mut input) {
                Ok(Some(bytes)) => {
                    if send.send(bytes).is_err() {
                        break;
                    }
                }
                _ => {
                    read_stop.store(true, Ordering::SeqCst);
                    break;
                }
            }
        }
    });
    let mut handshaken = false;
    let mut sequence = 0;
    let mut output = std::io::stdout().lock();
    loop {
        let bytes = receive.recv().map_err(|_| "pipe-ended")?;
        if stopped.load(Ordering::SeqCst) {
            return Err("stopped");
        }
        let request: Request = serde_json::from_slice(&bytes).map_err(|_| "invalid-message")?;
        if request.sequence != sequence {
            return Err("replay");
        }
        sequence = sequence.checked_add(1).ok_or("sequence-exhausted")?;
        let mut shutdown = false;
        let result = match request.command {
            Command::Hello {
                protocol,
                version,
                challenge,
            } if !handshaken => {
                if protocol != "palisade.assist.guardian" || version != 1 {
                    return Err("incompatible-protocol");
                }
                decode::<32>(&challenge)?;
                guard
                    .lock()
                    .map_err(|_| "watchdog")?
                    .handshake(Instant::now())?;
                handshaken = true;
                json!({"protocol":"palisade.assist.guardian","version":1,"challenge":challenge,"mode":if probe {"probe"} else {"guardian"},"nativeInput":false})
            }
            _ if !handshaken => return Err("handshake-required"),
            Command::Status => json!({"state":"inactive","nativeInput":false,"authority":"none"}),
            Command::InspectLocalIce { ports } => {
                match palisade_assist_guardian::windows::local_ice::inspect(
                    parent_pid, &ports, probe,
                ) {
                    Ok(candidates) => json!({"candidates":candidates}),
                    Err(error) => json!({"error":error}),
                }
            }
            Command::VerifyGrant {
                signed,
                issuer,
                expected,
            } => {
                // Caller-supplied context/key is diagnostic, never admitted as trust/consent.
                match decode::<32>(&issuer)
                    .and_then(|key| verify(&signed, &key, &expected, wall()?))
                {
                    Ok(()) => json!({"signatureValid":true,"authorized":false}),
                    Err(error) => json!({"signatureValid":false,"authorized":false,"error":error}),
                }
            }
            Command::Stop | Command::Shutdown => {
                stopped.store(true, Ordering::SeqCst);
                shutdown = true;
                json!({"state":"terminated","nativeInput":false})
            }
            _ => return Err("operation-unavailable"),
        };
        // A successful parent heartbeat is process liveness only, never Assist authorization.
        guard.lock().map_err(|_| "watchdog")?.touch(Instant::now());
        write_frame(
            &mut output,
            &serde_json::to_vec(&json!({"sequence":request.sequence,"result":result}))
                .map_err(|_| "invalid-response")?,
        )
        .map_err(|_| "pipe-failed")?;
        if shutdown {
            return Ok(());
        }
    }
}
