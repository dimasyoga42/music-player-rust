# Streaming Audio Online di Rust — Riset untuk Music Player Desktop

Dokumen pendukung proyek `music-player-rust` (aplikasi desktop pemutar musik
Rust, offline + online). Fokus: cara memutar audio dari URL (radio internet /
stream mp3/ogg) selain file lokal.

## 1. Pilihan crate

| Crate | Peran | Catatan |
|---|---|---|
| `rodio` | Playback ke speaker (di atas `cpal`), `Sink` untuk play/pause/volume | Decoder bawaan (feature `symphonia-*` / `mp3`, `flac`, `vorbis`, `wav`) membaca dari `Read + Seek`. Stream jaringan tidak bisa `Seek`, jadi perlu strategi buffering (lihat §3). |
| `symphonia` | Dekode format: mp3, ogg/vorbis, flac, wav, aac (feature terpisah) | Bisa membaca dari `MediaSource` kustom; untuk stream live, bungkus reader jaringan sebagai media source non-seekable. Ini jalur paling fleksibel untuk streaming sungguhan. |
| `reqwest` | HTTP client async (tokio), `bytes_stream()` untuk chunk | Cocok bila aplikasi sudah async. Untuk GUI egui, jalankan di thread/runtime terpisah lalu kirim chunk lewat channel. |
| `ureq` | HTTP client sinkron, ringan, tanpa runtime async | Paling sederhana untuk desktop GUI: satu thread khusus membaca `response.into_reader()` lalu meneruskan byte ke decoder. Rekomendasi untuk proyek ini. |
| `cpal` | Akses device audio level rendah | Sudah dipakai rodio di balik layar; tidak perlu langsung kecuali bikin engine sendiri. |

Rekomendasi kombinasi untuk proyek ini:

- **Sederhana & andal:** `ureq` (unduh/stream) + `rodio` (putar dari buffer).
- **Streaming live sejati:** `ureq`/`reqwest` + `symphonia` dengan media source
  non-seekable + `rodio`/`cpal` untuk output.

## 2. Format stream yang umum

- **MP3 (`audio/mpeg`)** — format radio internet paling umum (Icecast/SHOUTcast).
  Header respons biasanya berisi metadata ICY: `icy-name`, `icy-genre`,
  `icy-br` (bitrate kbps). Decoder mp3 (symphonia/minimp3) toleran terhadap
  stream tanpa akhir dan bisa mulai memutar dari tengah frame setelah resync.
- **OGG Vorbis (`audio/ogg`)** — umum di Icecast juga. Perlu decoder vorbis
  (feature `vorbis` di rodio/symphonia). Stream ogg live bisa diputar, tetapi
  halaman (page) pertama harus utuh agar header terbaca.
- **AAC (`audio/aac`, ADTS)** — banyak stasiun menyediakan varian AAC yang lebih
  hemat bitrate. Butuh feature `aac` symphonia; tidak semua build rodio
  menyalakannya secara default.
- **HLS (`.m3u8`)** — playlist segmen (biasanya AAC/TS). Tidak didukung langsung
  oleh rodio/symphonia; perlu parser playlist + unduh segmen berurutan.
  Di luar cakupan versi awal; prioritaskan stream langsung mp3/ogg.
- **Playlist `.pls` / `.m3u`** — file teks berisi URL stream sebenarnya.
  Mudah didukung: unduh, ambil baris `File1=` (pls) atau baris URL pertama
  (m3u), lalu putar URL itu.

## 3. Strategi memutar stream

### A. Unduh ke cache/temp lalu putar (paling sederhana)

Cocok untuk URL file audio utuh (mis. mp3 di server) dan cukup untuk radio
bila dibatasi durasi unduh. Kelebihan: decoder dapat `Seek`, durasi diketahui.
Kekurangan: radio live tidak pernah selesai diunduh — batasi dengan membaca
N byte pertama (mis. buffer awal) atau unduh per potongan.

### B. Buffer melingkar (ring buffer) + decoder non-seekable

Thread jaringan menulis chunk ke buffer bersama; decoder membaca dari buffer
itu. Ini cara pemutar radio sungguhan bekerja:

1. Thread `ureq` membaca respons terus-menerus, menulis ke ring buffer
   (mis. `std::sync::mpsc` chunk `Vec<u8>` atau crate `ringbuf`).
2. Implementasikan `Read` (dan `Seek` yang mengembalikan error) di atas buffer.
3. Beri reader itu ke `symphonia` sebagai media source, atau ke
   `rodio::Decoder` bila decoder-nya menerima non-seekable untuk format tsb.
4. Tangani underrun: bila buffer kosong, decoder menunggu (blocking read)
   alih-alih error; tampilkan status "buffering" di GUI.
5. Stop = putus koneksi (drop reader / flag atomik) dan kosongkan sink.

### C. Metadata ICY (judul lagu radio)

