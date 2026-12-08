# PRD — Sendme

> Kirim foto & video dari HP ke laptop lewat WiFi. Di HP tidak perlu install apa pun, cukup scan QR.

| | |
|---|---|
| Status | v0.1 — M0–M4 selesai (uji iPhone belum) |
| Tanggal | 8 Desember 2026 |
| Platform | Windows 10/11 (desktop) · Android Chrome & iPhone Safari (sisi HP, lewat browser) |
| Stack | Rust + Tauri v2, React 19 + TypeScript + Tailwind CSS 4 (sama seperti Kairo & Vaulty) |
| Bahasa UI | Inggris |
| Dokumen terkait | [PRODUCT.md](PRODUCT.md) · [DESIGN.md](DESIGN.md) · [AGENTS.md](AGENTS.md) |

---

## 1. Masalah

Memindahkan foto dan video dari HP ke laptop masih merepotkan:
- Kabel USB butuh kabel yang cocok, dan di iPhone harus lewat dialog "Trust this computer" serta struktur folder DCIM yang membingungkan.
- Cloud (Google Photos, iCloud, Drive) butuh internet dan kuota, menurunkan kualitas atau lambat untuk video besar, dan file harus diunduh ulang di laptop.
- WhatsApp atau Telegram mengompres file dan menghapus tanggal aslinya.
- Aplikasi transfer lain biasanya harus di-install di HP, dan tidak ada yang bisa langsung mengirim **1 album** menjadi 1 folder rapi di laptop.

## 2. Tujuan

1. Kirim foto/video dari HP ke laptop dalam **≤ 3 langkah**: scan QR → pilih → kirim.
2. File tiba **utuh**: kualitas, nama, dan tanggal asli tetap sama.
3. **Kirim 1 album sekaligus**, dan di laptop album itu menjadi 1 folder bernama album.
4. Jalan di **Android dan iPhone** tanpa install aplikasi di HP.
5. **Aman** di WiFi bersama: hanya HP yang memindai QR sesi ini yang bisa mengirim.

### Bukan tujuan (v1)
- Kirim dari laptop ke HP (rencana v2).
- Sinkronisasi otomatis atau backup terjadwal.
- Transfer lewat internet atau antar-jaringan. Hanya jaringan lokal yang sama.
- Melanjutkan file besar yang terputus di tengah jalan (resume). Di v1 file tersebut dikirim ulang dari awal.
- macOS dan Linux.
- Aplikasi native Android/iOS.

## 3. Pengguna

**Pemilik (pengguna utama).** Punya 1 HP Android, 1 iPhone, dan 1 laptop Windows di WiFi rumah atau kantor. Sering memindahkan hasil foto/video, kadang 1 album utuh (liburan, acara), untuk diedit atau diarsipkan di laptop. Dipakai pribadi dulu, lalu dirilis di GitHub seperti Kairo dan Vaulty.

## 4. Cara kerja

```
┌───────────── Laptop (Sendme.exe) ─────────────┐         ┌──── HP (browser) ────┐
│ Tauri window (React)                          │         │                      │
│   QR: http://192.168.1.7:47820/?k=<kunci>     │◄─scan───│ kamera / Google Lens │
│   daftar kiriman + progres                    │         │                      │
│        ▲ event (tauri::Emitter)               │         │ halaman Sendme       │
│ Rust core (axum + tokio)                      │◄─HTTP───│  pilih file / album  │
│   GET  /            → halaman HP (embedded)   │  upload │  progres per file    │
│   POST /api/...     → simpan ke disk          │         │                      │
└───────────────────────────────────────────────┘         └──────────────────────┘
          │ tulis streaming
          ▼
  Pictures\Sendme\<Album>\<file>
```

1. Laptop membuka Sendme. Aplikasi menyalakan server HTTP di jaringan lokal dan menampilkan QR berisi alamat dan kunci rahasia.
2. HP memindai QR, lalu halaman Sendme terbuka di browser. Kunci disimpan di browser HP, jadi lain kali cukup membuka bookmark.
3. Pengguna memilih file atau album. HP mengirim daftar file (manifest) dulu, lalu server menjawab file mana yang sudah ada di laptop dan bisa dilewati.
4. File diunggah satu per satu, maksimal 2 bersamaan, sebagai stream langsung ke disk. Progres tampil di HP dan di laptop.

