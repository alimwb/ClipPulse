use std::{
    fmt::Write as _,
    io::Read,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const PREF: &str = "com.apple.coreservices.useractivityd";
const KEYS: [&str; 3] = [
    "ClipboardSharingEnabled",
    "ActivityAdvertisingAllowed",
    "ActivityReceivingAllowed",
];
const DAEMONS: [&str; 4] = ["pboard", "sharingd", "rapportd", "useractivityd"];
const NETWORK: &str = "/usr/sbin/networksetup";
const FIREWALL: &str = "/usr/libexec/ApplicationFirewall/socketfilterfw";
const DEFAULTS: &str = "/usr/bin/defaults";
const IP: &str = "/sbin/ifconfig";
const PGREP: &str = "/usr/bin/pgrep";

type Result<T> = std::result::Result<T, String>;

pub struct CommandOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub trait SystemCommandRunner: Sync {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput>;
}

pub struct System;
impl SystemCommandRunner for System {
    fn run(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        let mut child = Command::new(program)
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let stdout = read_pipe(child.stdout.take().unwrap());
        let stderr = read_pipe(child.stderr.take().unwrap());
        let start = Instant::now();
        let wait = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) if start.elapsed() < Duration::from_secs(1) => {
                    thread::sleep(Duration::from_millis(8))
                }
                Ok(None) => break Err(format!("{program} timed out")),
                Err(e) => break Err(e.to_string()),
            }
        };
        if wait.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let status = wait?;
        Ok(CommandOutput {
            code: status.code().unwrap_or(-1),
            stdout: stdout.join().unwrap_or_default(),
            stderr: stderr.join().unwrap_or_default(),
        })
    }
}

