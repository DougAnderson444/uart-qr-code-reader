//! UI logic and drawing routines for both embedded and simulator targets.
//!
//! For embedded targets, the InputEvent is touch but for Sim, it's mouse events,
//! so we abstract that away here as a Trait.
//!
//! For embedded targets, we get a QR Scan from a real QR scanner, but for Sim, we
//! generate a QR code from a hardcoded string. This is also abstracted away here.
mod state;
use state::QrState;

pub use embedded_graphics::prelude::Point;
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
use u8g2_fonts::{
    FontRenderer, fonts,
    types::{self, FontColor, VerticalPosition},
};

/// Project specific traits, for drawing QR Code on the display
pub trait Interactions {
    fn scan_qr(&mut self) -> Option<&str>;

    fn draw_qr(&mut self, text: &str);

    /// Touch detection
    fn touched(&mut self) -> Option<Point>;

    /// Sets QR Scan mode to manual
    fn manual_scan(&mut self);

    /// Sets QR Scan mode to automatic
    fn auto_scan(&mut self);

    /// Delay in milliseconds
    fn delay_ms(&mut self, ms: u32);
}

// implementation of Interactions for UiState.
impl<D: DrawTarget<Color = Rgb888> + Interactions> Interactions for UiState<D> {
    fn draw_qr(&mut self, text: &str) {
        self.draw_target.draw_qr(text);
    }

    fn touched(&mut self) -> Option<Point> {
        self.draw_target.touched()
    }

    fn manual_scan(&mut self) {
        self.draw_target.manual_scan();
    }

    fn auto_scan(&mut self) {
        self.draw_target.auto_scan();
    }

    fn delay_ms(&mut self, ms: u32) {
        self.draw_target.delay_ms(ms);
    }

    fn scan_qr(&mut self) -> Option<&str> {
        self.draw_target.scan_qr()
    }
}

pub struct UiState<D: DrawTarget<Color = Rgb888> + Interactions> {
    draw_target: D,
    pub qr_state: QrState,
}

impl<D: DrawTarget<Color = Rgb888> + Interactions> UiState<D> {
    pub fn new(draw_target: D) -> Self {
        Self {
            draw_target,
            qr_state: QrState::default(),
        }
    }

    /// Initial Screen
    pub fn init(&mut self)
    where
        <D as embedded_graphics::draw_target::DrawTarget>::Error: core::fmt::Debug,
    {
        self.manual_scan();
        self.clear();
        self.delay_ms(5);

        self.draw_text("Answer: 42");

        let text =
            "Scan Disabled 0123456789-0123456789-0123456789-0123456789-0123456789-0123456789";

        self.draw_text_box(text);
    }

    /// Returns a reference to the draw target.
    #[cfg(feature = "simulator")]
    #[allow(dead_code)]
    pub fn target(&self) -> &D {
        &self.draw_target
    }

    #[cfg(feature = "simulator")]
    #[allow(dead_code)]
    pub fn target_mut(&mut self) -> &mut D {
        &mut self.draw_target
    }

    /// CLears to Black
    pub fn clear(&mut self) {
        let _ = self.draw_target.clear(Rgb888::BLACK);
    }

    pub fn draw_ui(&mut self)
    where
        <D as embedded_graphics::draw_target::DrawTarget>::Error: core::fmt::Debug,
    {
        // Handle inputs
        if let Some(_coords) = self.touched() {
            self.qr_state = self.qr_state.toggle();

            // Clear the area first
            // hw.display.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);
            self.clear();

            self.delay_ms(5);

            // Display scan state
            match self.qr_state {
                QrState::Idle => {
                    self.manual_scan();
                    self.draw_text_box("Scan Disabled");
                }
                QrState::Scanning => {
                    self.auto_scan();
                    self.draw_text_box("Scan Enabled");
                }
            };

            self.delay_ms(400); // Debounce delay
        }

        // Update display based on state
        match self.qr_state {
            QrState::Idle => {
                self.delay_ms(1);
            }
            QrState::Scanning => {
                if let Some(line) = self.scan_qr() {
                    // copy the line into a new buffer
                    // take at most, up to the first 256 characters as a no_std byte array
                    // Trim anything beyond the length of the string
                    let line: [u8; 256] = {
                        let bytes = line.as_bytes();
                        let mut buffer = [0u8; 256];
                        let len = bytes.len().min(256);
                        buffer[..len].copy_from_slice(&bytes[..len]);
                        buffer
                    };
                    let line = core::str::from_utf8(&line)
                        .unwrap_or("")
                        .trim_end_matches(char::from(0));

                    // other way to do this is use heapless String
                    let line: heapless::String<256> = {
                        let mut s = heapless::String::new();
                        for &b in line.as_bytes() {
                            if s.push(b as char).is_err() {
                                break;
                            }
                        }
                        s
                    };

                    defmt::info!("QR line: {:?}", line.as_str());

                    self.clear();

                    self.delay_ms(5);
                    self.draw_text_box(&line);
                    self.delay_ms(100);
                    self.manual_scan();
                    self.draw_qr(&line);
                }
            }
        }
    }

    /// Draws text at the specified position.
    pub fn draw_text(&mut self, text: &str)
    where
        <D as embedded_graphics::draw_target::DrawTarget>::Error: core::fmt::Debug,
    {
        let font = FontRenderer::new::<fonts::u8g2_font_t0_30b_tf>();
        font.render_aligned(
            text,
            self.draw_target.bounding_box().center() + Point::new(0, 16),
            VerticalPosition::Baseline,
            types::HorizontalAlignment::Center,
            FontColor::Transparent(Rgb888::GREEN),
            &mut self.draw_target,
        )
        .unwrap();
    }

    /// Draws text box
    pub fn draw_text_box(&mut self, text: &str)
    where
        <D as embedded_graphics::draw_target::DrawTarget>::Error: core::fmt::Debug,
    {
        let character_style = MonoTextStyle::new(&FONT_10X20, Rgb888::GREEN);
        let textbox_style = TextBoxStyleBuilder::new()
            .height_mode(HeightMode::FitToText)
            .alignment(HorizontalAlignment::Left)
            .paragraph_spacing(6)
            .build();
        let bounds = Rectangle::new(Point::new(20, 0), Size::new(460, 800));

        let text_box = TextBox::with_textbox_style(text, bounds, character_style, textbox_style);
        text_box.draw(&mut self.draw_target).unwrap();
    }

    pub fn draw_qr(&mut self, text: &str) {
        self.draw_target.draw_qr(text);
    }
}