## 5. Fitur dan kebutuhan

Prioritas: **P0** wajib ada di v1 · **P1** sebaiknya ada di v1 · **P2** nanti.

### 5.1 Koneksi & keamanan
| ID | Kebutuhan | Prioritas |
|---|---|---|
| F-01 | Saat aplikasi dibuka, server HTTP otomatis menyala di port tetap (default `47820`). Kalau port dipakai, coba port berikutnya (sampai +10). | P0 |
| F-02 | Mendeteksi alamat IPv4 lokal (192.168.x, 10.x, 172.16–31.x) dan melewati adapter virtual (vEthernet, WSL, VirtualBox, VMware, Hyper-V). Kalau ada lebih dari satu, pengguna bisa memilih adapter di UI. | P0 |
| F-03 | Menampilkan QR berisi `http://<ip>:<port>/?k=<kunci>` beserta alamat teks untuk diketik manual. | P0 |
| F-04 | Kunci 128-bit acak disimpan di konfigurasi. Setiap request `/api/*` wajib membawa header `X-Sendme-Key`. Kunci salah ditolak dengan `401`. | P0 |
| F-05 | Tombol **Reset code** membuat kunci baru, sehingga semua HP lama harus scan ulang. | P1 |
| F-06 | Daftar HP yang terhubung (nama perangkat, terakhir aktif), dengan opsi **Forget**. | P1 |
| F-07 | Kalau tidak ada jaringan lokal, tampilkan keadaan "No network" beserta petunjuk. | P0 |
| F-08 | Panduan "Phone can't connect?": muncul sendiri kalau tidak ada HP yang tersambung dalam 60 detik pertama, dan bisa dibuka kapan saja dari tautan di kartu QR atau Settings. Isinya 4 langkah: WiFi yang sama (menampilkan adapter & IP laptop), tombol **Allow Sendme in Firewall** (menambah aturan masuk untuk exe Sendme di profil Private/Domain lewat UAC), tombol **Open Wi-Fi settings** untuk mengubah jaringan ke Private, dan tips WiFi tamu/publik. | P1 |
| F-09 | **Tanpa scan QR:** laptop menampilkan alamat (`172.17.4.105:47820`) dan **kode 6 digit**. Di HP, buka alamat itu lalu ketik kodenya untuk mendapatkan kunci. Kode hanya bisa dipakai sekali, dan diganti otomatis setelah 5x salah. Ada juga tombol untuk meminta kode baru. | P0 |

### 5.2 Halaman HP
| ID | Kebutuhan | Prioritas |
|---|---|---|
| F-10 | Satu tombol **From Files**: pemilih file tanpa `accept`, jadi HP membuka aplikasi File. Album Galeri = folder (mis. `DCIM/Camera`), jadi foto dan video satu album terpilih bersama dengan "Pilih semua" di folder itu. File non-foto/video dilewati. Tombol galeri (`accept="image/*,video/*"`) sudah dicoba dan dihapus: Chrome tidak membuka aplikasi Galeri. | P0 |
| F-11 | Kirim satu album: pilih semua isi album, lalu isi **Album name** di layar ringkasan. Tidak ada pemilih folder (`webkitdirectory`), karena pemilih folder Android tidak menampilkan album Galeri. | P0 |
| F-12 | iPhone memakai tombol yang sama; Safari menawarkan Photo Library atau Files. | P0 |
| F-13 | Layar ringkasan sebelum kirim: jumlah file, total ukuran, nama album (bisa diedit), dan jumlah file yang sudah ada di laptop (akan dilewati). | P0 |
| F-14 | Progres total (persen, MB/s, perkiraan sisa waktu) dan progres per file. | P0 |
| F-15 | Tombol **Cancel** untuk menghentikan kiriman. File yang sudah selesai tetap tersimpan. | P0 |
| F-15a | Tombol **Send more** selama kiriman berjalan: file yang dipilih masuk antrean kiriman yang sama (album sama, satu progres, satu baris di laptop). File yang sudah ada di antrean tidak dikirim dua kali. Kalau kiriman sudah selesai saat pemilih ditutup, file itu dikirim sebagai kiriman baru ke album yang sama. | P1 |
| F-16 | Layar selesai: "42 sent · 3 already on laptop · 0 failed", dengan tombol **Send more** dan **Retry failed**. | P0 |
| F-09b | **Ikon di layar utama HP** (Add to Home Screen) setelah sekali terhubung. Alamat ikon membawa kunci, karena di iPhone ikon layar utama tidak berbagi penyimpanan dengan Safari. | P0 |
| F-17 | Nama perangkat ("Andi's iPhone") bisa diubah dan disimpan di `localStorage`. Bawaannya "iPhone" / "Android phone". | P1 |
| F-18 | Peringatan agar layar tetap menyala selama kirim (Wake Lock API kalau tersedia). | P1 |
| F-19 | Kalau koneksi putus: tandai file yang gagal, coba ulang otomatis 2× dengan jeda, lalu tawarkan **Retry failed**. | P0 |

