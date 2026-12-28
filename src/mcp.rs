//! Server MCP minimal (JSON-RPC 2.0, satu pesan per baris lewat stdio).
use crate::tools::{self, Reply};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

fn tool(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({"name": name, "description": desc,
           "inputSchema": {"type": "object", "properties": props, "required": required}})
}

fn tool_list() -> Value {
    let s = json!({"type": "string"});
    let i = json!({"type": "integer"});
    let b = json!({"type": "boolean"});
    let target = json!({"text": s, "id": s, "x": i, "y": i});
    json!([
        tool("start", "Nyalakan emulator headless dan tunggu sampai boot", json!({"visual": b, "google": b, "wipe": b, "timeout": i}), &[]),
        tool("stop", "Matikan emulator", json!({}), &[]),
        tool("status", "Status emulator", json!({}), &[]),
        tool("install", "Pasang file APK", json!({"apk": s}), &["apk"]),
        tool("uninstall", "Hapus aplikasi", json!({"package": s}), &["package"]),
        tool("launch", "Buka aplikasi", json!({"package": s}), &["package"]),
        tool("ui", "Daftar elemen di layar beserta koordinat. Utamakan ini daripada screenshot", json!({}), &[]),
        tool("tap", "Tap elemen lewat text, id, atau x+y", target, &[]),
        tool("type", "Ketik teks ASCII ke kolom yang aktif", json!({"text": s}), &["text"]),
        tool("key", "Tekan tombol", json!({"name": {"type": "string", "enum": ["back", "home", "enter", "tab", "delete"]}}), &["name"]),
        tool("swipe", "Geser layar", json!({"direction": {"type": "string", "enum": ["up", "down", "left", "right"]}}), &["direction"]),
        tool("wait", "Tunggu sampai text/id muncul", json!({"text": s, "id": s, "timeout": i}), &[]),
        tool("clear_logs", "Bersihkan log crash sebelum tes", json!({}), &[]),
        tool("crashes", "Periksa crash/ANR sebuah package", json!({"package": s}), &["package"]),
        tool("screenshot", "Ambil gambar layar (andal di profil visual)", json!({"path": s}), &[]),
        tool("run_script", "Jalankan skrip uji S-Lang dari folder tes",
             json!({"script": s, "args": {"type": "array", "items": s}}), &["script"]),
    ])
}

fn call_result(params: &Value) -> Value {
    let name = params["name"].as_str().unwrap_or("");
    let (content, is_error) = match tools::call(name, &params["arguments"]) {
        Ok(Reply::Text(t)) => (json!([{"type": "text", "text": t}]), false),
        Ok(Reply::Png(png, t)) => (
            json!([{"type": "text", "text": t},
                   {"type": "image", "data": STANDARD.encode(png), "mimeType": "image/png"}]),
            false,
        ),
        Err(e) => (json!([{"type": "text", "text": e}]), true),
    };
    json!({"content": content, "isError": is_error})
}

fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone(); // notifikasi tidak dibalas
    let result = match msg["method"].as_str().unwrap_or("") {
        "initialize" => json!({
            "protocolVersion": msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "droidpilot", "version": env!("CARGO_PKG_VERSION")}
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tool_list()}),
        "tools/call" => call_result(&msg["params"]),
        _ => return Some(json!({"jsonrpc": "2.0", "id": id,
                                "error": {"code": -32601, "message": "method tidak dikenal"}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

pub fn serve() -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&msg),
            Err(_) => Some(json!({"jsonrpc": "2.0", "id": null,
                                  "error": {"code": -32700, "message": "JSON tidak valid"}})),
        };
        if let Some(r) = reply {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}
