mod adb;
mod emulator;
mod mcp;
mod proc;
mod tools;
mod ui;

use serde_json::{Map, Value};
use std::process::ExitCode;

const HELP: &str = "droidpilot - emulator Android untuk AI agent

  doctor                         cek kebutuhan sistem
  setup [--visual|--google] [--api 34]  unduh image dan buat AVD
  start [--visual|--google] [--wipe]    nyalakan emulator headless
  stop | status
  install <apk> | uninstall <package> | launch <package>
  ui                             daftar elemen layar
  tap --text T | --id I | --x X --y Y
  type <teks> | key <back|home|enter|tab|delete> | swipe <up|down|left|right>
  wait --text T [--timeout 20]
  clear_logs | crashes <package> | screenshot [path]
  mcp                            jalankan server MCP (stdio)";

fn parse(cmd: &str, rest: &[String]) -> Result<Value, String> {
    let positional = match cmd {
        "install" => Some("apk"),
        "uninstall" | "launch" | "crashes" => Some("package"),
        "type" => Some("text"),
        "key" => Some("name"),
        "swipe" => Some("direction"),
        "screenshot" => Some("path"),
        _ => None,
    };
    let mut map = Map::new();
    let mut it = rest.iter();
    let mut literal = false;
    while let Some(arg) = it.next() {
        if !literal && arg == "--" {
            literal = true;
        } else if let Some(key) = arg.strip_prefix("--").filter(|_| !literal) {
            let value = if key == "visual" || key == "google" || key == "wipe" {
                "true".to_string()
            } else {
                it.next().ok_or_else(|| format!("{arg} butuh nilai"))?.clone()
            };
            map.insert(key.into(), value.into());
        } else {
            match positional.filter(|k| !map.contains_key(*k)) {
                Some(k) => map.insert(k.into(), arg.clone().into()),
                None => return Err(format!("argumen tidak terduga: {arg}")),
            };
        }
    }
    Ok(Value::Object(map))
}

fn run(args: &[String]) -> Result<String, String> {
    let Some(cmd) = args.first() else { return Ok(HELP.into()) };
    match cmd.as_str() {
        "help" | "--help" | "-h" => Ok(HELP.into()),
        "doctor" => emulator::doctor(),
        "mcp" => mcp::serve().map(|_| String::new()).map_err(|e| e.to_string()),
        "run_script" => Err("dari terminal jalankan langsung: slsh tests/nama.sl".into()),
        "setup" => {
            let a = parse(cmd, &args[1..])?;
            let profile = emulator::Profile::from_flags(a["visual"].is_string(), a["google"].is_string());
            emulator::setup(a["api"].as_str().unwrap_or("34"), profile)
        }
        _ => match tools::call(cmd, &parse(cmd, &args[1..])?)? {
            tools::Reply::Text(t) | tools::Reply::Png(_, t) => Ok(t),
        },
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(out) => {
            if !out.is_empty() {
                println!("{out}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