### 5.3 Penyimpanan di laptop
| ID | Kebutuhan | Prioritas |
|---|---|---|
| F-20 | Folder simpan bawaan `%USERPROFILE%\Pictures\Sendme`, bisa diganti di Settings. | P0 |
| F-21 | Struktur: dengan album → `<root>\<Album>\<subfolder relatif>\<file>`. Tanpa album → `<root>\<Nama perangkat> <YYYY-MM-DD>\<file>`. | P0 |
| F-22 | Tanggal ubah (mtime) file disetel dari `lastModified` di HP, supaya urutan di galeri laptop benar. | P0 |
| F-23 | File ditulis ke `<nama>.sendme-part` lalu di-rename setelah ukurannya cocok. Kalau gagal atau batal, file sementara dihapus. | P0 |
| F-24 | Duplikat: path relatif dan ukuran sama → dilewati (`skipped`). Nama sama tapi ukuran beda → simpan sebagai `nama (1).ext`. | P0 |
| F-25 | Cek ruang disk sebelum batch dimulai. Kalau tidak cukup, tolak dengan pesan jelas. | P1 |
| F-26 | Nama file dan album disanitasi: buang `..`, `/`, `\`, karakter terlarang Windows (`<>:"\|?*`), nama cadangan (`CON`, `NUL`, …), dan batasi panjang path. | P0 |

### 5.4 Aplikasi desktop
| ID | Kebutuhan | Prioritas |
|---|---|---|
| F-30 | Layar utama: kartu QR, status server, daftar kiriman (dikelompokkan per batch/album) dengan progres langsung. | P0 |
| F-31 | Klik batch yang selesai → **Open folder** di Explorer. | P0 |
| F-32 | Notifikasi Windows saat batch selesai, dihentikan, atau gagal sebagian ("Album saved" · "42 files from Samsung saved to Bali 2026."). Hanya muncul kalau jendela Sendme sedang tidak aktif. | P1 |
| F-33 | Riwayat 50 batch terakhir disimpan lokal (`history.json` di `%APPDATA%\com.sendme.app`), tampil di daftar Transfers setelah aplikasi dibuka lagi. **Clear finished** juga menghapus riwayat. | P1 |
| F-34 | Settings: folder simpan, port, adapter jaringan, reset code, tema (System/Light/Dark), jalan saat Windows mulai. | P1 (tema & folder P0) |
| F-35 | Hanya boleh ada 1 instance (`tauri-plugin-single-instance`). | P0 |
| F-36 | Ikon tray dengan status menerima. Menutup jendela tidak mematikan server kalau opsi "Keep running in tray" aktif. | P2 |
| F-37 | Server MCP seperti Kairo/Vaulty (daftar batch, buka folder). | P2 |

## 6. API (server lokal)

Semua endpoint `/api/*` wajib membawa header `X-Sendme-Key`, kecuali `/api/pair`. Body JSON memakai UTF-8. Error selalu berbentuk `{ "error": "<kode>", "message": "<kalimat untuk pengguna>" }`.

