//! `voinc start` and `voinc restart`'s relaunch on every OS: the only commands
//! that open Voinc. Everything else in the CLI talks to a Voinc already running.

#[cfg(not(target_os = "macos"))]
use super::running;
use super::{ControlReply, Output, print};

/// Only an absent discovery permits a launch. An incompatible or unreadable
/// discovery is a refusal, including while waiting after a successful spawn.
fn observed_start(
    found: color_eyre::Result<crate::local_api::Discovered>,
    launched: bool,
) -> Option<ControlReply> {
    use crate::local_api::Discovered;
    match found {
        Ok(Discovered::Absent) => None,
        Ok(Discovered::Live(_)) if launched => Some(ControlReply::done("Started Voinc")),
        Ok(Discovered::Live(_)) => Some(ControlReply::unchanged("Voinc is already running")),
        Err(error) => Some(ControlReply::error("failed", error.to_string())),
    }
}

/// How long `voinc start` keeps watching for a Voinc to answer after a launch
/// that can't become one has exited.
#[cfg(not(target_os = "macos"))]
const START_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// What `voinc start` says when Voinc runs but hasn't answered yet.
#[cfg(not(target_os = "macos"))]
const STILL_STARTING: &str = "Started Voinc; it isn't answering yet (it may be loading its model)";

/// `voinc start` on macOS: `open`s the Voinc.app this `voinc` belongs to, then
/// waits until it answers.
#[cfg(target_os = "macos")]
pub(super) fn start(output: Output) -> u8 {
    use std::time::{Duration, Instant};

    if let Some(reply) = observed_start(crate::local_api::discover(), false) {
        return print(reply, output);
    }
    let arguments = open_arguments(
        installed_bundle().as_deref(),
        crate::app_paths::is_macos_test_build(),
        std::env::vars_os(),
    );
    match std::process::Command::new("/usr/bin/open")
        .args(arguments)
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(_) | Err(_) => {
            return print(
                ControlReply::error("failed", "couldn't open Voinc.app; is it installed?"),
                output,
            );
        }
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(20) {
        if let Some(reply) = observed_start(crate::local_api::discover(), true) {
            return print(reply, output);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    print(
        ControlReply::done("Opened Voinc; it isn't answering yet (setup may be waiting)"),
        output,
    )
}

/// `voinc start` on Linux and Windows: a detached `voinc app --hidden`, which
/// forwards to the running Voinc, starts its systemd unit, or becomes Voinc,
/// then waits until it answers.
#[cfg(not(target_os = "macos"))]
pub(super) fn start(output: Output) -> u8 {
    print(start_reply(), output)
}

/// After a restart's quit on Linux and Windows: waits for the old Voinc to
/// go, then starts the new one. A Linux unit restarts by itself.
#[cfg(not(target_os = "macos"))]
pub(super) fn reopen_after_restart(old: Option<crate::local_api::ExitWatch>) -> ControlReply {
    use std::time::{Duration, Instant};

    #[cfg(target_os = "linux")]
    if crate::linux::service::supervised() {
        return ControlReply::done("Restarting Voinc");
    }
    // The watch was taken while the old Voinc still ran, before it got the
    // quit, so it can only be about that process. The local API was the wrong
    // signal: on Windows its discovery file goes first, then the tray, and
    // the instance event last, at process exit; on Linux the service lock is
    // released before that file. A successor launched into any of it exited
    // at once because another Voinc still held what it needed.
    let gone = match old {
        Some(process) => process.wait(Duration::from_secs(30)),
        None => {
            let started = Instant::now();
            while running() && started.elapsed() <= Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(200));
            }
            !running()
        }
    };
    if !gone {
        return ControlReply::error(
            "failed",
            "Voinc is still finishing its work; run `voinc start` once it quits",
        );
    }
    start_reply()
}