Bila request mengirim header `Icy-MetaData: 1`, server menyisipkan metadata
tiap `icy-metaint` byte. Parser harus memisahkan blok metadata dari audio
sebelum masuk decoder, kalau tidak akan terdengar glitch. Untuk versi awal,
**jangan** kirim header itu; cukup tampilkan `icy-name` dari header respons.

## 4. Contoh kode `play-url`

Contoh minimal pendekatan A/B sederhana: stream dari `ureq` dibaca ke buffer
awal lalu diputar `rodio`. (Contoh untuk diadaptasi ke `src/main.rs` oleh
pemilik proyek; dokumen ini tidak mengubah kode utama.)

```rust
use std::io::{Cursor, Read};
use std::time::Duration;

/// Putar audio dari URL (mp3/ogg). Mengembalikan Sink yang sedang memutar.
/// Untuk radio live tanpa akhir, versi produksi sebaiknya memakai
/// ring buffer (lihat docs §3B) agar tidak mengunduh tanpa batas.
fn play_url(url: &str) -> Result<rodio::Sink, Box<dyn std::error::Error>> {
    // 1) Buka stream HTTP (ureq sinkron, cocok di thread GUI terpisah).
    let response = ureq::get(url)
        .timeout(Duration::from_secs(15))
        .call()?;

    // Metadata stasiun dari header ICY (bila ada) untuk ditampilkan di GUI.
    if let Some(name) = response.header("icy-name") {
        println!("Stasiun: {name}");
    }

    // 2) Baca buffer awal (mis. 512 KiB) agar decoder punya cukup data.
    //    Untuk file utuh, baca sampai habis; untuk radio, lanjutkan
    //    membaca di thread lain ke ring buffer.
    let mut reader = response.into_reader();
    let mut buf = Vec::new();
    reader.by_ref().take(512 * 1024).read_to_end(&mut buf)?;

    // 3) Dekode + putar lewat rodio.
    let (_stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    let source = rodio::Decoder::new(Cursor::new(buf))?;
    sink.append(source);
    sink.play();
    Ok(sink) // simpan sink + _stream agar tidak ter-drop
}
```

Dependency yang dibutuhkan contoh di atas:

```toml
[dependencies]
rodio = { version = "0.20", features = ["mp3", "vorbis", "flac", "wav"] }
ureq = { version = "2", features = ["tls"] }
```

Catatan integrasi GUI (egui/eframe):

- Jangan blokir thread UI: jalankan `play_url` di thread terpisah,
  kirim status (buffering/playing/error, nama stasiun) lewat `mpsc` channel,
  lalu `ctx.request_repaint()` saat status berubah.
- Simpan `OutputStream` dan `Sink` di state aplikasi; drop = suara berhenti.
- Tombol stop untuk stream = drop sink + hentikan thread jaringan (flag
  `Arc<AtomicBool>` yang dicek loop pembaca).

## 5. URL contoh legal untuk uji

Stasiun radio internet publik yang memang menyediakan stream untuk didengarkan
(uji HEAD dilakukan 2027-01-01, hasil di §6):

| Stasiun | URL stream | Format |
|---|---|---|
| SomaFM Groove Salad | `https://ice1.somafm.com/groovesalad-128-mp3` | MP3 128k |
| SomaFM Drone Zone | `https://ice1.somafm.com/dronezone-128-mp3` | MP3 128k |
| SomaFM Groove Salad (AAC) | `https://ice1.somafm.com/groovesalad-64-aac` | AAC 64k |
| Radio Paradise | `https://stream.radioparadise.com/mp3-192` | MP3 192k |

Catatan legal/etika: stream di atas untuk didengarkan pribadi lewat pemutar;
hormati ketentuan stasiun (jangan re-stream, jangan hilangkan atribusi,
dukung stasiun bila dipakai rutin). Hindari URL bajakan/rip dari layanan
berlangganan; untuk musik online berlisensi gunakan API resmi layanan tsb.

## 6. Hasil uji HEAD (2027-01-01)

Diuji dengan `curl -sI` dari VM proyek:

- `https://ice1.somafm.com/groovesalad-128-mp3` → **200 OK**,
  `Content-Type: audio/mpeg`, `icy-br: 128`, `icy-genre: Ambient Chill`,
  `icy-name: Groove Salad... [SomaFM]`, server Icecast.
- `https://stream.radioparadise.com/mp3-192` → **200 OK**,
  `Content-Type: audio/mpeg`, `icy-br: 192`,
  `icy-name: Radio Paradise (192k mp3)`.
- `https://ice1.somafm.com/dronezone-128-mp3` → **200 OK**, `audio/mpeg`.
- `https://ice1.somafm.com/groovesalad-64-aac` → **200 OK**, `audio/aac`.

Kesimpulan: URL contoh valid dan siap dipakai menguji fitur `play-url`;
header ICY tersedia untuk menampilkan nama stasiun/genre/bitrate di GUI.
