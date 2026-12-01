#![no_std]
#![no_main]
#![cfg_attr(test, feature(custom_test_frameworks))]
#![cfg_attr(test, reexport_test_harness_main = "test_main")]
#![cfg_attr(test, test_runner(agb::test_runner::test_runner))]

extern crate alloc;

mod assets;
mod audio;
mod engine;
mod game;
mod res;
mod save;
mod scenes;
mod text;

use agb::{input::ButtonController, sound::mixer::Frequency};

use engine::{Ctx, Fader, Sky};
use scenes::Scene;

#[agb::entry]
fn main(mut gba: agb::Gba) -> ! {
    let mgr = gba.save.init_sram::<()>(1, save::SAVE_MAGIC).ok();
    let gfx = gba.graphics.get();
    let mixer = gba.mixer.mixer(Frequency::Hz18157);
    let save = save::SaveSys::new(mgr);

    let mut ctx = Ctx {
        gfx,
        mixer,
        audio: audio::Audio::new(),
        input: ButtonController::new(),
        save,
        sky: Sky::new(),
        fader: Fader::new(),
        frame: 0,
        sector_pal: 0,
        menu_sel: 0,
        perf_start: 0,
        perf_upd: 0,
    };
    ctx.load_palettes();

    let mut scene = Scene::Splash;
    loop {
        scene = scenes::run(&mut ctx, scene);
    }
}
