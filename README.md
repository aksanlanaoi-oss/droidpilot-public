# droidpilot

Emulator Android headless untuk AI agent guna menguji APK. Inti ditulis dengan Rust, skrip uji dengan S-Lang (`slsh`).

Ini bukan emulator baru: droidpilot mengendalikan Android Emulator resmi Google lewat `adb`.

## Kebutuhan
- Komputer x86_64 dengan virtualisasi aktif (Linux: akses `/dev/kvm`), atau Mac Apple Silicon
- Rust, Java (untuk sdkmanager), Android SDK Command-line Tools
- `slsh` (Ubuntu/Debian: `sudo apt install slsh`)
- Dibuat untuk Linux/macOS. Windows belum didukung atau diuji.

## Pasang
```sh
export ANDROID_HOME="$HOME/Android/Sdk"   # cmdline-tools ada di $ANDROID_HOME/cmdline-tools/latest
cargo install --path .
droidpilot doctor      # "KURANG" pada adb/emulator wajar sebelum setup
droidpilot setup       # setujui lisensi SDK saat diminta
droidpilot start
```

## Tiga profil
| Profil | Perintah | Untuk |
|---|---|---|
| Ringan (default) | `setup`, `start` | image `aosp_atd`: hemat CPU/RAM, agent membaca layar lewat `ui` |
| Visual | `setup --visual`, `start --visual` | AOSP biasa, jika butuh screenshot |
| Google | `setup --google`, `start --google` | APK khusus ARM (arm64) di PC x86_64, API 30+ |

Image ATD mematikan hardware rendering, jadi screenshot di profil ringan bisa gagal atau kosong.

## Pakai dari terminal
```sh
droidpilot install app.apk
droidpilot launch com.contoh.app
droidpilot ui
droidpilot tap --text "Masuk"
droidpilot type "halo"
droidpilot crashes com.contoh.app
droidpilot stop
```

## Pakai dari AI agent (MCP)
Tambahkan ke konfigurasi MCP agent Anda (format umum, sesuaikan dengan klien):
```json
{
  "mcpServers": {
    "droidpilot": {
      "command": "droidpilot",
      "args": ["mcp"],
      "env": {
        "ANDROID_HOME": "/home/anda/Android/Sdk",
        "DROIDPILOT_SCRIPTS": "/path/ke/droidpilot/tests"
      }
    }
  }
}
```
Jika `droidpilot` tidak ada di PATH klien, isi `command` dengan path lengkap.
Boot pertama bisa lama. Kalau klien MCP kehabisan waktu, jalankan `droidpilot start` dari terminal dulu.

## Skrip uji S-Lang
```sh
slsh tests/smoke.sl app.apk com.contoh.app "Masuk"
```
Exit code 0 berarti lulus. Fungsi yang tersedia ada di `lib/droid.sl`.
Skrip `.sl` dapat menjalankan perintah apa pun di komputer Anda, jadi periksa dulu skrip buatan agent sebelum menjalankannya, dan jangan biarkan agent menulis ke folder tes tanpa pengawasan.

## Pengaturan
`DROIDPILOT_PORT` (default 5554), `DROIDPILOT_SERIAL`, `DROIDPILOT_ADB`, `DROIDPILOT_EMULATOR`, `DROIDPILOT_BIN`.
Secara default hanya `emulator-5554` yang disentuh, bukan HP fisik yang tercolok.
APK yang tidak dipercaya tetap bisa mengakses jaringan dari emulator.

## Batasan
- `type` hanya ASCII satu baris.
- Layar game/canvas/WebView tertentu tidak muncul di `ui`.
- APK yang hanya berisi library ARM butuh profil `--google` di emulator x86_64.

## Bukti di emulator asli lewat GitHub Actions
Taruh APK di folder `apk/`, push ke repo GitHub Anda, lalu jalankan workflow **Uji emulator asli** (tab Actions). Workflow memakai runner Linux ber-KVM. APK ikut tersimpan di repo, jadi pakai repo private bila perlu.

## Uji kode
```sh
cargo test
sh devtools/check.sh   # memakai adb tiruan, bukan emulator asli
```

## Terbukti di emulator asli (2026-12-29)
Alur penuh install APK, buka aplikasi, dan cek crash/ANR sudah terbukti jalan di Android Emulator asli (profil `--google`, API 34, x86_64) lewat workflow GitHub Actions **Uji emulator asli** di runner Linux ber-KVM, termasuk APK arm64 setelah pengemasan native library-nya diperbaiki (`useLegacyPackaging = true`). Unit test (`cargo test`) dan uji `devtools/check.sh` dengan adb tiruan juga lulus.

## Lisensi
MIT — lihat [LICENSE](LICENSE).
