//! Siklus hidup emulator: setup, start (headless), stop.
use crate::adb::{self, tool, T};
use crate::proc::run;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Profile {
    /// Ringan (ATD).
    Light,
    /// AOSP biasa, screenshot normal.
    Visual,
    /// Google APIs: bisa menjalankan APK ARM di host x86_64 (API 30+).
    Google,
}

impl Profile {
    pub fn from_flags(visual: bool, google: bool) -> Self {
        match (google, visual) {
            (true, _) => Self::Google,
            (_, true) => Self::Visual,
            _ => Self::Light,
        }
    }
    fn avd(self) -> &'static str {
        match self {
            Self::Light => "droidpilot",
            Self::Visual => "droidpilot-visual",
            Self::Google => "droidpilot-google",
        }
    }
    fn tag(self) -> &'static str {
        match self {
            Self::Light => "aosp_atd",
            Self::Visual => "default",
            Self::Google => "google_apis",
        }
    }
    fn flag(self) -> &'static str {
        match self {
            Self::Light => "",
            Self::Visual => " --visual",
            Self::Google => " --google",
        }
    }
}

fn image(api: &str, profile: Profile) -> String {
    let abi = if cfg!(target_arch = "aarch64") { "arm64-v8a" } else { "x86_64" };
    let tag = profile.tag();
    format!("system-images;android-{api};{tag};{abi}")
}

fn avds() -> Result<Vec<String>, String> {
    let emu = tool("DROIDPILOT_EMULATOR", "emulator", "emulator");
    let out = run(Command::new(emu).arg("-list-avds"), T)?;
    Ok(out.text().lines().map(str::to_string).collect())
}

/// Interaktif (lisensi SDK harus disetujui manusia), jadi hanya tersedia di CLI.
pub fn setup(api: &str, profile: Profile) -> Result<String, String> {
    if api.is_empty() || !api.chars().all(|c| c.is_ascii_digit()) {
        return Err("--api harus angka, misalnya 34".into());
    }
    let img = image(api, profile);
    let name = profile.avd();
    let sdk = tool("DROIDPILOT_SDKMANAGER", "cmdline-tools/latest/bin", "sdkmanager");
    let ok = Command::new(sdk)
        .args(["--install", "platform-tools", "emulator", &img])
        .status()
        .map_err(|e| format!("sdkmanager tidak bisa dijalankan: {e}"))?
        .success();
    if !ok {
        return Err("sdkmanager gagal".into());
    }
    if avds()?.iter().any(|a| a == name) {
        return Ok(format!("AVD {name} sudah ada, tidak diubah"));
    }
    let avd = tool("DROIDPILOT_AVDMANAGER", "cmdline-tools/latest/bin", "avdmanager");
    let mut child = Command::new(avd)
        .args(["create", "avd", "--name", name, "--package", &img])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("avdmanager tidak bisa dijalankan: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"no\n");
    }
    if child.wait().map_err(|e| e.to_string())?.success() {
        Ok(format!("AVD {name} dibuat dari {img}"))
    } else {
        Err("avdmanager gagal".into())
    }
}

fn booted() -> bool {
    adb::raw(&["shell", "getprop sys.boot_completed"], Duration::from_secs(10))
        .map(|o| o.ok && o.text() == "1")
        .unwrap_or(false)
}

pub fn start(profile: Profile, wipe: bool, timeout: u64) -> Result<String, String> {
    if booted() {
        return Ok(format!("{} sudah berjalan (profil tidak diperiksa; jalankan stop dulu untuk ganti profil)", adb::serial()));
    }
    let name = profile.avd();
    if !avds()?.iter().any(|a| a == name) {
        return Err(format!("AVD {name} belum ada. Jalankan: droidpilot setup{}", profile.flag()));
    }
    let log_path = std::env::temp_dir().join(format!("droidpilot-{}.log", adb::port()));
    let log = std::fs::File::create(&log_path).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(tool("DROIDPILOT_EMULATOR", "emulator", "emulator"));
    cmd.args(["-avd", name, "-port", &adb::port().to_string()])
        .args(["-no-window", "-no-audio", "-no-boot-anim", "-no-snapshot"])
        .args(["-camera-back", "none", "-camera-front", "none"])
        .args(["-gpu", "swiftshader_indirect", "-memory", "2048", "-cores", "2"]);
    if wipe {
        cmd.arg("-wipe-data");
    }
    cmd.stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd.spawn().map_err(|e| format!("emulator tidak bisa dijalankan: {e}"))?;

    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(timeout) {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Err(format!("emulator berhenti ({status}). Lihat log: {}", log_path.display()));
        }
        if booted() {
            for k in ["window_animation_scale", "transition_animation_scale", "animator_duration_scale"] {
                adb::shell(&format!("settings put global {k} 0"))?;
            }
            return Ok(format!("{} siap dalam {} detik", adb::serial(), begin.elapsed().as_secs()));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    let _ = child.kill();
    Err(format!("boot melewati {timeout} detik. Lihat log: {}", log_path.display()))
}

pub fn stop() -> Result<String, String> {
    adb::adb(&["emu", "kill"], T)?;
    Ok(format!("{} dimatikan", adb::serial()))
}

/// Err bila ada yang kurang, supaya exit code bukan nol.
pub fn doctor() -> Result<String, String> {
    let mut lines = Vec::new();
    let checks = [
        ("adb", tool("DROIDPILOT_ADB", "platform-tools", "adb"), "version"),
        ("emulator", tool("DROIDPILOT_EMULATOR", "emulator", "emulator"), "-version"),
        ("slsh (S-Lang)", "slsh".into(), "--version"),
    ];
    for (label, path, arg) in checks {
        // Tampilkan path dan alasan gagal, supaya tidak perlu menebak.
        lines.push(match run(Command::new(&path).arg(arg), T) {
            Ok(o) if o.ok => format!("OK     {label}"),
            Ok(o) => {
                let all = format!("{}\n{}", o.text(), o.stderr);
                let tail: Vec<_> = all.lines().filter(|l| !l.trim().is_empty()).collect();
                let tail = tail[tail.len().saturating_sub(5)..].join("\n         ");
                let code = o.code.map_or("sinyal".into(), |c| c.to_string());
                format!("KURANG {label}: {} {arg} keluar dengan kode {code}\n         {tail}", path.display())
            }
            Err(e) => format!("KURANG {label}: {e}"),
        });
    }
    if cfg!(target_os = "linux") {
        let kvm = std::fs::OpenOptions::new().read(true).write(true).open("/dev/kvm").is_ok();
        lines.push(format!("{} akses /dev/kvm (tanpa ini emulator sangat lambat/gagal)", if kvm { "OK    " } else { "KURANG" }));
    }
    let report = lines.join("\n");
    if lines.iter().any(|l| l.starts_with("KURANG")) {
        Err(format!("belum siap\n{report}"))
    } else {
        Ok(report)
    }
}
