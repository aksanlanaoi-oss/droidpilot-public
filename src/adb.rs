//! Pembungkus adb. Selalu memakai serial tertentu agar HP fisik tidak ikut terkena.
use crate::proc::{run, Out};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub const T: Duration = Duration::from_secs(30);

/// Cari alat SDK: variabel env khusus, lalu $ANDROID_HOME, lalu PATH.
pub fn tool(env: &str, subdir: &str, name: &str) -> PathBuf {
    if let Some(p) = std::env::var_os(env) {
        return p.into();
    }
    if let Some(home) = std::env::var_os("ANDROID_HOME") {
        let p = PathBuf::from(home).join(subdir).join(name);
        if p.exists() {
            return p;
        }
    }
    name.into()
}

pub fn port() -> u16 {
    std::env::var("DROIDPILOT_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(5554)
}

pub fn serial() -> String {
    std::env::var("DROIDPILOT_SERIAL").unwrap_or_else(|_| format!("emulator-{}", port()))
}

pub fn raw(args: &[&str], timeout: Duration) -> Result<Out, String> {
    let adb = tool("DROIDPILOT_ADB", "platform-tools", "adb");
    run(Command::new(adb).arg("-s").arg(serial()).args(args), timeout)
}

/// Jalankan adb dan anggap exit code bukan nol sebagai error.
pub fn adb(args: &[&str], timeout: Duration) -> Result<Out, String> {
    let out = raw(args, timeout)?;
    if out.ok {
        Ok(out)
    } else {
        Err(format!("adb {} gagal: {} {}", args.join(" "), out.stderr, out.text()))
    }
}

pub fn shell(cmd: &str) -> Result<String, String> {
    adb(&["shell", cmd], T).map(|o| o.text())
}

/// Kutip untuk shell di perangkat (adb shell menafsirkan ulang argumennya).
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

pub fn check_package(p: &str) -> Result<&str, String> {
    let valid = !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    if valid {
        Ok(p)
    } else {
        Err(format!("nama package tidak valid: {p:?}"))
    }
}
