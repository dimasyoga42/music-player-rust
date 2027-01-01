# Desain GUI — Aplikasi Desktop Pemutar Musik (Rust)

Aplikasi desktop pemutar musik berbahasa Rust (GUI egui/eframe disarankan),
bisa **offline** (file lokal) dan **online** (streaming URL).
Dokumen ini acuan tampilan dan fitur; implementasi di `src/main.rs`.

## Layout Jendela

Ukuran awal jendela: 960×640, minimum 720×480, bisa di-resize.
Judul jendela: nama aplikasi + lagu yang sedang diputar.

```
┌──────────────────────────────────────────────────────────────┐
│  [Logo]  Music Player            [Offline|Online]  [⚙]       │  ← header
├────────────────┬─────────────────────────────────────────────┤
│  Perpustakaan  │  Daftar lagu / hasil                        │
│  - Semua lagu  │  ┌───────────────────────────────────────┐  │
│  - Folder...   │  │ ♪ Judul — Artis            03:45      │  │
│  - Playlist    │  │ ♪ Judul — Artis            04:12  ▶   │  │
│  - Radio/URL   │  │ ...                                   │  │
│                │  └───────────────────────────────────────┘  │
│  [＋ Tambah    │  [URL streaming: ________________] [Putar]  │
│   folder]      │                                             │
├────────────────┴─────────────────────────────────────────────┤
│  [⏮] [▶/⏸] [⏹] [⏭]   Judul lagu — Artis                    │
│  01:23 ━━━━━━━●━━━━━━━━━━━━ 03:45   🔊 ━━━●━━  [🔀][🔁]     │
│  Status: Memutar • Offline • MP3 320kbps                     │
└──────────────────────────────────────────────────────────────┘
```

### Bagian-bagian

1. **Header** — nama aplikasi, tab mode **Offline / Online**, tombol pengaturan.
2. **Panel kiri (sidebar)** — navigasi: Semua lagu, Folder, Playlist, Radio/URL;
   tombol "Tambah folder" untuk memindai folder musik lokal.
3. **Panel utama**
   - Mode offline: tabel daftar lagu (judul, artis, album, durasi, format),
     klik dua kali / tombol ▶ untuk memutar, lagu aktif disorot.
   - Mode online: kolom **input URL streaming** (http/https, mp3/ogg/radio)
     + tombol "Putar", daftar URL favorit/riwayat di bawahnya.
   - Kolom pencarian/filter daftar lagu di atas tabel.
4. **Bar pemutar (bawah, selalu terlihat)**
   - Tombol **prev ⏮, play/pause ▶/⏸, stop ⏹, next ⏭**.
   - Judul + artis lagu aktif, cover kecil bila ada.
   - **Seek bar** dengan waktu berjalan / total (untuk stream tanpa durasi: tampil "LIVE").
   - **Volume** slider + ikon bisu.
   - Toggle **shuffle 🔀** dan **repeat 🔁** (off → semua → satu lagu).
5. **Bar status** — keadaan (Memutar/Jeda/Berhenti/Menyangga…),
   sumber (Offline/Online), format & bitrate, pesan error bila gagal.

## Skema Warna

Tema gelap bawaan, aksen ungu-biru; tema terang opsional di pengaturan.

| Peran | Gelap | Terang |
|---|---|---|
| Latar jendela | `#121218` | `#F5F5F7` |
| Panel/sidebar | `#1B1B24` | `#FFFFFF` |
| Bar pemutar | `#17171F` | `#ECECF1` |
| Teks utama | `#F2F2F5` | `#17171C` |
| Teks sekunder | `#9A9AA8` | `#6B6B78` |
| Aksen (play, seek, sorotan) | `#7C5CFF` | `#6A45F5` |
| Aksen kedua (online/live) | `#2EC4B6` | `#0E9488` |
| Garis/batas | `#2A2A36` | `#DDDDE5` |
| Error | `#FF5C5C` | `#D92D20` |

- Lagu aktif: latar aksen 15% transparan + ikon ▶/equalizer kecil.
- Tombol play: lingkaran aksen, ikon putih, lebih besar dari tombol lain.
- Font: sans bawaan egui; judul lagu 16px semibold, daftar 14px, status 12px.
- Sudut membulat 8px pada panel dan tombol; jarak antar elemen 8–12px.

## Interaksi & Shortcut

- Spasi: play/pause · ←/→: seek ±5 detik · ↑/↓: volume
- Ctrl+O: tambah folder · Ctrl+L: fokus input URL · Ctrl+F: cari lagu
- Seret file/folder ke jendela untuk menambah ke daftar.
- Klik kanan lagu: Putar, Tambah ke playlist, Buka lokasi file, Hapus dari daftar.

## Checklist Fitur

### Offline
- [ ] Pindai folder rekursif (mp3, wav, flac, ogg)
- [ ] Daftar lagu dengan metadata (judul/artis/album/durasi) bila tersedia
- [ ] Putar/jeda/stop/next/prev, seek, volume
- [ ] Shuffle dan repeat (semua/satu)
- [ ] Playlist lokal tersimpan
- [ ] Pencarian/filter daftar
- [ ] Ingat folder & lagu terakhir saat aplikasi dibuka lagi

### Online
- [ ] Input URL audio langsung (http/https mp3/ogg, radio internet)
- [ ] Streaming/penyangga dengan indikator "Menyangga…"
- [ ] Tampilan LIVE untuk stream tanpa durasi
- [ ] Riwayat & favorit URL
- [ ] Pesan error jelas bila URL gagal (jaringan/format)
- [ ] Cache unduhan opsional agar bisa diputar ulang offline

### Umum
- [ ] GUI desktop (Windows/Linux/macOS), tema gelap/terang
- [ ] Bar status sumber & format
- [ ] Shortcut keyboard
- [ ] Mode CLI tambahan (list/play) bila memungkinkan
