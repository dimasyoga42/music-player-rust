//! Pemutar musik desktop Rust: offline (file lokal) + online (URL audio).
//! Tanpa argumen = GUI egui. Dengan argumen = mode CLI (list / play-url / help).
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui;

const EXTS: [&str; 4] = ["mp3", "wav", "flac", "ogg"];

fn scan_folder(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .and_then(|x| x.to_str())
                    .map(|x| EXTS.contains(&x.to_ascii_lowercase().as_str()))
                    .unwrap_or(false)
                {
                    out.push(p);
                }
            }
        }
    }
    out.sort();
    out
}

fn cache_dir() -> PathBuf {
    let d = std::env::temp_dir().join("music-player-rust-cache");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Unduh URL audio ke cache lalu kembalikan path file-nya (streaming sederhana).
fn download_url(url: &str) -> Result<PathBuf, String> {
    let mut builder = ureq::AgentBuilder::new();
    if let Ok(proxy) = std::env::var("HTTPS_PROXY")
        .or_else(|_| std::env::var("https_proxy"))
        .or_else(|_| std::env::var("HTTP_PROXY"))
        .or_else(|_| std::env::var("http_proxy"))
    {
        if let Ok(p) = ureq::Proxy::new(&proxy) {
            builder = builder.proxy(p);
        }
    }
    let resp = builder
        .build()
        .get(url)
        .set("User-Agent", "music-player-rust/0.1")
        .call()
        .map_err(|e| format!("gagal unduh: {e}"))?;
    let ext = url
        .split('?')
        .next()
        .unwrap_or(url)
        .rsplit('.')
        .next()
        .filter(|e| EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or("mp3")
        .to_ascii_lowercase();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = cache_dir().join(format!("online-{ts}.{ext}"));
    let mut reader = resp.into_reader();
    let mut file = File::create(&path).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 16384];
    let mut total: u64 = 0;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        total += n as u64;
        if total > 200 * 1024 * 1024 {
            break; // batas aman 200 MB (radio stream tanpa akhir)
        }
    }
    if total == 0 {
        return Err("unduhan kosong".into());
    }
    Ok(path)
}

// ---------- Player core (rodio) ----------
struct Player {
    _stream: Option<rodio::OutputStream>,
    sink: Option<rodio::Sink>,
    volume: f32,
}
impl Player {
    fn new() -> Self {
        Self { _stream: None, sink: None, volume: 0.8 }
    }
    fn ensure(&mut self) -> Result<(), String> {
        if self.sink.is_none() {
            let (stream, handle) = rodio::OutputStream::try_default()
                .map_err(|e| format!("tidak ada perangkat audio: {e}"))?;
            let sink = rodio::Sink::try_new(&handle).map_err(|e| e.to_string())?;
            sink.set_volume(self.volume);
            self._stream = Some(stream);
            self.sink = Some(sink);
        }
        Ok(())
    }
    fn play_file(&mut self, path: &Path) -> Result<(), String> {
        self.ensure()?;
        let file = File::open(path).map_err(|e| e.to_string())?;
        let source = rodio::Decoder::new(BufReader::new(file))
            .map_err(|e| format!("format tidak terbaca: {e}"))?;
        let sink = self.sink.as_ref().unwrap();
        sink.stop();
        sink.append(source);
        sink.play();
        Ok(())
    }
    fn pause(&self) {
        if let Some(s) = &self.sink { s.pause(); }
    }
    fn resume(&self) {
        if let Some(s) = &self.sink { s.play(); }
    }
    fn stop(&self) {
        if let Some(s) = &self.sink { s.stop(); }
    }
    fn is_paused(&self) -> bool {
        self.sink.as_ref().map(|s| s.is_paused()).unwrap_or(false)
    }
    fn empty(&self) -> bool {
        self.sink.as_ref().map(|s| s.empty()).unwrap_or(true)
    }
    fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if let Some(s) = &self.sink { s.set_volume(self.volume); }
    }
}

