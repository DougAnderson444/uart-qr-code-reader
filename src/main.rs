#![no_main]
#![no_std]

mod hardware;
use hardware::display::framebuffer::Framebuffer;

use defmt_rtt as _;
use panic_probe as _;

pub use heapless::{String, Vec};

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_10X20},
    pixelcolor::Rgb888,
    prelude::*,
    text::Text,
};
use u8g2_fonts::{
    FontRenderer, fonts,
    types::{FontColor, HorizontalAlignment, VerticalPosition},
};

use crate::hardware::display::{HEIGHT, WIDTH};

#[cortex_m_rt::entry]
fn main() -> ! {
    defmt::info!("Hello, QR Code Scanner!");

    let mut hw = hardware::Hardware::new();
    hw.auto_scan();

    // Clear the screen to black once
    hw.display.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);

    // --- Draw "Hello World" on top of the pattern ---
    let font = FontRenderer::new::<fonts::u8g2_font_t0_30b_tf>();
    let text = "u8g2_font_t0_30b_tf Font";

    let mut display = unsafe { Framebuffer::new(hw.display.framebuffer_mut()) };
    let style = MonoTextStyle::new(&FONT_10X20, Rgb888::GREEN);

    font.render_aligned(
        text,
        display.bounding_box().center() + Point::new(0, 16),
        VerticalPosition::Baseline,
        HorizontalAlignment::Center,
        FontColor::Transparent(Rgb888::GREEN),
        &mut display,
    )
    .unwrap();

    Text::new("Wake up, Neo...", Point::new(20, 30), style)
        .draw(&mut display)
        .unwrap();
    // --- End of Hello World ---

    hw.clean_framebuffer_cache();
    hw.display.refresh();
    // while Some qr scanner read bytes, log them, otherwise, small delay and continue
    loop {
        if let Some(byte) = hw.qr_scanner.read_byte() {
            // defmt::info!("Received byte: {=u8:x}", byte);
            if let Some(c) = core::char::from_u32(byte as u32) {
                defmt::info!("Received char: {}", c);
            }
        }
    }
}
