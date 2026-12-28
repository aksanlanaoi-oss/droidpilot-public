//! Semua aksi. Dipakai bersama oleh CLI dan server MCP.
use crate::adb::{self, check_package, quote, T};
use crate::{emulator, proc, ui};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

pub enum Reply {
    Text(String),
    Png(Vec<u8>, String),
}

fn opt(a: &Value, k: &str) -> Option<String> {
    match a.get(k)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn req(a: &Value, k: &str) -> Result<String, String> {
    opt(a, k).ok_or_else(|| format!("argumen '{k}' wajib diisi"))
}

fn num(a: &Value, k: &str, default: Option<i64>) -> Result<i64, String> {
    match opt(a, k) {
        Some(s) => s.parse().map_err(|_| format!("'{k}' harus angka")),
        None => default.ok_or_else(|| format!("argumen '{k}' wajib diisi")),
    }
}

fn flag(a: &Value, k: &str) -> bool {
    opt(a, k).as_deref() == Some("true")
}

fn install(apk: &str) -> Result<String, String> {
    if !Path::new(apk).is_file() {
        return Err(format!("file APK tidak ditemukan: {apk}"));
    }
    let out = adb::adb(&["install", "-r", "-g", apk], Duration::from_secs(300))?;
    if out.text().contains("Success") {
        Ok(format!("terpasang: {apk}"))
    } else {
        Err(format!("instalasi gagal: {} {}", out.text(), out.stderr))
    }
}

fn launch(pkg: &str) -> Result<String, String> {
    let pkg = check_package(pkg)?;
    let res = adb::shell(&format!(
        "cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.LAUNCHER {pkg}"
    ))?;
    let comp = res.lines().last().filter(|l| l.contains('/'));
    let comp = comp.ok_or_else(|| format!("tidak ada activity LAUNCHER untuk {pkg}"))?.trim();
    let out = adb::shell(&format!("am start -W -n {}", quote(comp)))?;
    if out.contains("Error") {
        Err(out)
    } else {
        Ok(format!("dibuka: {comp}"))
    }
}

/// `input text` hanya andal untuk ASCII; spasi ditulis %s.
pub fn text_chunks(text: &str) -> Result<Vec<String>, String> {
    if !text.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
        return Err("hanya teks ASCII satu baris yang didukung".into());
    }
    // Pisahkan setelah '%' agar "%s" asli tidak berubah jadi spasi.
    Ok(text.split_inclusive('%').map(|c| c.replace(' ', "%s")).collect())
}

fn locate(a: &Value) -> Result<(i32, i32), String> {
    let (text, id) = (opt(a, "text"), opt(a, "id"));
    if text.is_none() && id.is_none() {
        return Ok((num(a, "x", None)? as i32, num(a, "y", None)? as i32));
    }
    let els = ui::dump()?;
    let hits = ui::find(&els, text.as_deref(), id.as_deref());
    match hits[..] {
        [e] => Ok((e.x, e.y)),
        [] => Err("elemen tidak ditemukan; panggil 'ui' untuk melihat layar".into()),
        _ => Err(format!(
            "lebih dari satu cocok, tap pakai x,y:\n{}",
            hits.iter().map(|e| e.line()).collect::<Vec<_>>().join("\n")
        )),
    }
}

fn wait(a: &Value) -> Result<String, String> {
    let (text, id) = (opt(a, "text"), opt(a, "id"));
    if text.as_deref().unwrap_or("").is_empty() && id.is_none() {
        return Err("isi 'text' atau 'id'".into());
    }
    let limit = Duration::from_secs(num(a, "timeout", Some(20))?.clamp(1, 600) as u64);
    let begin = Instant::now();
    loop {
        let seen = ui::dump().map(|els| !ui::find(&els, text.as_deref(), id.as_deref()).is_empty());
        match seen {
            Ok(true) => return Ok("ditemukan".into()),
            _ if begin.elapsed() >= limit => {
                return Err(match seen {
                    Err(e) => e,
                    _ => format!("tidak muncul dalam {} detik: {}", limit.as_secs(), text.or(id).unwrap_or_default()),
                })
            }
            _ => sleep(Duration::from_millis(500)),
        }
    }
}