// ---------- GUI ----------
struct App {
    player: Player,
    folder: String,
    songs: Vec<PathBuf>,
    current: Option<usize>,
    status: String,
    url: String,
    shuffle: bool,
    repeat: bool,
    seed: u64,
    download_rx: Option<Receiver<Result<PathBuf, String>>>,
}
impl Default for App {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let folder = format!("{home}/Music");
        let songs = scan_folder(Path::new(&folder));
        Self {
            player: Player::new(),
            status: format!("{} lagu ditemukan di {folder}", songs.len()),
            folder,
            songs,
            current: None,
            url: String::new(),
            shuffle: false,
            repeat: false,
            seed: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(42),
            download_rx: None,
        }
    }
}
impl App {
    fn play_index(&mut self, i: usize) {
        if let Some(p) = self.songs.get(i).cloned() {
            match self.player.play_file(&p) {
                Ok(()) => {
                    self.current = Some(i);
                    self.status = format!("Memutar: {}", p.display());
                }
                Err(e) => self.status = e,
            }
        }
    }
    fn next_index(&mut self) -> Option<usize> {
        if self.songs.is_empty() { return None; }
        if self.shuffle {
            self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            Some((self.seed >> 33) as usize % self.songs.len())
        } else {
            Some(match self.current {
                Some(c) if c + 1 < self.songs.len() => c + 1,
                _ => 0,
            })
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Hasil unduhan online
        if let Some(rx) = &self.download_rx {
            if let Ok(res) = rx.try_recv() {
                self.download_rx = None;
                match res {
                    Ok(path) => match self.player.play_file(&path) {
                        Ok(()) => self.status = format!("Memutar online: {}", path.display()),
                        Err(e) => self.status = e,
                    },
                    Err(e) => self.status = e,
                }
            }
        }
        // Lagu selesai -> next / repeat
        if self.current.is_some() && self.player.empty() && !self.player.is_paused() {
            if self.repeat {
                if let Some(c) = self.current { self.play_index(c); }
            } else if let Some(n) = self.next_index() {
                self.play_index(n);
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("🎵 Pemutar Musik Rust");
            ui.label(&self.status);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Folder offline:");
                ui.text_edit_singleline(&mut self.folder);
                if ui.button("Scan").clicked() {
                    self.songs = scan_folder(Path::new(&self.folder));
                    self.status = format!("{} lagu ditemukan", self.songs.len());
                }
            });
            ui.horizontal(|ui| {
                ui.label("URL online:");
                ui.text_edit_singleline(&mut self.url);
                if ui.button("▶ Putar URL").clicked() && !self.url.trim().is_empty() {
                    let url = self.url.trim().to_string();
                    let (tx, rx) = channel();
                    self.download_rx = Some(rx);
                    self.status = "Mengunduh stream online…".into();
                    std::thread::spawn(move || {
                        let _ = tx.send(download_url(&url));
                    });
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("⏮ Prev").clicked() {
                    let i = match self.current {
                        Some(0) | None => self.songs.len().saturating_sub(1),
                        Some(c) => c - 1,
                    };
                    self.play_index(i);
                }
                if ui.button("▶ Play").clicked() {
                    if self.player.is_paused() {
                        self.player.resume();
                    } else if let Some(c) = self.current {
                        self.play_index(c);
                    } else if !self.songs.is_empty() {
                        self.play_index(0);
                    }
                }
                if ui.button("⏸ Pause").clicked() { self.player.pause(); }
                if ui.button("⏹ Stop").clicked() {
                    self.player.stop();
                    self.current = None;
                }
                if ui.button("⏭ Next").clicked() {
                    if let Some(n) = self.next_index() { self.play_index(n); }
                }
                ui.checkbox(&mut self.shuffle, "Shuffle");
                ui.checkbox(&mut self.repeat, "Repeat");
            });
            ui.horizontal(|ui| {
                ui.label("Volume");
                let mut v = self.player.volume;
                if ui.add(egui::Slider::new(&mut v, 0.0..=1.0)).changed() {
                    self.player.set_volume(v);
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut clicked = None;
                for (i, p) in self.songs.iter().enumerate() {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                    let label = if Some(i) == self.current {
                        format!("▶ {name}")
                    } else {
                        name.to_string()
                    };
                    if ui.selectable_label(Some(i) == self.current, label).clicked() {
                        clicked = Some(i);
                    }
                }
                if let Some(i) = clicked { self.play_index(i); }
            });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }
}

// ---------- CLI ----------
fn print_help() {
    println!(
        "music-player-rust — pemutar musik desktop offline + online\n\n\
         USAGE:\n  music-player-rust                 buka GUI desktop\n  \
         music-player-rust list <folder>   daftar lagu mp3/wav/flac/ogg di folder\n  \
         music-player-rust play <file>     putar file lokal (CLI, Ctrl+C berhenti)\n  \
         music-player-rust play-url <url>  unduh URL audio ke cache lalu putar\n  \
         music-player-rust download-url <url>  unduh URL ke cache saja (uji online)\n  \
         music-player-rust --help"
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        None => {
            let opts = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([720.0, 560.0])
                    .with_title("Pemutar Musik Rust"),
                ..Default::default()
            };
            if let Err(e) = eframe::run_native(
                "Pemutar Musik Rust",
                opts,
                Box::new(|_cc| Ok(Box::new(App::default()))),
            ) {
                eprintln!("GUI gagal dibuka: {e}");
                std::process::exit(1);
            }
        }
        Some("--help") | Some("-h") | Some("help") => print_help(),
        Some("list") => {
            let dir = args.get(2).map(|s| s.as_str()).unwrap_or(".");
            let songs = scan_folder(Path::new(dir));
            for (i, p) in songs.iter().enumerate() {
                println!("{:>3}. {}", i + 1, p.display());
            }
            println!("Total: {} lagu", songs.len());
        }
        Some("play") => match args.get(2) {
            Some(f) => {
                let mut player = Player::new();
                match player.play_file(Path::new(f)) {
                    Ok(()) => {
                        println!("Memutar {f} (Ctrl+C berhenti)");
                        while !player.empty() {
                            std::thread::sleep(std::time::Duration::from_millis(300));
                        }
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        std::process::exit(1);
                    }
                }
            }
            None => print_help(),
        },
        Some("play-url") | Some("download-url") => match args.get(2) {
            Some(url) => match download_url(url) {
                Ok(path) => {
                    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    println!("Terunduh ke cache: {} ({size} byte)", path.display());
                    if args[1] == "play-url" {
                        let mut player = Player::new();
                        match player.play_file(&path) {
                            Ok(()) => {
                                println!("Memutar… (Ctrl+C berhenti)");
                                while !player.empty() {
                                    std::thread::sleep(std::time::Duration::from_millis(300));
                                }
                            }
                            Err(e) => {
                                eprintln!("{e}");
                                std::process::exit(1);
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            },
            None => print_help(),
        },
        Some(other) => {
            eprintln!("Perintah tidak dikenal: {other}\n");
            print_help();
            std::process::exit(2);
        }
    }
}