| Method & path | Fungsi |
|---|---|
| `GET /` | Halaman HP (HTML/JS/CSS tertanam di binary) |
| `POST /api/pair` | Tanpa kunci. Body `{ code, device }` → `{ key, laptopName }`. Kode salah → `403 wrong_code`. |
| `GET /api/hello` | Cek kunci dan dapatkan info laptop: `{ laptopName, version }`. Juga mendaftarkan perangkat dari header `X-Sendme-Device`. |
| `POST /api/batches` | Mulai batch. Body: `{ device, album?, files: [{ id, name, dir?, size, lastModified }]` (`dir` = subfolder di dalam album, tanpa nama file) }`. Respon: `{ batchId, folder, skip: [id…], freeBytes }`. Ruang disk kurang → `507 not_enough_space`. |
| `PUT /api/batches/{batchId}/files/{id}` | Unggah 1 file. Body berisi byte mentah file (stream). `Content-Length` wajib. Respon: `{ status: "saved" \| "skipped", path }`. |
| `POST /api/batches/{batchId}/files` | Tambah file ke batch yang masih berjalan (**Send more**). Body: `{ files: [...] }` seperti di atas, dengan id baru. Respon: `{ skip: [id…], freeBytes }`. Id yang sudah ada → `400 duplicate_file_id`; batch sudah ditutup → `404 batch_not_found`. Laptop menerima event `batch:grown`. |
| `POST /api/batches/{batchId}/finish` | Tutup batch. Laptop mencatat ringkasan dan mengirim notifikasi. |
| `DELETE /api/batches/{batchId}` | Batal. File `.sendme-part` yang sedang berjalan dihapus. |

Event dari Rust ke UI desktop (channel `sendme-event`): `device:seen`, `device:paired`, `pair:code-changed`, `batch:started`, `file:progress` (maksimal 10×/detik per file), `file:done`, `file:failed`, `batch:finished`, `batch:cancelled`.

## 7. Kebutuhan non-fungsional

| Aspek | Target |
|---|---|
| Kecepatan | Di WiFi 5 GHz bisa mencapai ≥ 80% kecepatan nyata jaringan. Server tidak menjadi bottleneck. |
| Memori | Unggahan di-stream ke disk. Penggunaan RAM tetap < 150 MB walau mengirim video 4 GB. |
| Ukuran | Installer < 15 MB (tanpa Electron, memakai WebView2 bawaan Windows). |
| Startup | Jendela dan QR siap < 1,5 detik. |
| Keamanan | Tanpa kunci tidak ada akses. Path traversal mustahil. Server hanya mendengar di jaringan lokal. Tidak ada telemetri dan tidak ada koneksi ke internet. |
| Keandalan | Tidak pernah ada file setengah jadi dengan nama final. Batch boleh terputus tanpa merusak file yang sudah selesai. |
| Kompatibilitas | Android Chrome versi terbaru (pemilih folder); iOS Safari 16+ (pilih banyak foto); WebView2 di Windows 10/11. |
| Aksesibilitas | Target sentuh ≥ 48 px di HP, kontras teks ≥ 4.5:1, progres juga dibacakan screen reader (`aria-live`). |

## 8. Batasan yang sudah diketahui

- **iPhone tidak bisa memilih folder** di browser. Solusinya: pilih semua foto dari tab Albums lalu isi nama album (F-12).
- **HEIC di iPhone** kadang diubah otomatis jadi JPG oleh iOS saat dipilih lewat browser. Sendme menyimpan apa pun yang dikirim browser.
- **Pemilih folder Android** tidak bisa memilih folder akar tertentu (misalnya akar `Download`). Folder album di `DCIM` dan `Pictures` aman.
- **Windows Firewall** meminta izin sekali saat pertama dijalankan. Pengguna harus memilih jaringan *Private*.
- Halaman HP berjalan lewat `http` (bukan `https`) karena berada di jaringan lokal. Karena itu beberapa API browser yang butuh "secure context" tidak tersedia, misalnya Wake Lock di sebagian browser. Fitur tersebut bersifat opsional.

## 9. Struktur proyek (rencana)

```
Sendme/
├─ Cargo.toml              workspace (seperti Vaulty)
├─ crates/
│  └─ sendme-core/         server axum, penyimpanan, dedup, sanitasi, deteksi IP, QR
├─ src-tauri/              shell Tauri: commands, events, settings, tray, icons
├─ src/                    UI desktop (React + TS + Tailwind)
├─ phone/                  halaman HP (TS + CSS, di-build Vite → di-embed ke binary)
├─ logos/                  konsep & logo final (sendme-logo.svg)
├─ PRODUCT.md  PRD.md  DESIGN.md  AGENTS.md  README.md
```

Dependensi Rust utama: `tauri 2`, `axum`, `tokio`, `tower-http`, `serde`, `qrcode`, `local-ip-address` / `if-addrs`, `filetime`, `rust-embed`, `rand`, `sanitize-filename`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-single-instance`, `tauri-plugin-notification`.

