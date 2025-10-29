#![no_main]
#![no_std]

mod hardware;

use defmt_rtt as _;
use panic_probe as _;

use nb::block;

#[cortex_m_rt::entry]
fn main() -> ! {
    defmt::info!("Hello, QR Code Scanner!");

    let mut hw = hardware::Hardware::new();

    // while Some qr scanner read bytes, log them, otherwise, small delay and continue
    loop {
        if let Some(byte) = hw.qr_scanner.read_byte() {
            // defmt::info!("Received byte: {=u8}", byte);
            // try to convert to char and log
            if let Some(c) = core::char::from_u32(byte as u32) {
                defmt::info!("Received char: {}", c);
            } else {
                defmt::info!("Received byte (non-char): {=u8}", byte);
            }
        }
    }
}
