#!/bin/sh
# Uji ujung ke ujung dengan adb tiruan (butuh cargo dan slsh).
set -eu
cd "$(dirname "$0")/.."
cargo build --release -q
export DROIDPILOT_BIN="$PWD/target/release/droidpilot" DROIDPILOT_ADB="$PWD/devtools/fake/adb"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
: > "$tmp/app.apk"
"$DROIDPILOT_BIN" ui
"$DROIDPILOT_BIN" tap --text Masuk
FAKE_LOG="$tmp/log" "$DROIDPILOT_BIN" type -- "halo dunia; it's 100%s"
cat "$tmp/log"
slsh tests/smoke.sl "$tmp/app.apk" com.contoh.app Masuk
if FAKE_CRASH=1 slsh tests/smoke.sl "$tmp/app.apk" com.contoh.app Masuk; then
  echo "SALAH: crash tidak terdeteksi"; exit 1
else
  echo "OK: crash terdeteksi, exit bukan nol"
fi
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"tap","arguments":{"id":"login"}}}' \
  "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"run_script\",\"arguments\":{\"script\":\"smoke.sl\",\"args\":[\"$tmp/app.apk\",\"com.contoh.app\"]}}}" \
  | "$DROIDPILOT_BIN" mcp
echo "SEMUA CEK SELESAI"
