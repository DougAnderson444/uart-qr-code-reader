#![no_main]
#![no_std]

mod hardware;
use hardware::display::framebuffer::Framebuffer;

use defmt_rtt as _;
use panic_probe as _;

use core::ops::Sub;
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_10X20},
    pixelcolor::Rgb888,
    prelude::*,
    primitives::Rectangle,
};
use embedded_text::{
    TextBox,
    alignment::HorizontalAlignment,
    style::{HeightMode, TextBoxStyleBuilder},
};
pub use heapless::{String, Vec};
use stm32f4xx_hal::hal::delay::DelayNs;
use u8g2_fonts::{FontRenderer, fonts};

use crate::hardware::{
    constants::{QVGA_HEIGHT, QVGA_WIDTH},
    display::{HEIGHT, IMAGE_BUFFER_1, WIDTH},
};

#[cortex_m_rt::entry]
fn main() -> ! {
    defmt::info!("Hello, QR Code Scanner!");

    let mut hw = hardware::Hardware::new();
    defmt::info!("Hardware initialized.");
    hw.auto_scan();

    // Clear the screen to black once
    hw.display.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);
    hw.shared.delay.delay_ms(5);

    // --- Draw "Hello World" on top of the pattern ---
    let font = FontRenderer::new::<fonts::u8g2_font_t0_30b_tf>();
    let text = "0123456789ABCDEF0123456789ABCDEF0123456789ABC-DEF-12345678901234";

    let mut display = unsafe { Framebuffer::new(hw.display.framebuffer_mut()) };

    let character_style = MonoTextStyle::new(&FONT_10X20, Rgb888::GREEN);
    let textbox_style = TextBoxStyleBuilder::new()
        .height_mode(HeightMode::FitToText)
        .alignment(HorizontalAlignment::Justified)
        .paragraph_spacing(6)
        .build();

    // Specify the bounding box. Note the 0px height. The `FitToText` height mode will
    // measure and adjust the height of the text box in `into_styled()`.
    let bounds = Rectangle::new(Point::new(20, 30), Size::new(460, 800));

    let text_box = TextBox::with_textbox_style(text, bounds, character_style, textbox_style);
    text_box.draw(&mut display).unwrap();

    hw.clean_framebuffer_cache();
    hw.display.refresh();

    let mut qr_code_buffer: String<256> = String::new();

    // Track last touch poll time
    let mut last_touch_poll = hw.shared.timer.now();
    let mut last_touch: Option<ft6x06::TouchCoordinates> = None;
    let mut attempts = 0;

    loop {
        if let Some(line) = hw.scan_qr() {
            defmt::info!("QR line: {}", line.as_str());

            // Clear the screen to black once
            hw.display.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);

            hw.shared.delay.delay_ms(5);
            let text_box =
                TextBox::with_textbox_style(line.as_str(), bounds, character_style, textbox_style);
            text_box.draw(&mut display).unwrap();
            hw.shared.delay.delay_ms(100);

            hw.clean_framebuffer_cache();
            hw.display.refresh();
            qr_code_buffer.clear();

            hw.manual_scan();

            hw.display.draw_qr(&line);
        } else if hw
            .shared
            .timer
            .now()
            .sub(last_touch_poll)
            .to_millis()
            .gt(&1000)
        {
            defmt::info!("No QR Code detected after {} attempts", attempts);
            last_touch_poll = hw.shared.timer.now();
            attempts += 1;

            hw.shared.delay.delay_ms(10);

            match hw.display.touch.poll_coordinates_nonblocking() {
                Ok(Some(coords)) => {
                    if last_touch.is_none() {
                        defmt::info!("Touch at x={}, y={}", coords.x, coords.y);
                        last_touch = Some(coords);
                    }
                }
                Ok(None) => {
                    last_touch = None;
                }
                Err(_) => {
                    // I2C error, silent to avoid spam
                }
            }
        }
    }
}
