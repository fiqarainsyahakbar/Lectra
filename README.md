# Lectra — Pengelola Tugas & Jadwal Kuliah Terintegrasi

Aplikasi desktop offline berbasis **Fullstack Rust** untuk mahasiswa guna mengelola jadwal kuliah mingguan, daftar tugas, simulasi IPS/IPK, serta pengingat otomatis langsung ke perangkat melalui System Tray.

## Fitur Utama

### 1. Jadwal Kuliah Mingguan
- Kalender mingguan **Senin–Sabtu** dengan penanda warna per mata kuliah dan filter per semester.
- Tampilan kartu ringkas (nama mata kuliah, jam, dan lokasi) yang dapat diklik untuk membuka detail lengkap (kode, dosen, SKS, semester, nilai, serta aksi ubah/hapus).
- Indikator waktu nyata untuk kelas yang **Sedang Berlangsung** dan **Kelas Berikutnya Hari Ini** beserta hitung mundur.
- Opsi **Muat Data Contoh** untuk eksplorasi cepat saat database masih kosong.

### 2. Daftar Tugas Kuliah (Kanban)
- Papan tugas 3 status: **Belum Dikerjakan**, **Sedang Dikerjakan**, dan **Selesai**.
- Mendukung **drag-and-hold** antar kolom dengan modal konfirmasi sebelum status diperbarui, serta tombol pindah cepat.
- Pencarian teks, filter mata kuliah terkait, filter prioritas (`Tinggi`, `Sedang`, `Rendah`), dan lencana tenggat otomatis (`Terlambat`, `Kurang 2 Jam`, `Kurang 24 Jam`).

### 3. Hitung SKS & Simulasi IPK/IPS
- Ringkasan **IPK Keseluruhan**, **IPS per Semester**, dan jumlah SKS yang sudah dinilai.
- Simulasi target nilai sementara secara langsung sebelum disimpan permanen ke database.
- **Aturan Bobot Nilai Kustom** di halaman Pengaturan untuk menyesuaikan bobot tiap nilai huruf (`0.00`–`4.00`) sesuai aturan kampus, lengkap dengan tombol kembalikan standar.

### 4. Notifikasi Perangkat, System Tray & Startup Latar Belakang
- Penjadwal latar belakang memeriksa pengingat kelas (default 15 menit sebelum mulai) dan batas waktu tugas (24 jam dan 2 jam sebelum tenggat).
- Integrasi notifikasi perangkat Windows (`tauri-winrt-notification` dengan pendaftaran `AppUserModelId` dan fallback `tauri-plugin-notification`) sehingga toast tampil atas nama dan ikon **Lectra** dan dapat diklik untuk membuka aplikasi.
- **Berjalan di latar belakang**: menutup jendela (`[X]`) menyembunyikan aplikasi ke **System Tray** (`Buka Lectra`, `Sembunyikan`, `Keluar`). Tersedia tombol **Matikan Aplikasi** di Pengaturan untuk menghentikan proses sepenuhnya.
- **Startup otomatis**: opsi menjalankan Lectra secara diam-diam di latar belakang (`--minimized`) saat perangkat menyala melalui Windows Registry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).

### 5. Tema & Kustomisasi Tampilan
- Pilihan mode **Gelap** dan **Terang** dengan efek kaca optik 5 lapis (*backdrop blur*, *bevel rim*, *micro-grain*, serta fallback aksesibilitas `prefers-reduced-transparency`).
- Kustomisasi **Warna Utama**, **Efek Buram Kaca** (`4px`–`32px`), **Ketebalan Kaca** (`4%`–`35%`), dan **Gaya Latar Belakang** (`Garis Kotak`, `Cahaya Lembut`, `Polos`).

---

## Tech Stack

