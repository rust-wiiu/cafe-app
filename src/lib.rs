#![no_std]

use cafe_rs::prelude::*;
use cafe_rs::sys::{gx2, proc_ui};

const SWAP_TIMEOUT: usize = 10;

#[macro_export]
macro_rules! main {
    ($app:ident) => {
        cafe_rs::rt::rpx! {
            fn main() {
                $app::run().unwrap()
            }
        }
    };
}

pub trait Application: Sized {
    fn run() -> Result<(), Error> {
        log::trace!("on_init");
        Self::on_init();

        log::trace!("new");
        let mut app = Self::new();

        unsafe {
            gx2::display::enable_tv(true);
            gx2::display::enable_drc(true);
        }

        let mut mem1 = None;

        let mut fg = None;

        let mut background = true;
        loop {
            let status = cafe_rs::process::handle_system_messages();

            if status == cafe_rs::process::Status::Exit {
                break;
            } else if background {
                // app moved to foreground
                debug_assert_eq!(status, cafe_rs::process::Status::Foreground);

                {
                    mem1 = Some(
                        cafe::alloc::record::<cafe::alloc::MEM1>(
                            std::num::NonZero::new(0xFFFF_1234).unwrap(),
                        )
                        .unwrap(),
                    );

                    fg = Some(
                        cafe::alloc::record::<cafe::alloc::FG>(
                            std::num::NonZero::new(0xFFFF_1234).unwrap(),
                        )
                        .unwrap(),
                    );
                }

                log::trace!("on_acquire");
                app.on_acquire();
                background = false;
            }

            log::trace!("update");
            app.update();

            log::trace!("sync");
            app.sync()?;

            log::trace!("render");
            app.render();
            // cafe::GX2SwapScanBuffers();
            // cafe::GX2DrawDone();
            cafe::graphics::display::request_swap();

            if status == proc_ui::Status::Releasing {
                // cafe::GX2DrawDone();
                log::trace!("on_release");
                app.on_release();

                {
                    unsafe {
                        cafe::alloc::restore(mem1.take().unwrap()).unwrap();
                        cafe::alloc::restore(fg.take().unwrap()).unwrap();
                    }
                }

                // cafe::GX2SetTVEnable(true);
                // cafe::GX2SetDRCEnable(true);
                // cafe::ProcUIDrawDoneRelease();
                unsafe {
                    gx2::display::enable_tv(true);
                    gx2::display::enable_drc(true);
                    proc_ui::drawing_done();
                }
                background = true;
            }
        }

        log::trace!("on_deinit");
        Self::on_deinit();

        Ok(())
    }

    /// Keep framerate in sync with display.
    fn sync(&mut self) -> Result<(), Error> {
        for _ in 0..SWAP_TIMEOUT {
            let status = cafe::graphics::sync::swap_status();

            if status.flips >= status.swaps {
                return Ok(());
            }

            cafe::graphics::sync::vsync();
        }
        return Err(Error::SwapTimeout);
    }

    /// Application logic
    ///
    /// Only called when in foreground.
    fn update(&mut self);

    /// Rendering graphics
    ///
    /// Only called when in foreground.
    fn render(&mut self);

    /// Called when application moves into the foreground.
    ///
    /// All foreground resources are now available.
    fn on_acquire(&mut self);

    /// Called when application moves into the background.
    ///
    /// All foreground resources must not be used or dropped.
    fn on_release(&mut self);

    fn new() -> Self;

    /// Only use when overriding default behavior. Use [on_start] instead.
    fn on_init() {
        cafe_rs::process::init(|| Ok(()));
        cafe_rs::graphics::init();
        cafe_rs::gamepad::init(true, true, false);
    }

    /// Only use when overriding default behavior. Use [on_stop] instead.
    fn on_deinit() {
        cafe_rs::gamepad::deinit();
        cafe_rs::graphics::deinit();
        cafe_rs::process::deinit();
    }
}

// static mut APP: Option<*mut (dyn Application + 'static)> = None;

// fn app<'a>() -> &'a mut dyn Application {
//     unsafe { &mut *APP.expect("App not initialized") }
// }

#[derive(Debug /* , thiserror::Error*/)]
pub enum Error {
    /*#[error(
        "Flip did not occur after {SWAP_TIMEOUT} vsync periods. Likely indicates GPU hang or very long frame times."
    )]*/
    SwapTimeout,
}

// Maybe setup exception handling with OSSetExceptionCallbackEx?
