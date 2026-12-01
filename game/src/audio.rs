//! Sound effects and music.

use agb::{
    fixnum::Num,
    include_wav,
    sound::mixer::{ChannelId, Mixer, SoundChannel, SoundData},
};
use agb_tracker::{Track, Tracker};

use crate::save::Options;

macro_rules! sfx_table {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        #[allow(dead_code)]
        pub enum Sfx { $($name),* }
        fn sfx_data(s: Sfx) -> SoundData {
            match s { $(Sfx::$name => { static D: SoundData = include_wav!($file); D }),* }
        }
    };
}

sfx_table! {
    Dash => "sfx/dash.wav",
    Stitch => "sfx/stitch.wav",
    StitchBig => "sfx/stitch_big.wav",
    Pop => "sfx/pop.wav",
    Clank => "sfx/clank.wav",
    Shot => "sfx/shot.wav",
    Hurt => "sfx/hurt.wav",
    Pulse => "sfx/pulse.wav",
    Pickup => "sfx/pickup.wav",
    Heal => "sfx/heal.wav",
    MenuMove => "sfx/menu_move.wav",
    MenuOk => "sfx/menu_ok.wav",
    MenuBack => "sfx/menu_back.wav",
    Spawn => "sfx/spawn.wav",
    Roar => "sfx/roar.wav",
    BossHit => "sfx/boss_hit.wav",
    Cut => "sfx/cut.wav",
    Card => "sfx/card.wav",
    PowerUp => "sfx/powerup.wav",
    Beep => "sfx/beep.wav",
    Go => "sfx/go.wav",
    GameOver => "sfx/gameover.wav",
    Combo => "sfx/combo.wav",
    Deflect => "sfx/deflect.wav",
    Achieve => "sfx/achieve.wav",
    Clear => "sfx/clear.wav",
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Music {
    None,
    Title,
    SectorA,
    SectorB,
    Boss,
    Results,
    Clear,
}

#[cfg(feature = "music")]
mod tracks {
    use agb_tracker::Track;
    pub static TITLE: Track = agb_tracker::include_xm!("music/title.xm");
pub static SECTOR_A: Track = agb_tracker::include_xm!("music/sector_a.xm");
pub static SECTOR_B: Track = agb_tracker::include_xm!("music/sector_b.xm");
pub static BOSS: Track = agb_tracker::include_xm!("music/boss.xm");
pub static RESULTS: Track = agb_tracker::include_xm!("music/results.xm");
pub static CLEAR: Track = agb_tracker::include_xm!("music/jingle_clear.xm");
}

#[cfg(not(feature = "music"))]
fn track(_m: Music) -> Option<&'static Track> {
    None
}

#[cfg(feature = "music")]

fn track(m: Music) -> Option<&'static Track> {
    Some(match m {
        Music::None => return None,
        Music::Title => &tracks::TITLE,
        Music::SectorA => &tracks::SECTOR_A,
        Music::SectorB => &tracks::SECTOR_B,
        Music::Boss => &tracks::BOSS,
        Music::Results => &tracks::RESULTS,
        Music::Clear => &tracks::CLEAR,
    })
}

/// Raw Num<i16, 8> music volume applied to every tracker channel.
static mut MUSIC_VOL: i16 = 256;

fn music_vol() -> i16 {
    unsafe { core::ptr::addr_of!(MUSIC_VOL).read_volatile() }
}

/// SoundChannel wrapper that scales tracker volumes by the music volume option.
#[repr(transparent)]
pub struct MusicChannel(SoundChannel);

impl agb_tracker::SoundChannel for MusicChannel {
    fn new(data: &alloc::borrow::Cow<'static, [u8]>) -> Self {
        MusicChannel(<SoundChannel as agb_tracker::SoundChannel>::new(data))
    }
    fn stop(&mut self) {
        self.0.stop();
    }
    fn pause(&mut self) -> &mut Self {
        self.0.pause();
        self
    }
    fn resume(&mut self) -> &mut Self {
        self.0.resume();
        self
    }
    fn should_loop(&mut self) -> &mut Self {
        self.0.should_loop();
        self
    }
    fn volume(&mut self, value: impl Into<Num<i16, 8>>) -> &mut Self {
        let v: Num<i16, 8> = value.into();
        let g: Num<i16, 8> = Num::from_raw(music_vol());
        self.0.volume(v * g);
        self
    }
    fn restart_point(&mut self, value: impl Into<Num<u32, 8>>) -> &mut Self {
        self.0.restart_point(value);
        self
    }
    fn playback(&mut self, playback_speed: impl Into<Num<u32, 8>>) -> &mut Self {
        self.0.playback(playback_speed);
        self
    }
    fn panning(&mut self, panning: impl Into<Num<i16, 8>>) -> &mut Self {
        self.0.panning(panning);
        self
    }
    fn set_pos(&mut self, pos: impl Into<Num<u32, 8>>) -> &mut Self {
        self.0.set_pos(pos);
        self
    }
}

