//! QR Code scanner
#![no_main]
#![no_std]

mod ui;
use ui::UiState;

mod hardware;

use defmt_rtt as _;
use panic_probe as _;

#[cortex_m_rt::entry]
fn main() -> ! {
    let hw = hardware::Hardware::new();

    let mut ui = UiState::new(hw);

    ui.init();

    loop {
        ui.draw_ui();
    }
}
