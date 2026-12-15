//! Windows: read the configurations of the tunnels created in the WireGuard app.
//!
//! WireGuard for Windows keeps each tunnel as `<n>.conf.dpapi`, encrypted with DPAPI for the SYSTEM
//! account, so not even an Administrator can decrypt it. wgctui gets around this by running
//! itself for a moment as SYSTEM, through a one-shot scheduled task (`wgctui sysdump <file>`).
//! That helper decrypts every file, hides the private and preshared keys right away and writes
//! only the redacted text to a file in wgctui's own folder (restricted to Administrators and
//! SYSTEM). The unredacted configuration never leaves the helper's memory. The Administrator side
//! reads and deletes that file and deletes the task.

use std::{
    collections::HashMap,
    ffi::c_void,
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

use crate::wg;

/// Do not flash a console window for child processes.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Separates the tunnels in the file written by the helper (never part of a name or a .conf).
const SEP: char = '\u{1e}';
/// Name of the temporary scheduled task.
const TASK: &str = "wgctui-sysdump";
/// The helper must finish within this many 250 ms polls (20 s).
const POLLS: u32 = 80;

#[repr(C)]
struct DataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

#[link(name = "crypt32")]
extern "system" {
    fn CryptUnprotectData(
        data_in: *const DataBlob,
        description: *mut *mut u16,
        entropy: *const DataBlob,
        reserved: *mut c_void,
        prompt: *mut c_void,
        flags: u32,
        data_out: *mut DataBlob,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(mem: *mut c_void) -> *mut c_void;
}

/// Decrypt a DPAPI blob in the context of the current account (SYSTEM, for the helper).
fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    let input = DataBlob { cb_data: data.len() as u32, pb_data: data.as_ptr() as *mut u8 };
    let mut out = DataBlob { cb_data: 0, pb_data: std::ptr::null_mut() };
    let mut description: *mut u16 = std::ptr::null_mut();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            &mut description,
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
            &mut out,
        )
    };
    if ok == 0 || out.pb_data.is_null() {
        return None;
    }
    let plain = unsafe { std::slice::from_raw_parts(out.pb_data, out.cb_data as usize).to_vec() };
    unsafe {
        LocalFree(out.pb_data as *mut c_void);
        if !description.is_null() {
            LocalFree(description as *mut c_void);
        }
    }
    Some(plain)
}

/// Folder where the helper leaves its file.
fn cache_dir() -> PathBuf {
    wg::data_dir().join("cache")
}

/// Text of the helper's file: `SEP name \n redacted .conf \n` for each tunnel.
fn encode(confs: &[(String, String)]) -> String {
    let mut s = String::new();
    for (name, conf) in confs {
        s.push(SEP);
        s.push_str(name);
        s.push('\n');
        s.push_str(conf);
        s.push('\n');
    }
    s
}

fn decode(text: &str) -> HashMap<String, String> {
    text.split(SEP)
        .filter_map(|chunk| {
            let (name, conf) = chunk.split_once('\n')?;
            let name = name.trim();
            (!name.is_empty()).then(|| (name.to_string(), conf.trim_end_matches('\n').to_string()))
        })
        .collect()
}

/// Entry point of `wgctui sysdump <file>`, started as SYSTEM by the scheduled task. Returns the
/// process exit code.
pub fn run_helper(out: &Path) -> i32 {
    // Only write where wgctui's own (restricted) cache folder is.
    let in_cache = out.parent().is_some_and(|p| p == cache_dir())
        && out.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("sysdump-"));
    if !in_cache {
        return 2;
    }
    let Ok(entries) = fs::read_dir(wg::official_dir()) else {
        return 3;
    };
    let mut confs: Vec<(String, String)> = Vec::new();
    for path in entries.filter_map(|e| e.ok()).map(|e| e.path()) {
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".conf.dpapi"))
        else {
            continue;
        };
        let Ok(blob) = fs::read(&path) else { continue };
        let Some(plain) = unprotect(&blob) else { continue };
        let text = String::from_utf8_lossy(&plain);
        let text = text.trim_start_matches('\u{feff}');
        confs.push((name.to_string(), wg::redact(text)));
    }
    let tmp = out.with_extension("tmp");
    if fs::write(&tmp, encode(&confs)).is_err() || fs::rename(&tmp, out).is_err() {
        return 4;
    }
    0
}

/// Run the helper as SYSTEM and return the redacted configuration of every tunnel of the app.
/// Needs Administrator rights (wgctui always runs elevated). Takes a second or two.
pub fn fetch() -> io::Result<HashMap<String, String>> {
    let exe = std::env::current_exe()?;
    let dir = cache_dir();
    fs::create_dir_all(&dir)?;
    let out = dir.join(format!("sysdump-{}.txt", std::process::id()));
    let _ = fs::remove_file(&out);

    // PowerShell single-quoted strings: a quote is escaped by doubling it.
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let argument = format!("sysdump \"{}\"", out.display());
    let script = format!(
        "$ErrorActionPreference='Stop'; $n='{TASK}'; \
         try {{ \
           $a=New-ScheduledTaskAction -Execute {exe} -Argument {arg}; \
           $s=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries \
              -ExecutionTimeLimit (New-TimeSpan -Minutes 1); \
           $p=New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest; \
           Register-ScheduledTask -TaskName $n -Action $a -Settings $s -Principal $p -Force | Out-Null; \
           Start-ScheduledTask -TaskName $n; \
           for ($i=0; $i -lt {POLLS} -and -not (Test-Path -LiteralPath {out}); $i++) {{ Start-Sleep -Milliseconds 250 }} \
         }} finally {{ \
           Unregister-ScheduledTask -TaskName $n -Confirm:$false -ErrorAction SilentlyContinue \
         }}",
        exe = q(&exe.to_string_lossy()),
        arg = q(&argument),
        out = q(&out.to_string_lossy()),
    );
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    let text = fs::read_to_string(&out);
    let _ = fs::remove_file(&out);
    match text {
        Ok(text) => Ok(decode(&text)),
        Err(e) => Err(io::Error::new(
            e.kind(),
            format!(
                "the SYSTEM helper left no result ({e}); {}",
                String::from_utf8_lossy(&status.stderr).trim()
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_file_round_trips() {
        let confs = vec![
            ("home".to_string(), "[Interface]\nAddress = 10.0.0.2/32\nPrivateKey = (hidden)".to_string()),
            ("work".to_string(), "[Interface]\nAddress = 10.1.0.2/32".to_string()),
        ];
        let map = decode(&encode(&confs));
        assert_eq!(map.len(), 2);
        assert_eq!(map["home"], confs[0].1);
        assert_eq!(map["work"], confs[1].1);
    }

    #[test]
    fn empty_file_gives_no_tunnels() {
        assert!(decode("").is_empty());
    }
}
