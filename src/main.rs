mod doctor;
mod history;

use history::{Clip, Store};
use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    io::{self, Write},
    ptr, thread,
    time::{Duration, Instant},
};

type Reader = unsafe extern "C" fn(
    *mut c_void,
    *const c_char,
    *const u8,
    usize,
    *const c_char,
    bool,
    *const c_char,
    *const u8,
    usize,
    u32,
    u32,
);
type Row = unsafe extern "C" fn(
    *mut c_void,
    i64,
    *const c_char,
    *const c_char,
    *const c_char,
    bool,
    bool,
    *const c_char,
    *const c_char,
);
type Bytes = unsafe extern "C" fn(*mut c_void, *const u8, usize);

unsafe extern "C" {
    fn cp_ui_run() -> c_int;
    fn cp_change_count() -> i64;
    fn cp_verify_count() -> i64;
    fn cp_clipboard_check() -> bool;
    fn cp_wifi(name: *mut c_char, len: usize) -> c_int;
    fn cp_bluetooth() -> c_int;
    fn cp_snapshot(
        expected: i64,
        verify: bool,
        excluded: *const c_char,
        ctx: *mut c_void,
        callback: Option<Reader>,
    ) -> c_int;
    fn cp_write(
        kind: *const c_char,
        text: *const u8,
        len: usize,
        format: *const c_char,
        data: *const u8,
        size: usize,
    ) -> bool;
    fn cp_transform(
        action: *const c_char,
        text: *const u8,
        len: usize,
        ctx: *mut c_void,
        callback: Bytes,
    ) -> bool;
}

fn c(value: &str) -> CString {
    CString::new(value.replace('\0', "�")).expect("NULs replaced")
}
unsafe fn str_arg<'a>(value: *const c_char) -> &'a str {
    if value.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(value) }.to_str().unwrap_or("")
    }
}
unsafe fn bytes_arg<'a>(data: *const u8, size: usize) -> &'a [u8] {
    if data.is_null() || size == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data, size) }
    }
}

fn executable() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|e| e.to_string())?;
    path.into_os_string()
        .into_string()
        .map_err(|_| "Executable path is not UTF-8".into())
}

fn do_verify() -> i32 {
    let initial = unsafe { cp_verify_count() };
    println!("Copy a harmless word on your iPhone within 15 seconds…");
    let start = Instant::now();
    let mut last = initial;
    let mut other = false;
    while start.elapsed() < Duration::from_secs(15) {
        let count = unsafe { cp_verify_count() };
        if count != last {
            last = count;
            let source = unsafe { cp_snapshot(count, true, ptr::null(), ptr::null_mut(), None) };
            if source == 2 {
                println!("Received a Universal Clipboard item. Remote marker confirmed.");
                return 0;
            }
            other |= source == 1;
        }
        thread::sleep(Duration::from_millis(200));
    }
    if other {
        println!(
            "Clipboard changed, but macOS did not provide a remote marker. Try pasting the word in Notes to verify."
        );
    } else {
        println!(
            "No remote clipboard item detected. Check Wi-Fi, Bluetooth, Handoff and your Apple Account."
        );
    }
    2
}

fn write_item(store: &Store, id: i64, plain: bool) -> history::Result<()> {
    let item = store.payload(id)?;
    let plain = plain || store.get("always-plain", 0)? == 1;
    let (kind, format, bytes) = if plain && item.kind != "image" {
        ("text", "", &[][..])
    } else {
        (
            item.kind.as_str(),
            item.format.as_str(),
            item.data.as_slice(),
        )
    };
    write_payload(kind, &item.text, format, bytes)?;
    store.touch(id)
}

fn write_payload(kind: &str, text: &str, format: &str, data: &[u8]) -> history::Result<()> {
    let ok = unsafe {
        cp_write(
            c(kind).as_ptr(),
            text.as_ptr(),
            text.len(),
            c(format).as_ptr(),
            data.as_ptr(),
            data.len(),
        )
    };
    if ok {
        Ok(())
    } else {
        Err("Could not write to the clipboard".into())
    }
}

unsafe extern "C" fn receive(
    context: *mut c_void,
    kind: *const c_char,
    text: *const u8,
    len: usize,
    source: *const c_char,
    remote: bool,
    format: *const c_char,
    data: *const u8,
    size: usize,
    width: u32,
    height: u32,
) {
    let (store, result) = unsafe { &mut *context.cast::<(&Store, history::Result<()>)>() };
    let Ok(text) = std::str::from_utf8(unsafe { bytes_arg(text, len) }) else {
        return;
    };
    *result = store.add(Clip {
        text,
        kind: unsafe { str_arg(kind) },
        source: unsafe { str_arg(source) },
        format: unsafe { str_arg(format) },
        data: unsafe { bytes_arg(data, size) },
        remote,
        width,
        height,
    });
}

