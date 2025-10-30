//! QR Code Scanner module for the embedded system.
//!
//! 0x22 0x61 0x41 is a known control/ACK pattern from the module.
//!0x33 0x75 0x02
use core::ops::Sub;
use defmt;
use heapless::{String, Vec};
use stm32f4xx_hal::{
    gpio::{Alternate, gpiog},
    pac::{TIM2, USART6},
    prelude::*,
    // stm32f4xx_hal::serial::hal_1::nb::Rx
    serial::{Config, Error, Rx, Serial, Tx},
    timer::{Counter, CounterMs, SysDelay},
};

const MAX_BUFFER_SIZE: usize = 256;
const UNIT_QRCODE_UART_BAUD: u32 = 115200;
const ACK_PATTERN: [u8; 3] = [0x22, 0x61, 0x41];
const FLUSH_DELAY_MS: u32 = 100; // e.g., 300ms after last char

/// Scan mode for the QR scanner.
pub enum ScanMode {
    Auto,
    Manual,
}

impl ScanMode {
    /// cosnt for ScanMode::Auto => [0x21, 0x61, 0x41, 0x05],
    pub const AUTO_CMD: [u8; 4] = [0x21, 0x61, 0x41, 0x05];
    /// ScanMode::Manual => [0x21, 0x61, 0x41, 0x00],
    pub const MANUAL_CMD: [u8; 4] = [0x21, 0x61, 0x41, 0x00];

    /// Returns the command bytes for the scan mode
    pub fn command(&self) -> &[u8] {
        match self {
            ScanMode::Auto => &Self::AUTO_CMD,
            ScanMode::Manual => &Self::MANUAL_CMD,
        }
    }
}

/// Represents the QR code scanner.
pub struct QrScanner {
    rx: Rx<USART6>,
    tx: Tx<USART6>,
    buffer: [u8; MAX_BUFFER_SIZE],
    buffer_len: usize,
    timer: CounterMs<TIM2>,
    last_char_time: Option<fugit::Instant<u32, 1, 1_000>>,
}

