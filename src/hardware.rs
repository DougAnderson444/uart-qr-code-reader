use defmt::info;
use stm32f4xx_hal::{
    gpio::{gpioa, gpiob, gpioc, gpiod, gpiog, gpioh},
    i2c::I2c,
    pac::{CorePeripherals, I2C1, Peripherals, SCB},
    prelude::*,
    rcc::Config,
    serial::{self, Serial},
    timer::SysDelay,
};

/// QR code scanner module
pub mod qr_scanner;
use qr_scanner::QrScanner;

/// Holds all the hardware resources for the system.
pub struct Hardware {
    /// The QR code scanner.
    pub qr_scanner: QrScanner,
}

impl Hardware {
    /// Initializes all the hardware for the system.
    pub fn new() -> Self {
        let dp = Peripherals::take().unwrap();
        let cp = CorePeripherals::take().unwrap();

        let hse_freq = 8.MHz();
        let mut rcc = dp
            .RCC
            .freeze(Config::hse(hse_freq).pclk2(32.MHz()).sysclk(180.MHz()));
        let clocks = rcc.clocks;
        let mut delay = cp.SYST.delay(&clocks);

        let gpiog::Parts { pg9, pg14, .. } = dp.GPIOG.split(&mut rcc);

        // Initialize QR Scanner FIRST to test for initialization order issues
        info!("Initializing QR Scanner on pins PC6 and PC7");
        // USART6 TX: PG14 (AF8), RX: PG9 (AF8)
        let usart6 = dp.USART6;
        let mut qr_scanner = QrScanner::new(
            usart6,
            pg9.into_alternate(),
            pg14.into_alternate(),
            &mut rcc,
        );

        // init scanner
        info!("Initializing QR Scanner");
        qr_scanner.init_scanner(&mut delay);

        Self { qr_scanner }
    }
}
