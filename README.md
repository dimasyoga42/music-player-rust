# Pemutar Musik Rust 🎵

Aplikasi **desktop (GUI)** pemutar musik berbahasa Rust (egui/eframe + rodio),
bisa **offline** dan **online**, plus mode CLI tambahan.

## Fitur

- **Offline:** scan folder musik (rekursif) format `mp3`, `wav`, `flac`, `ogg`,
  daftar lagu bisa diklik untuk diputar.
- **Online:** tempel URL audio langsung (http/https, mis. file mp3/ogg atau
  radio internet), aplikasi mengunduhnya ke cache temp lalu memutarnya.
- Kontrol: Play, Pause, Stop, Next, Prev, slider volume, Shuffle, Repeat,
  lagu berikutnya otomatis saat lagu selesai.
- Status lagu yang sedang diputar ditampilkan di atas.

## Cara jalan (desktop)

Butuh Rust: pasang dari <https://rustup.rs> (Windows/Linux/macOS sama).

```bash
git clone <repo-ini>
cd music-player-rust
cargo run --release
```

Jendela GUI akan terbuka. Di Linux mungkin perlu library audio & GUI:

```bash
# Debian/Ubuntu
sudo apt install libasound2-dev libxkbcommon-dev libwayland-dev libx11-dev
```

Di Windows dan macOS biasanya langsung jalan tanpa library tambahan.

Binary hasil build ada di `target/release/music-player-rust`
(Windows: `music-player-rust.exe`).

## Mode CLI (tambahan)

```bash
./target/release/music-player-rust --help
./target/release/music-player-rust list ~/Music
./target/release/music-player-rust play ~/Music/lagu.mp3
./target/release/music-player-rust play-url https://contoh.com/lagu.mp3
./target/release/music-player-rust download-url https://contoh.com/lagu.mp3
```

## Catatan

- Streaming online diimplementasikan sebagai unduh-ke-cache lalu putar
  (batas aman 200 MB), cocok untuk file audio dan radio internet.
- Cache unduhan ada di folder temp sistem: `music-player-rust-cache/`.