## 10. Tahapan

| Tahap | Isi | Selesai bila |
|---|---|---|
| M0 — Fondasi ✅ | Scaffold workspace Tauri v2 + React, ikon dari `sendme-logo.svg`, `sendme-core` kosong + test | `npm run tauri dev` membuka jendela kosong berlogo Sendme |
| M1 — Server inti ✅ | axum, kunci, kode 6 digit, `/api/hello`, batches, upload streaming, sanitasi, dedup, mtime, deteksi IP, QR, unit test | Unggah via `curl` tersimpan benar, termasuk file 2 GB dan nama aneh |
| M2 — Halaman HP ✅ (Android teruji: 6 album, 259 file; iPhone belum) | Pilih file, kirim album (Android), fallback iPhone, progres, cancel, retry. Jumlah file yang dilewati (sudah ada) ditampilkan saat/sesudah kirim, bukan sebelumnya | Kirim 1 album dari Android dan 50 foto dari iPhone sukses |
| M3 — UI desktop ✅ | QR, status, daftar kiriman langsung, open folder, settings, tema. Settings M3 berisi folder simpan dan tema; port, adapter jaringan dan jalan saat Windows mulai (F-34, P1) belum. Daftar kiriman hanya selama aplikasi terbuka; riwayat tersimpan (F-33) di M4 | Semua layar & state di DESIGN.md tampil di light/dark |
| M4 — Rapi & rilis ✅ | Notifikasi, riwayat, bantuan firewall, installer NSIS, README | `Sendme Setup.exe` ter-install dan lulus checklist uji |

## 11. Kriteria uji (acceptance)

1. HP Android: scan QR → **Send an album** → pilih `DCIM/Camera` (≥ 200 file campuran) → semua tersimpan di `Pictures\Sendme\Camera`, tanggal sama dengan di HP.
2. iPhone: pilih 50 foto + 2 video dari 1 album, isi album "Bali 2026" → tersimpan di `Pictures\Sendme\Bali 2026`.
3. Kirim ulang album yang sama → semua file "already on laptop", tidak ada duplikat.
4. Video 3 GB terkirim tanpa RAM laptop naik signifikan.
5. Matikan WiFi HP di tengah kiriman → tidak ada file rusak bernama final; **Retry failed** menyelesaikan sisanya.
6. Request tanpa atau dengan kunci salah → `401`. Nama file `..\..\Windows\evil.jpg` tersimpan sebagai nama aman di dalam folder Sendme.
7. Dua HP mengirim bersamaan → keduanya tampil terpisah di laptop dan file tidak tertukar.

## 12. Pertanyaan terbuka

- Installer: M4 memakai NSIS saja (seperti Kairo). Perlu MSI juga (seperti Vaulty)?
- Perlu server MCP (F-37) seperti aplikasi saudaranya?
- Port default `47820`: oke, atau ada preferensi lain?
- Folder simpan bawaan `Pictures\Sendme` di laptop ini berada di dalam **OneDrive** (Pictures di-redirect ke OneDrive). Akibatnya setiap foto/video yang diterima ikut diunggah ke cloud. Pakai folder lain sebagai bawaan (misalnya `D:\Sendme`), atau biarkan?
- Simpan juga file non-foto/video yang ada di folder album (misalnya `.AAE` iPhone atau `.json` dari Google Takeout)? Saat ini direncanakan **dilewati**.