#[cfg(not(target_os = "macos"))]
fn start_reply() -> ControlReply {
    use std::time::{Duration, Instant};

    if let Some(reply) = observed_start(crate::local_api::discover(), false) {
        return reply;
    }
    #[cfg(target_os = "linux")]
    if crate::linux::service::instance_answers() {
        return super::older_hex();
    }
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => {
            return ControlReply::error("failed", format!("couldn't find voinc: {error}"));
        }
    };
    let mut command = std::process::Command::new(executable);
    command
        .args(["app", "--hidden"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(target_os = "linux")]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    // A Windows `voinc app` from a 2.3.1 install's layout starts the managed
    // copy and exits instead of becoming Voinc, so its exit is a start in
    // progress. Asked before the spawn, because that is the launch it
    // describes.
    #[cfg(target_os = "windows")]
    let legacy_handoff = crate::updater::legacy::will_take_over();
    #[cfg(not(target_os = "windows"))]
    let legacy_handoff = false;
    #[cfg(target_os = "windows")]
    keep_standard_handles_from_hex();
    #[cfg(target_os = "windows")]
    let spawned = spawn_outside_job(&mut command);
    #[cfg(not(target_os = "windows"))]
    let spawned = command.spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            return ControlReply::error("failed", format!("couldn't start Voinc: {error}"));
        }
    };
    let started = Instant::now();
    let mut exited = None;
    let mut give_up_at = started + Duration::from_secs(20);
    // A `voinc app` that exits is not proof that Voinc failed: on Linux it
    // forwards to the systemd unit and exits once the forward is accepted,
    // and on Windows a 2.3.1 install starts the managed copy and exits. So
    // keep watching for a Voinc to answer after the exit; only a launch that
    // can't become one gives up, and it gets a short grace first so the
    // successor of a Voinc still finishing its drain is seen if it does arrive.
    loop {
        if let Some(reply) = observed_start(crate::local_api::discover(), true) {
            return reply;
        }
        if exited.is_none()
            && let Ok(Some(status)) = child.try_wait()
        {
            exited = Some(status);
            if !forwards_to_hex(status, legacy_handoff) {
                // Keep watching for the short grace, but never past the
                // ordinary wait.
                give_up_at = (Instant::now() + START_GRACE).min(started + Duration::from_secs(20));
            }
        }
        if Instant::now() >= give_up_at {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    match exited {
        // The Voinc such a launch starts may only be starting; answer as the
        // ordinary wait does rather than calling the handoff a failure.
        Some(status) if forwards_to_hex(status, legacy_handoff) => {
            ControlReply::done(STILL_STARTING)
        }
        // A successful launch that yielded found another Voinc holding the
        // instance; a failed one never became Voinc at all.
        Some(status) if status.success() => ControlReply::error(
            "failed",
            "Voinc started and exited right away; another Voinc is probably still shutting \
             down, so run `voinc start` again",
        ),
        Some(status) => ControlReply::error(
            "failed",
            format!(
                "Voinc exited right away ({status}); see process.log, then run `voinc start` again"
            ),
        ),
        None => ControlReply::done(STILL_STARTING),
    }
}

/// Windows hands a child every inheritable handle its parent holds, not only
/// the standard ones it was given. This `voinc`'s standard handles are
/// inheritable when a shell started `voinc.exe` with a pipe, or are the
/// inheritable copies `voinc.com` gives it (`voinc.com` keeps its own originals
/// from crossing over). Left so, the resident Voinc would hold the caller's
/// pipe open for as long as it runs, and a shell, `| head`, or `timeout`
/// reading it would wait for Voinc to quit. Voinc gets NUL for all three, so
/// none of them is needed past this process.
#[cfg(target_os = "windows")]
fn keep_standard_handles_from_hex() {
    use windows_sys::Win32::Foundation::{
        HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
    };
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };
    for id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: reads this process's standard handle and clears only its
        // inherit flag; the handle stays open and usable here.
        unsafe {
            let handle = GetStdHandle(id);
            if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

/// Spawns Voinc outside the caller's job, so a terminal or `timeout` that ends
/// its job when it closes doesn't take the resident Voinc with it. A job that
/// forbids breaking away refuses the spawn; Voinc then starts inside it.
#[cfg(target_os = "windows")]
fn spawn_outside_job(command: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: no console, and Ctrl-C
    // in this terminal doesn't reach it.
    const DETACHED: u32 = 0x0000_0008 | 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    // What CreateProcess fails with in a job that forbids breaking away.
    const ERROR_ACCESS_DENIED: i32 = 5;
    command.creation_flags(DETACHED | CREATE_BREAKAWAY_FROM_JOB);
    match command.spawn() {
        Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED) => {
            command.creation_flags(DETACHED);
            command.spawn()
        }
        spawned => spawned,
    }
}

/// Whether a `voinc app` that exited successfully can still become the Voinc the
/// caller waited for: on Linux it forwards to the systemd unit (a 2.3.1
/// install replaces that process instead, so it never returns), and on
/// Windows a 2.3.1 install starts the managed copy in the background and
/// exits.
#[cfg(not(target_os = "macos"))]
fn forwards_to_hex(status: std::process::ExitStatus, legacy_handoff: bool) -> bool {
    status.success() && (cfg!(target_os = "linux") || legacy_handoff)
}

/// `open` arguments for `voinc start`: the caller's `VOINC_*` environment, then
/// the Voinc.app this `voinc` belongs to, or the installed app by bundle id.
#[cfg(target_os = "macos")]
fn open_arguments(
    bundle: Option<&std::path::Path>,
    test_build: bool,
    vars: impl IntoIterator<Item = (std::ffi::OsString, std::ffi::OsString)>,
) -> Vec<std::ffi::OsString> {
    let mut arguments = crate::desktop::onboarding::open_env_arguments(vars);
    match bundle {
        Some(bundle) => arguments.push(bundle.into()),
        None => arguments.extend([
            "-b".into(),
            if test_build {
                "io.voinc.voinc.test"
            } else {
                "io.voinc.voinc"
            }
            .into(),
        ]),
    }
    arguments
}

/// The Voinc.app this `voinc` belongs to, when it runs from (or links into) one.
#[cfg(target_os = "macos")]
fn installed_bundle() -> Option<std::path::PathBuf> {
    let executable = std::fs::canonicalize(std::env::current_exe().ok()?).ok()?;
    executable
        .ancestors()
        .nth(3)
        .filter(|path| path.extension().is_some_and(|extension| extension == "app"))
        .map(ToOwned::to_owned)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::open_arguments;

    #[test]
    fn start_forwards_the_callers_hex_environment() {
        let vars = || {
            [
                ("HOME", "/Users/alex"),
                ("VOINC_RETAIN_DICTATION_AUDIO", "1"),
                ("VOINC_ENABLE_LLM", "1"),
            ]
            .map(|(key, value)| (key.into(), value.into()))
        };
        let strings = |arguments: Vec<std::ffi::OsString>| {
            arguments
                .into_iter()
                .map(|argument| argument.into_string().unwrap())
                .collect::<Vec<_>>()
        };
        let env = [
            "--env",
            "VOINC_ENABLE_LLM=1",
            "--env",
            "VOINC_RETAIN_DICTATION_AUDIO=1",
        ];
        let bundle = std::path::Path::new("/Applications/Voinc.app");
        assert_eq!(
            strings(open_arguments(Some(bundle), false, vars())),
            [&env[..], &["/Applications/Voinc.app"]].concat()
        );
        assert_eq!(
            strings(open_arguments(None, false, vars())),
            [&env[..], &["-b", "io.voinc.voinc"]].concat()
        );
        assert_eq!(
            strings(open_arguments(None, true, [])),
            ["-b", "io.voinc.voinc.test"]
        );
    }
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    use crate::local_api::Discovered;

    #[test]
    fn start_only_launches_for_absent_discovery() {
        assert!(observed_start(Ok(Discovered::Absent), false).is_none());
        for reason in [
            "the running Voinc speaks another local API version; update Voinc or quit it",
            "the running Voinc's local API token is malformed; restart Voinc",
            "couldn't read discovery file",
        ] {
            for launched in [false, true] {
                let reply = observed_start(Err(color_eyre::eyre::eyre!(reason)), launched);
                assert_eq!(reply, Some(ControlReply::error("failed", reason)));
            }
        }
    }
}