fn watch_tick(last: &mut i64) -> history::Result<()> {
    let count = unsafe { cp_change_count() };
    if count == *last {
        return Ok(());
    }
    let initial = *last == i64::MIN;
    *last = count;
    if initial {
        return Ok(());
    }
    let store = Store::open()?;
    if history::paused(store.get("pause", 0)?) {
        return Ok(());
    }
    let mut pair = (&store, Ok(()));
    let excluded = c(&std::env::var("CLIPPULSE_EXCLUDE").unwrap_or_default());
    unsafe {
        cp_snapshot(
            count,
            false,
            excluded.as_ptr(),
            ptr::from_mut(&mut pair).cast(),
            Some(receive),
        )
    };
    pair.1
}

fn watch() -> history::Result<i32> {
    Store::open()?.maintain()?;
    println!("Watching the clipboard locally. Press Control-C to stop.");
    let mut last = i64::MIN;
    let mut maintenance = Instant::now();
    loop {
        if let Err(e) = watch_tick(&mut last) {
            eprintln!("Watch error: {e}");
        }
        if maintenance.elapsed() >= Duration::from_secs(3600) {
            if let Err(e) = Store::open().and_then(|store| store.maintain()) {
                eprintln!("Retention error: {e}");
            }
            maintenance = Instant::now();
        }
        thread::sleep(Duration::from_millis(300));
    }
}

unsafe extern "C" fn receive_bytes(ctx: *mut c_void, data: *const u8, len: usize) {
    let value = unsafe { &mut *ctx.cast::<Vec<u8>>() };
    value.extend_from_slice(unsafe { bytes_arg(data, len) });
}

fn transform(action: &str, text: &str) -> history::Result<String> {
    let mut output: Vec<u8> = Vec::new();
    if !unsafe {
        cp_transform(
            c(action).as_ptr(),
            text.as_ptr(),
            text.len(),
            (&mut output as *mut Vec<u8>).cast(),
            receive_bytes,
        )
    } {
        return Err("The selected text could not be transformed by this action".into());
    }
    String::from_utf8(output).map_err(|e| e.to_string())
}

fn action(store: &Store, id: i64, action: &str, arg: &str) -> history::Result<()> {
    match action {
        "copy" => write_item(store, id, false),
        "plain" => write_item(store, id, true),
        "pin" | "unpin" | "toggle-pin" | "delete" | "alias" => store.change(id, action, arg),
        "json" | "trim" | "url-decode" | "base64" => {
            let item = store.payload(id)?;
            let text = transform(action, &item.text)?;
            write_payload("text", &text, "", &[])?;
            store.touch(id)
        }
        "edit" => write_payload("text", arg, "", &[]),
        "open-url" => {
            let item = store.payload(id)?;
            if item.kind != "url" {
                return Err("Select an HTTP or HTTPS link".into());
            }
            let status = std::process::Command::new("/usr/bin/open")
                .arg(item.text.trim())
                .status()
                .map_err(|e| e.to_string())?;
            if status.success() {
                Ok(())
            } else {
                Err("Could not open URL".into())
            }
        }
        "save-image" => {
            use std::os::unix::fs::OpenOptionsExt;
            let item = store.payload(id)?;
            if item.kind != "image" {
                return Err("Select an image".into());
            }
            let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
            let path = std::path::PathBuf::from(home).join("Desktop");
            for suffix in 0..100 {
                let name = if suffix == 0 {
                    format!("ClipPulse-{id}.png")
                } else {
                    format!("ClipPulse-{id}-{suffix}.png")
                };
                let file = std::fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .mode(0o600)
                    .open(path.join(name));
                if matches!(&file, Err(e) if e.kind() == io::ErrorKind::AlreadyExists) {
                    continue;
                }
                return file
                    .and_then(|mut file| file.write_all(&item.data))
                    .map_err(|e| e.to_string());
            }
            Err("Could not find a free filename".into())
        }
        _ => Err("Unknown history action".into()),
    }
}

fn pause(store: &Store, mode: &str) -> history::Result<()> {
    let value = match mode {
        "15" => history::now() + 900,
        "until-resumed" => -1,
        "resume" => 0,
        _ => return Err("Use 15, until-resumed, or resume".into()),
    };
    store.set("pause", value)
}