/// Apakah log menyebut package ini (termasuk proses "pkg:remote")?
pub fn mentions(line: &str, pkg: &str) -> bool {
    line.split(|c: char| c.is_whitespace() || ",<>[]()".contains(c))
        .any(|t| t == pkg || t.strip_prefix(pkg).is_some_and(|r| r.starts_with(':')))
}

fn crashes(pkg: &str) -> Result<String, String> {
    let pkg = check_package(pkg)?;
    let crash = adb::adb(&["logcat", "-b", "crash", "-d"], T)?.text();
    let events = adb::adb(&["logcat", "-b", "events", "-d", "-s", "am_anr:*"], T)?.text();
    let anr: Vec<_> = events.lines().filter(|l| l.contains("am_anr") && mentions(l, pkg)).collect();
    let crashed = crash.lines().any(|l| mentions(l, pkg));
    if !crashed && anr.is_empty() {
        return Ok(format!("tidak ada crash/ANR untuk {pkg}"));
    }
    let tail: Vec<_> = crash.lines().rev().take(60).collect();
    let tail: Vec<_> = tail.into_iter().rev().collect();
    let head = if crashed { "CRASH" } else { "ANR" };
    Err(format!("{head} terdeteksi pada {pkg}\n{}\n{}", anr.join("\n"), if crashed { tail.join("\n") } else { String::new() }))
}

fn screenshot(path: &str) -> Result<Reply, String> {
    if !path.ends_with(".png") {
        return Err("path screenshot harus berakhiran .png".into());
    }
    let out = adb::adb(&["exec-out", "screencap", "-p"], T)?;
    if !out.stdout.starts_with(b"\x89PNG") {
        return Err("screenshot gagal. Image ATD mematikan rendering; pakai profil --visual".into());
    }
    std::fs::write(path, &out.stdout).map_err(|e| format!("gagal menulis {path}: {e}"))?;
    Ok(Reply::Png(out.stdout, format!("disimpan ke {path}")))
}

/// Hanya file .sl di dalam folder tes yang boleh dijalankan lewat MCP.
pub fn script_in(dir: &Path, script: &str) -> Result<PathBuf, String> {
    let dir = dir.canonicalize().map_err(|e| format!("folder tes tidak ada: {e}"))?;
    let p = dir.join(script).canonicalize().map_err(|e| format!("skrip tidak ada: {e}"))?;
    if p.starts_with(&dir) && p.extension().is_some_and(|x| x == "sl") {
        Ok(p)
    } else {
        Err("skrip harus file .sl di dalam folder tes".into())
    }
}