pub struct MusicMixer<'a, 'm>(pub &'a mut Mixer<'m>);

impl agb_tracker::Mixer for MusicMixer<'_, '_> {
    type ChannelId = ChannelId;
    type SoundChannel = MusicChannel;

    fn channel(&mut self, channel_id: &ChannelId) -> Option<&mut MusicChannel> {
        // SAFETY: MusicChannel is repr(transparent) over SoundChannel.
        self.0.channel(channel_id).map(|c| unsafe { &mut *(c as *mut SoundChannel as *mut MusicChannel) })
    }
    fn play_sound(&mut self, channel: MusicChannel) -> Option<ChannelId> {
        self.0.play_sound(channel.0)
    }
}

const SFX_SLOTS: usize = 3;

pub struct Audio {
    tracker: Option<Tracker>,
    current: Music,
    pending: Option<Music>,
    sfx_ids: [Option<ChannelId>; SFX_SLOTS],
    next_slot: usize,
    sfx_vol: Num<i16, 8>,
    queued: [Option<(Sfx, u16)>; 8],
    music_frames: u32,
}

impl Audio {
    pub fn new() -> Self {
        Audio {
            tracker: None,
            current: Music::None,
            pending: None,
            sfx_ids: [const { None }; SFX_SLOTS],
            next_slot: 0,
            sfx_vol: Num::new(1),
            queued: [None; 8],
            music_frames: 0,
        }
    }

    pub fn update_volumes(&mut self, o: &Options) {
        unsafe { core::ptr::addr_of_mut!(MUSIC_VOL).write_volatile((o.music as i16) * 64) };
        self.sfx_vol = Num::from_raw((o.sfx as i16) * 64);
    }

    /// Request a music change; takes effect on the next `frame`.
    pub fn music(&mut self, m: Music) {
        if m != self.current || self.pending.is_some() {
            self.pending = Some(m);
        }
    }

    pub fn current_music(&self) -> Music {
        self.current
    }

    /// Queue a sound effect. `pitch` is raw Num<u32, 8> playback speed (256 = normal).
    pub fn play(&mut self, s: Sfx) {
        self.play_pitched(s, 256);
    }

    pub fn play_pitched(&mut self, s: Sfx, pitch: u16) {
        // de-duplicate identical sounds requested in the same frame
        for q in self.queued.iter() {
            if let Some((qs, _)) = q {
                if *qs == s {
                    return;
                }
            }
        }
        if let Some(slot) = self.queued.iter_mut().find(|q| q.is_none()) {
            *slot = Some((s, pitch));
        }
    }

    pub fn frame(&mut self, mixer: &mut Mixer) {
        if let Some(m) = self.pending.take() {
            if let Some(t) = &mut self.tracker {
                t.stop(&mut MusicMixer(mixer));
            }
            self.tracker = track(m).map(Tracker::new);
            self.current = m;
            self.music_frames = 0;
        }
        if let Some(t) = &mut self.tracker {
            t.step(&mut MusicMixer(mixer));
            self.music_frames += 1;
            // the clear jingle loops silence after it ends; release its channels
            if self.current == Music::Clear && self.music_frames >= 170 {
                t.stop(&mut MusicMixer(mixer));
                self.tracker = None;
            }
        }
        for i in 0..self.queued.len() {
            if let Some((s, pitch)) = self.queued[i].take() {
                if self.sfx_vol == Num::new(0) {
                    continue;
                }
                let slot = self.next_slot;
                self.next_slot = (self.next_slot + 1) % SFX_SLOTS;
                if let Some(id) = &self.sfx_ids[slot] {
                    if let Some(ch) = mixer.channel(id) {
                        ch.stop();
                    }
                }
                let mut ch = SoundChannel::new(sfx_data(s));
                ch.volume(self.sfx_vol);
                if pitch != 256 {
                    ch.playback(Num::<u32, 8>::from_raw(pitch as u32));
                }
                self.sfx_ids[slot] = mixer.play_sound(ch);
            }
        }
        mixer.frame();
    }
}
