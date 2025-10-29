//! QR Code Scanner module for the embedded system.
use defmt;
use heapless::{String, Vec};
use stm32f4xx_hal::{
    gpio::{Alternate, gpioc, gpiog},
    pac::USART6,
    prelude::*,
    serial::{Config, Rx, Serial, Tx},
    timer::SysDelay,
};

const MAX_BUFFER_SIZE: usize = 256;
const UNIT_QRCODE_UART_BAUD: u32 = 115200;

/// Represents the QR code scanner.
pub struct QrScanner {
    rx: Rx<USART6>,
    tx: Tx<USART6>,
    buffer: [u8; MAX_BUFFER_SIZE],
    buffer_len: usize,
}

impl QrScanner {
    /// Initializes the QR code scanner using USART6.
    pub fn new(
        usart6: USART6,
        rx_pin: gpiog::PG9<Alternate<8>>,
        tx_pin: gpiog::PG14<Alternate<8>>,
        rcc: &mut stm32f4xx_hal::rcc::Rcc,
    ) -> Self {
        let config = Config::default().baudrate(UNIT_QRCODE_UART_BAUD.bps());
        let (tx, rx) = Serial::new(usart6, (tx_pin, rx_pin), config, rcc)
            .unwrap()
            .split();

        Self {
            rx,
            tx,
            buffer: [0; MAX_BUFFER_SIZE],
            buffer_len: 0,
        }
    }

    /// Reads a line of text from the QR scanner.
    /// Returns Some(line) if a newline character is found, None otherwise.
    /// This is non-blocking.
    pub fn read_line(&mut self) -> Option<String<MAX_BUFFER_SIZE>> {
        while let Ok(byte) = self.rx.read() {
            defmt::debug!("QR Scanner received byte: {=u8}", byte);
            if self.buffer_len < MAX_BUFFER_SIZE {
                self.buffer[self.buffer_len] = byte;
                self.buffer_len += 1;
            }

            // Check for newline character, indicating end of message
            if byte == b'\n' {
                let mut end = self.buffer_len;
                // Trim trailing \r and \n
                if end > 0 && self.buffer[end - 1] == b'\n' {
                    end -= 1;
                }
                if end > 0 && self.buffer[end - 1] == b'\r' {
                    end -= 1;
                }

                let result = if end > 0 {
                    String::from_utf8(Vec::from_slice(&self.buffer[0..end]).unwrap()).ok()
                } else {
                    None
                };

                self.buffer_len = 0; // Reset buffer
                if result.is_some() {
                    return result;
                }
            }
        }
        None // No complete line received yet
    }

    /// Tries to read a single byte from the UART (non-blocking).
    pub fn read_byte(&mut self) -> Option<u8> {
        self.rx.read().ok()
    }

    /// Sends the initialization and scan mode commands to the QR scanner.
    pub fn init_scanner(&mut self, delay: &mut SysDelay) {
        // Handshake command
        let handshake_cmd = [0x23, 0x61, 0x41];
        self.write(&handshake_cmd);

        // Wait for the scanner to process the command and send a response
        delay.delay_ms(100_u32);

        // Read and log the handshake response for debugging
        let mut response_buf = [0u8; 32]; // A small buffer for the response
        let mut count = 0;
        while let Ok(byte) = self.rx.read() {
            if count < response_buf.len() {
                response_buf[count] = byte;
                count += 1;
            } else {
                break; // Buffer full
            }
        }

        if count > 0 {
            defmt::info!(
                "QR Scanner handshake response: {=[u8]:x}",
                &response_buf[..count]
            );
        } else {
            defmt::info!("QR Scanner: No handshake response received.");
        }

        // Set to auto scan mode
        let auto_scan_cmd = [0x21, 0x61, 0x41, 0x05];
        self.write(&auto_scan_cmd);
    }

    // /// Sends data to the QR scanner.
    // pub fn write_bytes(&mut self, data: &[u8]) {
    //     self.write(data);
    // }

    /// Sends data to the QR scanner.
    fn write(&mut self, data: &[u8]) {
        for byte in data {
            // Block until the byte is sent
            nb::block!(self.tx.write(*byte)).unwrap();
        }
    }
}