fn read_pipe(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn success(output: CommandOutput) -> Result<String> {
    if output.code == 0 {
        return Ok(output.stdout);
    }
    let detail = output.stderr.trim();
    Err(if detail.is_empty() {
        format!("exit status {}", output.code)
    } else {
        detail.to_owned()
    })
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Level {
    Ok,
    Warn,
    Fail,
}
impl Level {
    fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Check {
    name: &'static str,
    level: Level,
    detail: String,
    fixable: bool,
}
fn check(name: &'static str, level: Level, detail: impl Into<String>, fixable: bool) -> Check {
    Check {
        name,
        level,
        detail: detail.into(),
        fixable,
    }
}
fn unknown(name: &'static str, error: impl std::fmt::Display) -> Check {
    check(
        name,
        Level::Warn,
        format!("Could not determine status ({error})."),
        false,
    )
}

fn preference(sys: &dyn SystemCommandRunner, key: &'static str) -> Check {
    match sys.run(DEFAULTS, &["-currentHost", "read", PREF, key]) {
        Ok(o) if o.code == 0 => match o.stdout.trim() {
            "1" | "true" | "YES" => check(key, Level::Ok, "Enabled.", false),
            "0" | "false" | "NO" => check(
                key,
                Level::Fail,
                "Disabled in current-host preferences.",
                true,
            ),
            _ => unknown(key, "unrecognized value"),
        },
        Ok(o) if o.stderr.contains("does not exist") => {
            check(key, Level::Ok, "Unset; using the macOS default.", false)
        }
        other => unknown(key, other.and_then(success).unwrap_err()),
    }
}

fn pids(sys: &dyn SystemCommandRunner, name: &str) -> Result<Vec<u32>> {
    let uid = unsafe { geteuid() }.to_string();
    let scoped = ["-u", uid.as_str(), "-x", name];
    let all = ["-x", name];
    let output = sys.run(PGREP, if name == "bluetoothd" { &all } else { &scoped })?;
    if output.code == 1 {
        return Ok(Vec::new());
    }
    let output = success(output)?;
    output
        .split_whitespace()
        .map(|pid| pid.parse().map_err(|_| "Invalid PID".into()))
        .collect()
}

fn daemon(sys: &dyn SystemCommandRunner, name: &'static str) -> Check {
    match pids(sys, name) {
        Ok(pids) if pids.is_empty() => check(
            name,
            Level::Warn,
            "No matching process; some services start on demand.",
            false,
        ),
        Ok(pids) => {
            let stopped = pids.iter().any(|pid| {
                sys.run("/bin/ps", &["-o", "state=", "-p", &pid.to_string()])
                    .is_ok_and(|o| o.stdout.trim_start().starts_with('T'))
            });
            if stopped {
                check(
                    name,
                    Level::Fail,
                    format!("Process is stopped ({pids:?})."),
                    name != "bluetoothd",
                )
            } else {
                check(name, Level::Ok, format!("Running (PID {pids:?})."), false)
            }
        }
        Err(e) => unknown(name, e),
    }
}

fn parse_tunnels(interfaces: &str, routes: &str) -> Vec<String> {
    let mut tunnels = std::collections::BTreeSet::new();
    let mut current = "";
    for line in interfaces.lines() {
        if !line.starts_with(char::is_whitespace) {
            current = line.split_once(':').map_or("", |(name, _)| name);
        } else if current.starts_with("utun") && line.trim_start().starts_with("inet ") {
            tunnels.insert(current.to_owned());
        }
    }
    for line in routes.lines() {
        let cols: Vec<_> = line.split_whitespace().collect();
        if cols.len() > 3 && cols[3].starts_with("utun") && !cols[0].starts_with("169.254") {
            tunnels.insert(cols[3].to_owned());
        }
    }
    tunnels.into_iter().collect()
}

fn awdl_up(output: &str) -> bool {
    output
        .lines()
        .next()
        .and_then(|line| line.split_once('<'))
        .and_then(|(_, flags)| flags.split_once('>'))
        .is_some_and(|(flags, _)| {
            let values: Vec<_> = flags.split(',').collect();
            values.contains(&"UP") && values.contains(&"RUNNING")
        })
}

fn wifi(sys: &dyn SystemCommandRunner, exe: &str) -> Check {
    let name = "Wi-Fi";
    match sys.run(exe, &["_wifi"]).and_then(success) {
        Ok(raw) => {
            let mut fields = raw.split_whitespace();
            let state = fields.next().unwrap_or("");
            let interface = fields.next().unwrap_or("");
            match (state, valid_interface(interface)) {
                ("off", true) => check(
                    name,
                    Level::Fail,
                    format!("{interface} is off. Turn Wi-Fi on."),
                    false,
                ),
                ("on", true) => {
                    let connected = sys
                        .run(IP, &[interface])
                        .and_then(success)
                        .ok()
                        .map(|info| info.lines().any(|line| line.trim() == "status: active"));
                    check(
                        name,
                        Level::Ok,
                        format!(
                            "{interface} is on{}.",
                            match connected {
                                Some(true) => "; link active",
                                Some(false) => "; no active infrastructure link",
                                None => "",
                            }
                        ),
                        false,
                    )
                }
                _ => unknown(name, "Wi-Fi interface unavailable"),
            }
        }
        Err(e) => unknown(name, e),
    }
}

fn valid_interface(name: &str) -> bool {
    name.strip_prefix("en")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

fn bluetooth_power(profile: &str) -> Option<bool> {
    profile.lines().find_map(|line| {
        let (key, value) = line.trim().split_once(':')?;
        if !matches!(
            key.trim(),
            "\"controller_state\"" | "\"controller_power_state\""
        ) {
            return None;
        }
        let value = value.trim().trim_end_matches(',').trim_matches('"');
        if value.eq_ignore_ascii_case("attrib_on") {
            Some(true)
        } else if value.eq_ignore_ascii_case("attrib_off") {
            Some(false)
        } else {
            None
        }
    })
}

fn bluetooth(sys: &dyn SystemCommandRunner, exe: &str) -> Check {
    let name = "Bluetooth";
    let profile = sys
        .run(
            "/usr/sbin/system_profiler",
            &["SPBluetoothDataType", "-detailLevel", "mini", "-json"],
        )
        .and_then(success)
        .ok()
        .and_then(|output| bluetooth_power(&output));
    let state =
        profile.or_else(
            || match sys.run(exe, &["_bluetooth"]).and_then(success).as_deref() {
                Ok("on\n") => Some(true),
                Ok("off\n") => Some(false),
                _ => None,
            },
        );
    match state {
        Some(true) => check(name, Level::Ok, "Powered on.", false),
        Some(false) => check(name, Level::Fail, "Powered off. Turn Bluetooth on.", false),
        None => unknown(name, "controller power unavailable"),
    }
}

fn probe(sys: &dyn SystemCommandRunner, exe: &str, name: &'static str) -> Check {
    match name {
        "Wi-Fi" => wifi(sys, exe),
        "Bluetooth" => bluetooth(sys, exe),
        "AWDL" => match sys.run(IP, &["awdl0"]) {
            Ok(o) if o.code == 0 && awdl_up(&o.stdout) => {
                check(name, Level::Ok, "awdl0 is up and running.", false)
            }
            Ok(o) if o.code == 0 || o.stderr.contains("does not exist") => check(
                name,
                Level::Warn,
                "awdl0 is missing or not running; peer discovery may be affected.",
                false,
            ),
            _ => unknown(name, "ifconfig unavailable"),
        },
        "VPN" => {
            let result = thread::scope(|s| {
                let a = s.spawn(|| sys.run(IP, &[]).and_then(success));
                let b = sys
                    .run("/usr/sbin/netstat", &["-rn", "-f", "inet"])
                    .and_then(success);
                (a.join().unwrap(), b)
            });
            match result {
                (Ok(info), Ok(routes)) => {
                    let active = parse_tunnels(&info, &routes);
                    if active.is_empty() {
                        check(
                            name,
                            Level::Ok,
                            "No IPv4 TUN tunnel indicators found.",
                            false,
                        )
                    } else {
                        check(
                            name,
                            Level::Warn,
                            format!(
                                "IPv4 tunnel on {}. Test with VPN paused or allow local discovery/Bonjour and AWDL traffic in the VPN.",
                                active.join(", ")
                            ),
                            false,
                        )
                    }
                }
                _ => unknown(name, "interface or route inspection failed"),
            }
        }
        "Firewall" | "Stealth mode" => {
            let flag = if name == "Firewall" {
                "--getglobalstate"
            } else {
                "--getstealthmode"
            };
            match sys.run(FIREWALL, &[flag]).and_then(success) {
                Ok(s) if s.contains("disabled") || s.trim().ends_with("off") => {
                    check(name, Level::Ok, "Off.", false)
                }
                Ok(s) if s.contains("State = 2") => check(
                    name,
                    Level::Warn,
                    "Block-all firewall mode may affect Continuity.",
                    false,
                ),
                Ok(s) if name == "Stealth mode" && s.trim().ends_with("on") => check(
                    name,
                    Level::Warn,
                    "On; check local discovery if Continuity fails.",
                    false,
                ),
                Ok(s) if s.contains("State = 1") || s.contains("enabled") => check(
                    name,
                    Level::Ok,
                    "Enabled; check service rules if problems persist.",
                    false,
                ),
                Ok(s) => unknown(name, s.trim()),
                Err(e) => unknown(name, e),
            }
        }
        "Pasteboard" => match sys.run(exe, &["_pasteboard-check"]).and_then(success) {
            Ok(_) => check(
                name,
                Level::Ok,
                "General board reachable; private board write/read passed.",
                false,
            ),
            Err(e) => check(
                name,
                Level::Fail,
                format!("Local pasteboard did not pass its sanity check ({e})."),
                true,
            ),
        },
        key if KEYS.contains(&key) => preference(sys, key),
        name => daemon(sys, name),
    }
}

fn snapshot(sys: &dyn SystemCommandRunner, exe: &str) -> Vec<Check> {
    let names = [
        "Wi-Fi",
        "Bluetooth",
        "AWDL",
        "VPN",
        KEYS[0],
        KEYS[1],
        KEYS[2],
        DAEMONS[0],
        DAEMONS[1],
        DAEMONS[2],
        DAEMONS[3],
        "bluetoothd",
        "Firewall",
        "Stealth mode",
        "Pasteboard",
    ];
    thread::scope(|s| {
        names
            .into_iter()
            .map(|name| s.spawn(move || probe(sys, exe, name)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect()
    })
}

pub fn render_report(exe: &str) -> (String, i32) {
    let results = snapshot(&System, exe);
    let mut out = String::new();
    for c in &results {
        let _ = writeln!(
            out,
            "{:<4}  {:<27} {}{}",
            c.level.label(),
            c.name,
            c.detail,
            if c.fixable {
                " [auto-fix available]"
            } else {
                ""
            }
        );
    }
    if results.iter().all(|c| c.level == Level::Ok) {
        out.push_str("\niPhone checklist\n• Use the same Apple Account on both devices.\n• Keep Wi-Fi and Bluetooth on and the devices nearby.\n• Enable Handoff in Settings → General → AirPlay & Continuity.\n");
    }
    let code = if results.iter().any(|c| c.level == Level::Fail) {
        2
    } else {
        0
    };
    (out, code)
}

fn fix_daemon(sys: &dyn SystemCommandRunner, name: &'static str, before: &[u32]) -> Result<()> {
    if before.is_empty() {
        return Ok(());
    }
    let uid = unsafe { geteuid() }.to_string();
    let signal = |kind| {
        sys.run("/usr/bin/pkill", &[kind, "-u", &uid, "-x", name])
            .and_then(success)
    };
    // Continue stopped processes so they can handle the pending TERM.
    signal("-TERM")?;
    let _ = signal("-CONT");
    Ok(())
}

pub fn deep_actions(interface: Option<&str>, dry: bool) -> (String, bool) {
    let commands = [
        ("/usr/bin/dscacheutil", &["-flushcache"][..]),
        ("/usr/bin/killall", &["-HUP", "mDNSResponder"][..]),
        ("/usr/bin/killall", &["-TERM", "bluetoothd"][..]),
    ];
    let mut text = String::new();
    let mut ok = true;
    let mut action = |cmd, args: &[&str]| {
        let _ = writeln!(text, "{cmd} {}", args.join(" "));
        let result = if dry {
            Ok(String::new())
        } else {
            System.run(cmd, args).and_then(success)
        };
        if let Err(e) = result {
            ok = false;
            let _ = writeln!(text, "  Failed: {e}");
            false
        } else {
            true
        }
    };
    for (cmd, args) in commands {
        action(cmd, args);
    }
    if let Some(device) = interface.filter(|n| valid_interface(n)) {
        if action(NETWORK, &["-setairportpower", device, "off"]) && !dry {
            thread::sleep(Duration::from_secs(1));
        }
        // Attempt restoration even if the off command timed out or reported an error.
        if !action(NETWORK, &["-setairportpower", device, "on"]) {
            action(NETWORK, &["-setairportpower", device, "on"]);
        }
    } else {
        text.push_str("Wi-Fi cycle skipped: no powered-on Wi-Fi interface found.\n");
    }
    (text, ok)
}

pub fn powered_interface(exe: &str) -> Option<String> {
    let raw = System.run(exe, &["_wifi"]).and_then(success).ok()?;
    let (state, interface) = raw.trim().split_once(' ')?;
    (state == "on" && valid_interface(interface)).then(|| interface.to_owned())
}

pub fn fix(exe: &str, dry: bool, deep: bool, gui: bool) -> (String, i32) {
    let mut out = String::new();
    if dry {
        for key in KEYS {
            let _ = writeln!(out, "{DEFAULTS} -currentHost write {PREF} {key} -bool true");
        }
        let uid = unsafe { geteuid() };
        for name in DAEMONS {
            let _ = writeln!(
                out,
                "/usr/bin/pkill -TERM -u {uid} -x {name}\n/usr/bin/pkill -CONT -u {uid} -x {name}  (if running)"
            );
        }
        if deep {
            let _ = writeln!(
                out,
                "Admin stage via sudo:\n{}",
                deep_actions(powered_interface(exe).as_deref(), true).0
            );
        }
        return (out, 0);
    }
    if unsafe { geteuid() } == 0 {
        return (
            "Run fix as the logged-in user. The deep stage asks for admin privileges separately.\n"
                .into(),
            1,
        );
    }
    let start = snapshot(&System, exe);
    let prefs = KEYS.map(|key| {
        System
            .run(
                DEFAULTS,
                &["-currentHost", "write", PREF, key, "-bool", "true"],
            )
            .and_then(success)
    });
    let restarted = thread::scope(|scope| {
        let handlers = DAEMONS.map(|name| {
            scope.spawn(move || {
                let before = pids(&System, name)?;
                fix_daemon(&System, name, &before)?;
                Ok::<_, String>(before)
            })
        });
        handlers.map(|h| h.join().unwrap())
    });
    let mut failed = false;
    for (key, result) in KEYS.into_iter().zip(prefs) {
        if let Err(e) = result {
            failed = true;
            let _ = writeln!(out, "Could not set {key}: {e}");
        }
    }
    let by = Instant::now() + Duration::from_millis(950);
    let after_pids = loop {
        let after_pids = thread::scope(|scope| {
            DAEMONS
                .map(|name| scope.spawn(move || pids(&System, name)))
                .map(|h| h.join().unwrap())
        });
        if Instant::now() >= by
            || restarted
                .iter()
                .zip(&after_pids)
                .all(|(a, b)| match (a, b) {
                    (Ok(a), Ok(b)) => !b.is_empty() && b.iter().all(|pid| !a.contains(pid)),
                    _ => true,
                })
        {
            break after_pids;
        }
        thread::sleep(Duration::from_millis(75));
    };
    for ((name, before), after) in DAEMONS.into_iter().zip(restarted).zip(after_pids) {
        let detail = match (before, after) {
            (Ok(a), Ok(b)) if !b.is_empty() && b.iter().all(|pid| !a.contains(pid)) => {
                format!("PID {a:?} → {b:?}")
            }
            (Ok(a), Ok(b)) if a.is_empty() => {
                format!("Not running (PID {b:?}); may start on demand.")
            }
            (Ok(a), Ok(b)) => {
                failed = true;
                format!("Restart unconfirmed (PID {a:?} → {b:?}).")
            }
            (Err(e), _) | (_, Err(e)) => {
                failed = true;
                e
            }
        };
        let _ = writeln!(out, "{name}: {detail}");
    }
    if deep {
        let iface = powered_interface(exe).unwrap_or_default();
        let result = if gui {
            let script = "on run argv\nreturn do shell script (quoted form of (item 1 of argv) & \" _deep-root \" & quoted form of (item 2 of argv)) with administrator privileges\nend run";
            Command::new("/usr/bin/osascript")
                .args(["-e", script, exe, &iface])
                .output()
        } else {
            Command::new("/usr/bin/sudo")
                .args(["--", exe, "_deep-root", &iface])
                .output()
        };
        match result {
            Ok(o) => {
                out.push_str(&String::from_utf8_lossy(&o.stdout));
                out.push_str(&String::from_utf8_lossy(&o.stderr));
                failed |= !o.status.success();
            }
            Err(e) => {
                failed = true;
                let _ = writeln!(out, "Admin stage failed: {e}");
            }
        }
        out.push('\n');
    }
    let end = snapshot(&System, exe);
    out.push_str("\nBefore → after\n");
    let mut changed = false;
    for (a, b) in start.iter().zip(&end) {
        if a != b {
            changed = true;
            let _ = writeln!(
                out,
                "{}: {} {} → {} {}",
                a.name,
                a.level.label(),
                a.detail,
                b.level.label(),
                b.detail
            );
        }
    }
    if !changed {
        out.push_str("No diagnostic changes detected.\n");
    }
    let _ = writeln!(
        out,
        "{} checks still need attention. Use Verify with iPhone to test the transfer.",
        end.iter().filter(|c| c.level != Level::Ok).count()
    );
    (out, if failed { 1 } else { 0 })
}

unsafe extern "C" {
    pub fn geteuid() -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Mock(i32, &'static str, &'static str);
    impl SystemCommandRunner for Mock {
        fn run(&self, _: &str, _: &[&str]) -> Result<CommandOutput> {
            Ok(CommandOutput {
                code: self.0,
                stdout: self.1.into(),
                stderr: self.2.into(),
            })
        }
    }
    #[test]
    fn detects_real_tunnel_indicators_and_ignores_link_local_only() {
        assert_eq!(
            parse_tunnels(
                "utun0: flags=\n\tinet6 fe80::1\nutun4: flags=\n\tinet 198.18.0.1\n",
                "0/1 10.1.1.1 UG utun2\n"
            ),
            ["utun2", "utun4"]
        );
    }
    #[test]
    fn bluetooth_reads_power_not_discoverability() {
        let output = r#"
          "controller_discoverable" : "attrib_off",
          "controller_state" : "attrib_on",
        "#;
        assert_eq!(bluetooth_power(output), Some(true));
        assert_eq!(
            bluetooth_power(r#""controller_power_state" : "ATTRIB_OFF""#),
            Some(false)
        );
        assert_eq!(bluetooth_power("{}"), None);
    }

    #[test]
    fn preferences_and_awdl_status() {
        assert!(awdl_up("awdl0: flags=8863<UP,RUNNING> mtu 1500"));
        assert!(!awdl_up("awdl0: flags=8863<RUNNING> mtu 1500"));
        assert_eq!(preference(&Mock(0, "0\n", ""), KEYS[0]).level, Level::Fail);
        assert_eq!(
            preference(&Mock(1, "", "pair does not exist"), KEYS[0]).level,
            Level::Ok
        );
        assert_eq!(
            preference(&Mock(1, "", "permission denied"), KEYS[0]).level,
            Level::Warn
        );
    }
}