fn cli_history(args: &[String]) -> history::Result<i32> {
    let store = Store::open()?;
    store.maintain()?;
    let fields = args.iter().map(String::as_str).collect::<Vec<_>>();
    match fields.as_slice() {
        [] | ["list"] | ["list", ..] | ["search", ..] => {
            let search = fields.first() == Some(&"search");
            let mut query = "";
            let mut filter = "all";
            let mut rest = fields.get(1..).unwrap_or_default();
            if search {
                query = rest.first().ok_or("Enter a search term")?;
                rest = &rest[1..];
            }
            match rest {
                [] => {}
                ["--filter", f] => filter = f,
                _ => return Err(
                    "Use history list [--filter FILTER] or history search QUERY [--filter FILTER]"
                        .into(),
                ),
            }
            let found = store.list(query, filter, 100)?;
            if found.is_empty() {
                println!("No matching clipboard items.");
            }
            for item in found {
                println!(
                    "{:>5}  {:<7} {}{}{}",
                    item.id,
                    item.kind,
                    if item.pinned { "[pinned] " } else { "" },
                    if item.remote { "[remote] " } else { "" },
                    if item.alias.is_empty() {
                        item.preview
                    } else {
                        format!("{} · {}", item.alias, item.preview)
                    }
                );
            }
        }
        ["pause", mode] => pause(&store, mode)?,
        ["resume"] => pause(&store, "resume")?,
        ["config"] => {
            for (key, default) in [
                ("max-items", 500),
                ("retention-days", 30),
                ("always-plain", 0),
            ] {
                println!("{key}={}", store.get(key, default)?);
            }
        }
        ["config", key, value] if *key != "pause" => {
            store.set(key, value.parse().map_err(|_| "Expected an integer")?)?
        }
        ["copy", id, "--plain"] => action(
            &store,
            id.parse().map_err(|_| "Invalid item ID")?,
            "plain",
            "",
        )?,
        ["alias", id, alias] => action(
            &store,
            id.parse().map_err(|_| "Invalid item ID")?,
            "alias",
            alias,
        )?,
        [name, id] => action(&store, id.parse().map_err(|_| "Invalid item ID")?, name, "")?,
        _ => return Err(
            "Use history list, search, copy, pin, unpin, alias, delete, pause, resume or config."
                .into(),
        ),
    }
    Ok(0)
}

const HELP: &str = "ClipPulse — Universal Clipboard doctor and local history
  clippulse check                        Run macOS diagnostics
  clippulse fix [--dry-run] [--deep]     Repair Handoff; deep uses admin privileges
  clippulse verify                       Listen for a remote clipboard change
  clippulse daemon                       Launch the menu bar app
  clippulse watch                        Capture clipboard history in Terminal
  clippulse history list [--filter FILTER]
  clippulse history search QUERY [--filter FILTER]
  clippulse history copy ID [--plain]
  clippulse history pin|unpin|delete ID
  clippulse history alias ID NAME
  clippulse history json|trim|url-decode|base64|open-url|save-image ID
  clippulse history pause 15|until-resumed
  clippulse history resume
  clippulse history config [KEY VALUE]
";

fn run() -> history::Result<i32> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mut fields = args.iter().map(String::as_str).collect::<Vec<_>>();
    fields.retain(|arg| !arg.starts_with("-psn_"));
    if fields.first() == Some(&"doctor") {
        fields.remove(0);
    }
    match fields.as_slice() {
        [] | ["daemon"] => Ok(unsafe { cp_ui_run() }),
        ["help" | "--help" | "-h"] => {
            print!("{HELP}");
            Ok(0)
        }
        ["--version" | "-V"] => {
            println!("ClipPulse {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        ["check"] => {
            let (text, code) = doctor::render_report(&executable()?);
            print!("{text}");
            Ok(code)
        }
        ["fix", rest @ ..]
            if rest
                .iter()
                .all(|arg| matches!(*arg, "--deep" | "--dry-run")) =>
        {
            let (text, code) = doctor::fix(
                &executable()?,
                rest.contains(&"--dry-run"),
                rest.contains(&"--deep"),
                false,
            );
            print!("{text}");
            Ok(code)
        }
        ["verify"] => Ok(do_verify()),
        ["watch"] => watch(),
        ["history", ..] => cli_history(&args[1..]),
        ["_wifi"] => {
            let mut name = [0; 32];
            let state = unsafe { cp_wifi(name.as_mut_ptr(), name.len()) };
            if state < 0 {
                return Err("Wi-Fi interface unavailable".into());
            }
            println!("{} {}", if state == 1 { "on" } else { "off" }, unsafe {
                str_arg(name.as_ptr())
            });
            Ok(0)
        }
        ["_bluetooth"] => {
            let state = unsafe { cp_bluetooth() };
            if state < 0 {
                return Err("Bluetooth controller unavailable".into());
            }
            println!("{}", if state == 1 { "on" } else { "off" });
            Ok(0)
        }
        ["_pasteboard-check"] => {
            if unsafe { cp_clipboard_check() } {
                Ok(0)
            } else {
                Err("Private pasteboard round-trip failed".into())
            }
        }
        ["_deep-root", interface] if unsafe { doctor::geteuid() } == 0 => {
            let (text, ok) = doctor::deep_actions(Some(interface), false);
            if ok {
                print!("{text}");
                Ok(0)
            } else {
                eprint!("{text}");
                Ok(1)
            }
        }
        _ => Err("Unrecognized arguments. Run clippulse --help.".into()),
    }
}

