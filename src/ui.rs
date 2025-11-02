//! UI logic and drawing routines for both embedded and simulator targets.

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_10X20},
    pixelcolor::Rgb888,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::Text,
};

pub struct UiState {
    pub scan_enabled: bool,
    // Add more UI state as needed
}

impl UiState {
    pub fn new() -> Self {
        Self {
            scan_enabled: false,
        }
    }
}

pub fn draw_ui<D: DrawTarget<Color = Rgb888>>(display: &mut D, state: &UiState) {
    // Example: clear screen
    let _ = display.clear(Rgb888::BLACK);

    // Draw "Scan Enabled" or "Scan Disabled"
    let text = if state.scan_enabled {
        "Scan Enabled"
    } else {
        "Scan Disabled"
    };
    let style = MonoTextStyle::new(&FONT_10X20, Rgb888::GREEN);
    let _ = Text::new(text, Point::new(0, 20), style).draw(display);

    // Draw a rectangle as a placeholder for QR code
    let rect = Rectangle::new(Point::new(100, 100), Size::new(200, 200));
    let _ = rect
        .into_styled(PrimitiveStyle::with_stroke(Rgb888::WHITE, 2))
        .draw(display);
}