impl QrScanner {
    /// Initializes the QR code scanner using USART6.
    pub fn new(
        usart6: USART6,
        rx_pin: gpiog::PG9<Alternate<8>>,
        tx_pin: gpiog::PG14<Alternate<8>>,
        rcc: &mut stm32f4xx_hal::rcc::Rcc,
        timer: CounterMs<stm32f4xx_hal::pac::TIM2>,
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
            timer,
            last_char_time: None,
        }
    }

    /// Set scan mode: auto or manual.
    pub fn set_scan_mode(&mut self, mode: ScanMode) -> bool {
        self.write(mode.command());
        self.assert_ack()
    }

    /// Start scanning (manual mode).
    pub fn start_scan(&mut self) {
        let cmd = [0x32, 0x75, 0x01];
        self.write(&cmd);
    }

    /// Stop scanning (manual mode).
    pub fn stop_scan(&mut self) {
        let cmd = [0x32, 0x75, 0x02];
        self.write(&cmd);
    }
    /// Reads a line of text from the QR scanner.
    /// Returns Some(line) if a newline character is found, None otherwise.
    /// This is non-blocking.
    pub fn read_line(&mut self) -> Option<String<MAX_BUFFER_SIZE>> {
        let now = self.timer.now();

        // Read all available bytes
        let mut got_byte = false;
        while let Ok(byte) = self.rx.read() {
            // defmt::info!("read_line: Received byte: {}", byte as char);
            if self.buffer_len < MAX_BUFFER_SIZE {
                self.buffer[self.buffer_len] = byte;
                self.buffer_len += 1;
            }
            self.last_char_time = Some(now);
            got_byte = true;
        }

        // If we received data this call, update last_char_time
        if got_byte && self.last_char_time.is_none() {
            self.last_char_time = Some(now);
        }

        // Check for timeout
        if let Some(last_time) = self.last_char_time {
            let delta = now.sub(last_time).to_millis();
            // defmt::info!(
            //     "read_line: timer.now() = {:?}, elapsed since last char: {} ms",
            //     now,
            //     delta
            // );
            if self.buffer_len > 0 && delta > FLUSH_DELAY_MS {
                let mut result = String::new();
                for &b in &self.buffer[..self.buffer_len] {
                    if result.push(b as char).is_err() {
                        defmt::warn!("read_line: Failed to push byte to string");
                        self.buffer_len = 0;
                        self.last_char_time = None;
                        return None;
                    }
                }
                defmt::info!("read_line: Returning string: {}", result.as_str());
                self.buffer_len = 0;
                self.last_char_time = None;
                return Some(result);
            }
        }
        None
    }

    /// Tries to read a single byte from the UART (non-blocking).
    pub fn read_byte(&mut self) -> nb::Result<u8, Error> {
        self.rx.read()
    }

    fn log_response(&mut self, delay: &mut SysDelay, label: &str) {
        let mut response_buf = [0u8; 32];
        let mut count = 0;
        let mut elapsed = 0;
        while elapsed < 100 {
            if let Ok(byte) = self.rx.read() {
                if count < response_buf.len() {
                    response_buf[count] = byte;
                    count += 1;
                }
            } else {
                delay.delay_ms(1_u32);
                elapsed += 1;
            }
        }
        if count > 0 {
            defmt::info!("{} response: {=[u8]:x}", label, &response_buf[..count]);
        } else {
            defmt::info!("{}: No response received.", label);
        }
    }

    /// Sends data to the QR scanner.
    fn write(&mut self, data: &[u8]) {
        self.flush_rx();
        for byte in data {
            // Block until the byte is sent
            nb::block!(self.tx.write(*byte)).unwrap();
        }
    }

    fn flush_rx(&mut self) {
        // Drain all existing data
        for _ in 0..50 {
            if self.rx.read().is_err() {
                break;
            }
        }
    }

    /// Asserts ACK
    pub fn assert_ack(&mut self) -> bool {
        let mut raw: Vec<u8, 256> = Vec::new();

        for _ in 0..5 {
            match nb::block!(self.rx.read()) {
                Ok(b) => {
                    if raw.push(b).is_err() {
                        break;
                    }
                }
                Err(_e) => {
                    defmt::warn!("Error reading ACK byte");
                    break;
                }
            }
        }

        defmt::info!("Initial ACK bytes read: {=[u8]:x}", &raw);

        if raw.len() >= 3 && raw[0..3] != ACK_PATTERN {
            defmt::warn!(
                "Unexpected ACK pattern: expected {=[u8]:x}, got {=[u8]:x}",
                ACK_PATTERN,
                &raw[0..3]
            );
            return false;
        }

        true
    }

    fn drain_into_string(&mut self) -> Option<String<256>> {
        let mut raw: Vec<u8, 256> = Vec::new();

        // drain
        loop {
            match self.rx.read() {
                Ok(b) => {
                    if raw.push(b).is_err() {
                        break;
                    }
                }
                Err(nb::Error::WouldBlock) => break,
                Err(_) => break,
            }
        }
        if raw.is_empty() {
            return None;
        }

        if raw.len() >= 3
            && ((raw[0] == 0x22 && raw[1] == 0x61 && raw[2] == 0x41)
                || (raw[0] == 0x33 && raw[1] == 0x75 && (raw[2] == 0x01 || raw[2] == 0x02)))
        {
            // ACK/control — ignore
            return None;
        }

        // remove trailing 0x00, CR, LF
        while raw
            .last()
            .is_some_and(|&b| b == 0 || b == b'\r' || b == b'\n')
        {
            raw.pop();
        }
        if raw.is_empty() {
            return None;
        }

        // convert to heapless String
        let mut s: String<256> = String::new();
        if core::str::from_utf8(&raw).is_ok() {
            for &b in raw.iter() {
                // safe to push since we checked len <= 256
                s.push(b as char).ok()?;
            }
            return Some(s);
        }
        None
    }
}
