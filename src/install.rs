//! Windows: `wgctui install` / `wgctui uninstall`.
//!
//! `install` copies the executable to `%ProgramFiles%\wgctui` and adds that folder to the system
//! `PATH`, so `wgctui` works from `cmd`, PowerShell and Windows Terminal. `uninstall` undoes it
//! (settings in `%ProgramData%\wgctui` are kept).
//!
//! Both need Administrator rights; `wg::ensure_root` asks for them through UAC first, keeping the
//! arguments.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
use std::os::windows::process::CommandExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install,
    Uninstall,
    Help,
}

/// The management command in the program arguments, if there is one.
pub fn action(args: &[String]) -> Option<Action> {
    match args.first().map(|a| a.trim_start_matches('-').to_ascii_lowercase()).as_deref() {
        Some("install") => Some(Action::Install),
        Some("uninstall") => Some(Action::Uninstall),
        Some("help" | "h" | "?") => Some(Action::Help),
        _ => None,
    }
}

pub fn install_dir() -> PathBuf {
    env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
        .join("wgctui")
}

pub const HELP: &str = "wgctui - WireGuard tunnel manager\n\
\n\
Usage:\n\
  wgctui              open the interface (asks for Administrator rights)\n\
  wgctui install      install to %ProgramFiles%\\wgctui and add it to PATH\n\
  wgctui uninstall    remove it and take it out of PATH\n\
  wgctui help         this text\n";

/// PowerShell that adds (`add`) or removes the folder from the machine `PATH`, keeping the
/// value as `REG_EXPAND_SZ` so entries such as `%SystemRoot%` keep expanding.
fn path_script(dir: &Path, add: bool) -> String {
    let dir = dir.to_string_lossy().replace('\'', "''");
    format!(
        "$d='{dir}'; \
         $k=[Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment',$true); \
         $p=[string]$k.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); \
         $parts=@($p -split ';' | Where-Object {{ $_ -ne '' -and $_.TrimEnd('\\') -ne $d.TrimEnd('\\') }}); \
         if ({}) {{ $parts += $d }}; \
         $k.SetValue('Path',($parts -join ';'),[Microsoft.Win32.RegistryValueKind]::ExpandString); \
         $k.Close()",
        if add { "$true" } else { "$false" }
    )
}

fn set_path(dir: &Path, add: bool) -> io::Result<()> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &path_script(dir, add)])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    broadcast_environment_change();
    Ok(())
}

#[link(name = "user32")]
extern "system" {
    fn SendMessageTimeoutW(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: *const u16,
        flags: u32,
        timeout_ms: u32,
        result: *mut usize,
    ) -> isize;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
}

/// Tell running programs (Explorer, new terminals) that the environment changed, so `wgctui` is
/// found without logging out.
fn broadcast_environment_change() {
    const HWND_BROADCAST: isize = 0xFFFF;
    const WM_SETTINGCHANGE: u32 = 0x001A;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    let name: Vec<u16> = "Environment\0".encode_utf16().collect();
    let mut result = 0usize;
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            name.as_ptr(),
            SMTO_ABORTIFHUNG,
            3000,
            &mut result,
        );
    }
}

fn do_install() -> Result<String, String> {
    let exe = env::current_exe().map_err(|e| format!("Could not locate the executable: {e}"))?;
    let dir = install_dir();
    let dest = dir.join("wgctui.exe");
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let same = fs::canonicalize(&exe).ok() == fs::canonicalize(&dest).ok();
    if !same {
        fs::copy(&exe, &dest).map_err(|e| {
            format!("Could not copy to {} (is wgctui running from there?): {e}", dest.display())
        })?;
    }
    set_path(&dir, true).map_err(|e| format!("Could not update PATH: {e}"))?;
    Ok(format!(
        "Installed to {}\nAdded to the system PATH. Open a NEW cmd / PowerShell window and run: wgctui",
        dest.display()
    ))
}

fn do_uninstall() -> Result<String, String> {
    let dir = install_dir();
    set_path(&dir, false).map_err(|e| format!("Could not update PATH: {e}"))?;
    if dir.exists() && fs::remove_dir_all(&dir).is_err() {
        // The running executable cannot delete itself: let a helper do it once we have exited.
        let _ = Command::new("cmd")
            .args(["/C", "ping -n 3 127.0.0.1 >nul & rmdir /s /q"])
            .arg(&dir)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    Ok(format!(
        "Removed {} and took it out of the system PATH.\nSettings in %ProgramData%\\wgctui were kept.",
        dir.display()
    ))
}

/// True when this process owns its console (it was opened just for us, e.g. by the UAC
/// relaunch): the window would vanish before the messages can be read.
fn owns_console() -> bool {
    let mut list = [0u32; 2];
    unsafe { GetConsoleProcessList(list.as_mut_ptr(), 2) == 1 }
}

/// Run a management command and return the exit code.
pub fn run(action: Action) -> i32 {
    let result = match action {
        Action::Help => Ok(HELP.to_string()),
        Action::Install => do_install(),
        Action::Uninstall => do_uninstall(),
    };
    let code = match &result {
        Ok(msg) => {
            println!("{msg}");
            0
        }
        Err(msg) => {
            eprintln!("{msg}");
            1
        }
    };
    if owns_console() {
        println!("\nPress Enter to close.");
        let _ = io::stdin().read_line(&mut String::new());
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &str) -> Vec<String> {
        vec![s.to_string()]
    }

    #[test]
    fn recognizes_the_commands() {
        assert_eq!(action(&a("install")), Some(Action::Install));
        assert_eq!(action(&a("--install")), Some(Action::Install));
        assert_eq!(action(&a("Uninstall")), Some(Action::Uninstall));
        assert_eq!(action(&a("--help")), Some(Action::Help));
        assert_eq!(action(&a("wg0")), None);
        assert_eq!(action(&[]), None);
    }

    #[test]
    fn path_script_quotes_the_folder_and_keeps_expand_sz() {
        let s = path_script(Path::new(r"C:\Program Files\wg'ctui"), true);
        assert!(s.contains("wg''ctui"));
        assert!(s.contains("ExpandString"));
        assert!(s.contains("DoNotExpandEnvironmentNames"));
        assert!(s.contains("if ($true)"));
        assert!(path_script(Path::new("x"), false).contains("if ($false)"));
    }
}
