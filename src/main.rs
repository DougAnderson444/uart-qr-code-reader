//! QR Code scanner
#![no_main]
#![no_std]

mod hardware;
use cortex_m::asm::delay;
use hardware::{UserInput, display::framebuffer::Framebuffer};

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

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Scanning,
}

impl State {
    fn toggle(&self) -> Self {
        match self {
            State::Idle => State::Scanning,
            State::Scanning => State::Idle,
        }
    }
}

#[cortex_m_rt::entry]
fn main() -> ! {
    defmt::info!("Hello, QR Code Scanner!");

    let mut hw = hardware::Hardware::new();
    defmt::info!("Hardware initialized.");

    let mut state = State::Idle;

    // hw.auto_scan();
    hw.manual_scan();

    // Clear the screen to black once
    hw.display.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);
    hw.shared.delay.delay_ms(5);

    // --- Draw "Hello World" on top of the pattern ---
    let font = FontRenderer::new::<fonts::u8g2_font_t0_30b_tf>();
    let text = "Scan Disabled";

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

    loop {
        // Handle inputs
        if let Some(_coords) = hw.touched() {
            state = state.toggle();

            // Clear the area first
            hw.display.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);

            hw.shared.delay.delay_ms(5);

            // Display scan state
            let text_box = match state {
                State::Idle => {
                    hw.manual_scan();
                    TextBox::with_textbox_style(
                        "Scan Disabled",
                        bounds,
                        character_style,
                        textbox_style,
                    )
                }
                State::Scanning => {
                    hw.auto_scan();
                    TextBox::with_textbox_style(
                        "Scan Enabled",
                        bounds,
                        character_style,
                        textbox_style,
                    )
                }
            };

            text_box.draw(&mut display).unwrap();
            hw.clean_framebuffer_cache();
            hw.display.refresh();
            hw.shared.delay.delay_ms(100); // Debounce delay
        }

        // Update display based on state
        match state {
            State::Idle => {
                // Idle state actions
                hw.shared.delay.delay_ms(1);
            }
            State::Scanning => {
                // Scanning QR code actions
                if let Some(line) = hw.scan_qr() {
                    defmt::info!("QR line: {}", line.as_str());

                    // Clear the screen to black once
                    hw.display.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);

                    hw.shared.delay.delay_ms(5);
                    let text_box = TextBox::with_textbox_style(
                        line.as_str(),
                        bounds,
                        character_style,
                        textbox_style,
                    );
                    text_box.draw(&mut display).unwrap();
                    hw.shared.delay.delay_ms(100);

                    hw.clean_framebuffer_cache();
                    hw.display.refresh();

                    hw.manual_scan();

                    hw.display.draw_qr(&line);
                }
            }
        }
    }
}