fn run_script(a: &Value) -> Result<String, String> {
    let dir = std::env::var("DROIDPILOT_SCRIPTS").unwrap_or_else(|_| "tests".into());
    let script = script_in(Path::new(&dir), &req(a, "script")?)?;
    let args: Vec<&str> = a
        .get("args")
        .and_then(Value::as_array)
        .map(|v| v.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let out = proc::run(
        Command::new("slsh").arg(script).args(args).env("DROIDPILOT_BIN", exe),
        Duration::from_secs(900),
    )?;
    let log = format!("{}\n{}", out.text(), out.stderr);
    if out.ok {
        Ok(format!("LULUS\n{}", log.trim()))
    } else {
        Err(format!("GAGAL\n{}", log.trim()))
    }
}

pub fn call(name: &str, a: &Value) -> Result<Reply, String> {
    let text = match name {
        "start" => emulator::start(emulator::Profile::from_flags(flag(a, "visual"), flag(a, "google")), flag(a, "wipe"), num(a, "timeout", Some(300))?.max(1) as u64)?,
        "stop" => emulator::stop()?,
        "status" => {
            let o = adb::raw(&["get-state"], T)?;
            format!("{}: {}", adb::serial(), if o.ok { o.text() } else { "mati".into() })
        }
        "install" => install(&req(a, "apk")?)?,
        "uninstall" => {
            let pkg = req(a, "package")?;
            adb::adb(&["uninstall", check_package(&pkg)?], T)?.text()
        }
        "launch" => launch(&req(a, "package")?)?,
        "ui" => {
            let els = ui::dump()?;
            if els.is_empty() {
                "(layar tanpa elemen)".into()
            } else {
                els.iter().map(ui::Element::line).collect::<Vec<_>>().join("\n")
            }
        }
        "tap" => {
            let (x, y) = locate(a)?;
            adb::shell(&format!("input tap {x} {y}"))?;
            format!("tap ({x},{y})")
        }
        "type" => {
            for chunk in text_chunks(&req(a, "text")?)? {
                adb::shell(&format!("input text {}", quote(&chunk)))?;
            }
            "teks diketik".into()
        }
        "key" => {
            let code = match req(a, "name")?.as_str() {
                "back" => 4,
                "home" => 3,
                "enter" => 66,
                "tab" => 61,
                "delete" => 67,
                k => return Err(format!("tombol tidak dikenal: {k}")),
            };
            adb::shell(&format!("input keyevent {code}"))?;
            "tombol ditekan".into()
        }
        "swipe" => {
            // Ukuran layar aktif: "Override size" (kalau ada) muncul di baris terakhir.
            let size = adb::shell("wm size")?;
            let (w, h) = size
                .lines()
                .last()
                .and_then(|l| l.rsplit(' ').next())
                .and_then(|s| s.split_once('x'))
                .and_then(|(w, h)| Some((w.parse::<i32>().ok()?, h.parse::<i32>().ok()?)))
                .ok_or("ukuran layar tidak terbaca")?;
            let (cx, cy) = (w / 2, h / 2);
            let (x1, y1, x2, y2) = match req(a, "direction")?.as_str() {
                "up" => (cx, h * 3 / 4, cx, h / 4),
                "down" => (cx, h / 4, cx, h * 3 / 4),
                "left" => (w * 4 / 5, cy, w / 5, cy),
                "right" => (w / 5, cy, w * 4 / 5, cy),
                d => return Err(format!("arah tidak dikenal: {d}")),
            };
            adb::shell(&format!("input swipe {x1} {y1} {x2} {y2} 250"))?;
            "swipe".into()
        }
        "wait" => wait(a)?,
        "clear_logs" => {
            adb::adb(&["logcat", "-b", "crash", "-b", "events", "-c"], T)?;
            "log dibersihkan".into()
        }
        "crashes" => crashes(&req(a, "package")?)?,
        "screenshot" => return screenshot(&opt(a, "path").unwrap_or_else(|| "screenshot.png".into())),
        "run_script" => run_script(a)?,
        _ => return Err(format!("perintah tidak dikenal: {name}")),
    };
    Ok(Reply::Text(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_text() {
        assert_eq!(text_chunks("a b").unwrap(), ["a%sb"]);
        assert_eq!(text_chunks("50%s").unwrap(), ["50%", "s"]);
        assert!(text_chunks("é").is_err());
        assert_eq!(quote("a'; reboot"), r"'a'\''; reboot'");
        assert!(check_package("a;reboot").is_err());
    }

    #[test]
    fn matches_package_exactly() {
        assert!(mentions("E AndroidRuntime: Process: com.x, PID: 1", "com.x"));
        assert!(mentions(">>> com.x:remote <<<", "com.x"));
        assert!(!mentions("Process: com.xylophone, PID: 1", "com.x"));
    }

    #[test]
    fn script_stays_in_dir() {
        assert!(script_in(Path::new("tests"), "smoke.sl").is_ok());
        assert!(script_in(Path::new("tests"), "../lib/droid.sl").is_err());
    }
}
