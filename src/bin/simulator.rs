//! Simulator binary for UI development using embedded-graphics-simulator.
#![cfg(not(target_arch = "arm"))]
#![cfg(feature = "simulator")]

use embedded_graphics::{
    Pixel,
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    mono_font::{MonoTextStyle, ascii::FONT_10X20},
    pixelcolor::Rgb888,
    prelude::*,
    text::Text,
};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};
use std::{ops::Deref, thread, time::Duration};

use uart_qr_code_reader::ui::{Interactions, UiState};

/// Newtype wrapping the simulator display to implement UiDrawable
/// To get SimScreen to implement the DrawTarget for the inner,
/// we can use Deref and DerefMut traits.
struct SimScreen {
    sim: SimulatorDisplay<Rgb888>,
    last_touch: Option<Point>,
}

impl SimScreen {
    fn new(sim: SimulatorDisplay<Rgb888>) -> Self {
        Self {
            sim,
            last_touch: None,
        }
    }
}

impl DrawTarget for SimScreen {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.sim.draw_iter(pixels)
    }
}

impl Deref for SimScreen {
    type Target = SimulatorDisplay<Rgb888>;

    fn deref(&self) -> &Self::Target {
        &self.sim
    }
}

impl OriginDimensions for SimScreen {
    fn size(&self) -> Size {
        self.sim.size()
    }
}

impl Interactions for SimScreen {
    fn draw_qr(&mut self, text: &str) {
        // For simulation purposes, just draw a rectangle with the text inside
        let style = MonoTextStyle::new(&FONT_10X20, Rgb888::WHITE);
        let _ = Text::new(text, Point::new(10, 50), style).draw(&mut self.sim);
    }

    fn scan_qr(&mut self) -> Option<&str> {
        Some("SIMULATED_QR_CODE")
    }

    fn delay_ms(&mut self, ms: u32) {
        thread::sleep(Duration::from_millis(ms as u64));
    }

    fn manual_scan(&mut self) {}

    fn auto_scan(&mut self) {}

    fn touched(&mut self) -> Option<Point> {
        self.last_touch.take()
    }
}

fn main() -> Result<(), std::convert::Infallible> {
    // Create a new simulator display with 65x65 pixels.
    let draw_target: SimulatorDisplay<Rgb888> = SimulatorDisplay::new(Size::new(480, 800));

    let output_settings = OutputSettingsBuilder::new().scale(1).build();
    let mut window = Window::new("try-uart", &output_settings);

    let mut ui = UiState::new(SimScreen::new(draw_target));

    ui.init();

    loop {
        window.update(ui.target());

        for event in window.events() {
            match event {
                SimulatorEvent::Quit => return Ok(()),
                SimulatorEvent::MouseButtonDown { point, .. } => {
                    println!("Touch at: {:?}", point);
                    ui.target_mut().last_touch = Some(point);
                }
                _ => {}
            }
        }

        ui.draw_ui();

        thread::sleep(Duration::from_millis(50));
    }
}