- **Desktop & Backend:** Rust, Tauri v2 (`tray-icon`), `tauri-plugin-notification`, `tauri-winrt-notification` (Windows), Tokio, `chrono`, `thiserror`
- **Database:** SQLite via `sqlx` (`journal_mode = WAL`, `foreign_keys = ON`, migrasi otomatis)
- **Frontend:** Leptos `0.7` (CSR / WebAssembly), `Trunk`, custom CSS (`styles/app.css`)
- **Shared Domain:** `lectra-shared` (`shared/`) untuk tipe IPC dan logika skala nilai bersama

---

## Struktur Proyek

```text
Lectra/
├── shared/                      # Model data & skala nilai bersama (UI & backend)
├── src/                         # Frontend Leptos CSR (WASM)
│   ├── api.rs                   # Typed Tauri IPC bridge (window.__TAURI__.core.invoke)
│   ├── models.rs                # Re-export model & konstanta UI
│   ├── theme.rs                 # Penerapan tema gelap/terang & CSS variables kaca optik
│   ├── components/              # Sidebar, ikon SVG, modal, toast, loading/empty state
│   └── pages/                   # Jadwal Kuliah, Daftar Tugas, Hitung IPK, Pengaturan
├── styles/app.css               # Stylesheet tema Gelap/Terang & glassmorphism
├── src-tauri/                   # Backend Tauri v2 & SQLite
│   ├── capabilities/            # Izin minimal Tauri v2 (window & notification)
│   ├── icons/                   # Ikon aplikasi (.png & .ico)
│   ├── migrations/              # Skema & migrasi SQLite (0001–0003)
│   ├── src/
│   │   ├── autostart.rs         # Registrasi startup Windows (--minimized)
│   │   ├── commands.rs          # Handler Tauri commands
│   │   ├── db.rs                # Koneksi SQLite, migrasi, validasi, & CRUD
│   │   ├── error.rs             # AppError terstruktur (serde::Serialize)
│   │   ├── gpa.rs               # Kalkulasi IPS/IPK & bobot kustom
│   │   ├── notifier.rs          # Pengiriman notifikasi perangkat & AUMID Windows
│   │   ├── scheduler.rs         # Penjadwal interval pengingat latar belakang
│   │   └── tray.rs              # System Tray & kontrol jendela
│   └── tests/                   # Pengujian unit & integrasi backend
├── index.html
└── Trunk.toml
```

---

## Prasyarat

- **Rust & Cargo** (termasuk target WebAssembly):
  ```powershell
  rustup target add wasm32-unknown-unknown
  ```
- **Trunk** (untuk memaketkan frontend Leptos WASM + CSS ke `dist/`):
  ```powershell
  cargo install trunk
  ```
- **Microsoft Edge WebView2 Runtime** (sudah terpasang secara bawaan pada Windows 10/11 modern).

---

## Cara Menjalankan

### 1. Bangun Aset Frontend
Pastikan direktori `dist/` selalu tersedia sebelum mengompilasi `src-tauri`:
```powershell
trunk build
```

### 2. Mode Pengembangan
Jalankan server frontend pada port `1420` di terminal pertama:
```powershell
trunk serve
```
Lalu jalankan aplikasi desktop di terminal kedua:
```powershell
cargo run --manifest-path src-tauri/Cargo.toml
```

### 3. Build Rilis
```powershell
trunk build --release
cargo build --release --manifest-path src-tauri/Cargo.toml
```
Hasil executable berada di `src-tauri/target/release/lectra.exe`.

---

## Pengujian & Pemeriksaan Kode

```powershell
# Frontend WASM lint
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings

# Shared crate lint
cargo clippy --manifest-path shared/Cargo.toml --all-targets -- -D warnings

# Backend Tauri lint
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

# Unit & integration tests (SQLite in-memory, kalkulasi IPK, logika scheduler)
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## Lokasi Data Lokal (Windows)

- **Database SQLite & Ikon Notifikasi:** `%APPDATA%\com.lectra.app\` (`lectra.db`, `lectra-icon.png`)
- **Startup Otomatis:** `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Lectra`
- **Identitas Notifikasi Windows:** `HKCU\Software\Classes\AppUserModelId\com.lectra.app`
