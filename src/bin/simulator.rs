//! Simulator binary for UI development using embedded-graphics-simulator.
#![cfg(not(target_arch = "arm"))]
#![cfg(feature = "simulator")]

use embedded_graphics::{pixelcolor::Rgb888, prelude::*};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};
use std::{thread, time::Duration};

use try_uart::ui::{UiState, draw_ui};

fn main() -> Result<(), std::convert::Infallible> {
    // Create a new simulator display with 65x65 pixels.
    let mut display: SimulatorDisplay<Rgb888> = SimulatorDisplay::new(Size::new(480, 800));

    let output_settings = OutputSettingsBuilder::new().scale(1).build();
    let mut window = Window::new("try-uart", &output_settings);

    let mut state = UiState::new();

    loop {
        draw_ui(&mut display, &state);
        window.update(&display);

        // Simulate toggling scan state every 2 seconds
        thread::sleep(Duration::from_millis(50));
        // state.scan_enabled = !state.scan_enabled;

        // Handle window events (close, etc.)
        for event in window.events() {
            match event {
                SimulatorEvent::Quit => return Ok(()),
                SimulatorEvent::MouseButtonDown { point, mouse_btn } => {
                    state.scan_enabled = !state.scan_enabled;
                    println!("Mouse clicked at {point:?} with button {mouse_btn:?}");
                }
                _ => {}
            }
        }
    }
}
