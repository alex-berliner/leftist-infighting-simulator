//! Headless mGBA runner for scripted testing.
//!
//! gbarun ROM [--save FILE] [--audio OUT.wav] [--script FILE | --cmds "cmd; cmd; ..."]
//!
//! Commands:
//!   wait N            run N frames with currently held keys
//!   press KEYS [N]    hold KEYS (e.g. A, A+RIGHT) for N frames (default 3), then release, run 1 frame
//!   hold KEYS         hold KEYS until changed
//!   release           release all keys
//!   shot PATH         save screenshot PNG
//!   frame             print current frame number
//! Debug log lines from the game (agb::println) are echoed as "[log] ...".

use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::Mutex,
};

use anyhow::{Context, anyhow, bail};
use image::{Rgba, RgbaImage};
use mgba::{FileBacked, LogLevel, Logger, MCore, MemoryBacked};

static LOGGER: Logger = Logger::new(my_logger);
static LOGS: Mutex<VecDeque<(String, LogLevel, String)>> = Mutex::new(VecDeque::new());

fn my_logger(category: &str, level: LogLevel, s: String) {
    LOGS.lock().unwrap().push_back((category.to_string(), level, s));
}

fn key_mask(keys: &str) -> anyhow::Result<u32> {
    let mut m = 0;
    for k in keys.split('+') {
        m |= match k.to_ascii_uppercase().as_str() {
            "A" => 1 << 0,
            "B" => 1 << 1,
            "SELECT" => 1 << 2,
            "START" => 1 << 3,
            "RIGHT" => 1 << 4,
            "LEFT" => 1 << 5,
            "UP" => 1 << 6,
            "DOWN" => 1 << 7,
            "R" => 1 << 8,
            "L" => 1 << 9,
            "" | "NONE" => 0,
            other => bail!("unknown key {other}"),
        };
    }
    Ok(m)
}

struct Runner {
    core: MCore,
    frame: u64,
    audio: Option<Vec<i16>>,
    quiet: bool,
    panicked: bool,
}

impl Runner {
    fn drain_logs(&mut self) -> anyhow::Result<()> {
        while let Some((cat, level, msg)) = LOGS.lock().unwrap().pop_front() {
            if matches!(level, LogLevel::Fatal) {
                bail!("FATAL at frame {}: [{cat}] {msg}", self.frame);
            }
            if cat == "GBA Debug" {
                if !self.quiet {
                    println!("[log f{}] {msg}", self.frame);
                }
                if msg.contains("[failed]") || msg.contains("panicked") {
                    // let the panic message arrive, then stop
                    self.panicked = true;
                }
            }
        }
        Ok(())
    }

    fn run_frames(&mut self, n: u64) -> anyhow::Result<()> {
        let mut buf = vec![0i16; 8192];
        for _ in 0..n {
            self.core.frame();
            self.frame += 1;
            loop {
                let got = self.core.read_audio(&mut buf);
                if got == 0 {
                    break;
                }
                if let Some(a) = &mut self.audio {
                    a.extend_from_slice(&buf[..got * 2]);
                }
            }
            self.drain_logs()?;
            if self.panicked {
                // run a few frames so the panic message is logged, then bail
                for _ in 0..200 {
                    self.core.frame();
                    self.frame += 1;
                    self.drain_logs()?;
                }
                bail!("game panicked at frame {}", self.frame);
            }
        }
        Ok(())
    }

    fn shot(&mut self, path: &str) -> anyhow::Result<()> {
        let vb = self.core.video_buffer();
        let mut img = RgbaImage::new(240, 160);
        for y in 0..160u32 {
            for x in 0..240u32 {
                let mut p = vb[(x + y * 240) as usize].to_le_bytes();
                p[3] = 255;
                img.put_pixel(x, y, Rgba(p));
            }
        }
        img.save(path).with_context(|| format!("saving {path}"))?;
        println!("[shot f{}] {path}", self.frame);
        Ok(())
    }
}

fn load_rom(path: &Path) -> anyhow::Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)?.read_to_end(&mut data)?;
    let mut out = Vec::new();
    if agb_gbafix::write_gba_file(
        &data,
        Default::default(),
        agb_gbafix::PaddingBehaviour::DoNotPad,
        false,
        &mut out,
    )
    .is_ok()
    {
        Ok(out)
    } else {
        Ok(data)
    }
}

fn write_wav(path: &str, samples: &[i16]) -> anyhow::Result<()> {
    let mut f = File::create(path)?;
    let data_len = (samples.len() * 2) as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?;
    f.write_all(&44100u32.to_le_bytes())?;
    f.write_all(&(44100u32 * 4).to_le_bytes())?;
    f.write_all(&4u16.to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut rom = None;
    let mut save = None;
    let mut audio_out = None;
    let mut script = String::new();
    let mut quiet = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--save" => {
                save = Some(args[i + 1].clone());
                i += 1;
            }
            "--audio" => {
                audio_out = Some(args[i + 1].clone());
                i += 1;
            }
            "--script" => {
                script.push_str(&std::fs::read_to_string(&args[i + 1])?);
                script.push('\n');
                i += 1;
            }
            "--cmds" => {
                script.push_str(&args[i + 1].replace(';', "\n"));
                script.push('\n');
                i += 1;
            }
            "--quiet" => quiet = true,
            other => rom = Some(other.to_string()),
        }
        i += 1;
    }
    let rom = rom.ok_or(anyhow!("need ROM path"))?;

    mgba::set_global_default_logger(&LOGGER);
    let mut core = MCore::new().ok_or(anyhow!("cannot create core"))?;
    core.load_rom(MemoryBacked::new(load_rom(Path::new(&rom))?));
    if let Some(s) = &save {
        let f = File::options().read(true).write(true).create(true).truncate(false).open(s)?;
        core.load_save(FileBacked::new(f));
    }
    // mGBA needs a reset after loading ROM/save.
    let mut r = Runner { core, frame: 0, audio: audio_out.as_ref().map(|_| Vec::new()), quiet, panicked: false };

    let mut held = 0u32;
    for line in script.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts[0] {
            "wait" => r.run_frames(parts[1].parse()?)?,
            "press" => {
                let n = parts.get(2).map(|s| s.parse()).transpose()?.unwrap_or(3);
                r.core.set_keys(held | key_mask(parts[1])?);
                r.run_frames(n)?;
                r.core.set_keys(held);
                r.run_frames(1)?;
            }
            "hold" => {
                held = key_mask(parts[1])?;
                r.core.set_keys(held);
            }
            "release" => {
                held = 0;
                r.core.set_keys(0);
            }
            "shot" => r.shot(parts[1])?,
            "frame" => println!("[frame] {}", r.frame),
            other => bail!("unknown command {other}"),
        }
    }
    if let (Some(path), Some(a)) = (audio_out, &r.audio) {
        write_wav(&path, a)?;
        println!("[audio] {} samples -> {path}", a.len() / 2);
    }
    println!("[done] frame {}", r.frame);
    Ok(())
}