fn main() -> std::process::ExitCode {
    let code = match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("ClipPulse: {e}");
            1
        }
    };
    let _ = io::stdout().flush();
    std::process::ExitCode::from(code as u8)
}

fn ffi_error(result: history::Result<()>) -> *mut c_char {
    match result {
        Ok(()) => ptr::null_mut(),
        Err(e) => c(&e).into_raw(),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cp_watch_tick(last: *mut i64) -> *mut c_char {
    ffi_error(watch_tick(unsafe { &mut *last }))
}

#[unsafe(no_mangle)]
extern "C" fn cp_pause_value() -> i64 {
    Store::open()
        .and_then(|store| store.get("pause", 0))
        .ok()
        .filter(|v| history::paused(*v))
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
extern "C" fn cp_doctor(fix: bool, deep: bool) -> *mut c_char {
    match executable() {
        Ok(exe) if fix => c(&doctor::fix(&exe, false, deep, true).0).into_raw(),
        Ok(exe) => c(&doctor::render_report(&exe).0).into_raw(),
        Err(e) => c(&e).into_raw(),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cp_history_list(
    query: *const c_char,
    filter: *const c_char,
    ctx: *mut c_void,
    row: Row,
) -> *mut c_char {
    ffi_error(
        Store::open()
            .and_then(|store| {
                store.list(unsafe { str_arg(query) }, unsafe { str_arg(filter) }, 1000)
            })
            .map(|items| {
                for item in items {
                    unsafe {
                        row(
                            ctx,
                            item.id,
                            c(&item.kind).as_ptr(),
                            c(&item.preview).as_ptr(),
                            c(&item.source).as_ptr(),
                            item.remote,
                            item.pinned,
                            c(&item.alias).as_ptr(),
                            c(&item.detail).as_ptr(),
                        )
                    };
                }
            }),
    )
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cp_history_action(
    id: i64,
    name: *const c_char,
    arg: *const c_char,
) -> *mut c_char {
    let (name, arg) = unsafe { (str_arg(name), str_arg(arg)) };
    ffi_error(Store::open().and_then(|store| match name {
        "pause" => pause(&store, arg),
        "maintain" => store.maintain(),
        "always-plain" => store.set(
            "always-plain",
            if store.get("always-plain", 0)? == 0 {
                1
            } else {
                0
            },
        ),
        _ => action(&store, id, name, arg),
    }))
}

#[unsafe(no_mangle)]
extern "C" fn cp_history_text(id: i64) -> *mut c_char {
    Store::open()
        .and_then(|store| store.payload(id))
        .map(|item| c(&item.text).into_raw())
        .unwrap_or(ptr::null_mut())
}

#[unsafe(no_mangle)]
extern "C" fn cp_history_image(id: i64, ctx: *mut c_void, callback: Bytes) -> *mut c_char {
    ffi_error(
        Store::open()
            .and_then(|store| store.payload(id))
            .map(|item| {
                if item.kind == "image" {
                    unsafe { callback(ctx, item.data.as_ptr(), item.data.len()) };
                }
            }),
    )
}

#[unsafe(no_mangle)]
unsafe extern "C" fn cp_release(value: *mut c_char) {
    if !value.is_null() {
        drop(unsafe { CString::from_raw(value) });
    }
}

#[cfg(test)]
mod tests {
    unsafe extern "C" {
        fn cp_privacy_selftest() -> bool;
    }

    #[test]
    fn native_capture_excludes_private_markers_and_known_password_apps() {
        assert!(unsafe { cp_privacy_selftest() });
    }
}
