//! Hardware for this project.
/// SDRAM, QSPI init
pub mod board;
use board::init_sdram;

/// Hardware constants and initialization code.
pub mod constants;
use constants::XCLK_FREQUENCY_HZ;

/// LCD TFT display with touch screen controller
pub mod display;
use display::{Display, HEIGHT, WIDTH};

mod user_input;
use embedded_graphics::{
    Pixel,
    pixelcolor::Rgb888,
    prelude::{DrawTarget, OriginDimensions},
};
use uart_qr_code_reader::ui::Point;
pub use user_input::UserInput;

mod qr_scanner;
use qr_scanner::QrScanner;

use defmt::info;
use shared_bus::{CortexMMutex, I2cProxy};
use stm32f4xx_hal::{
    gpio::{gpioa, gpiob, gpioc, gpiod, gpiog, gpioh},
    i2c::I2c,
    pac::{CorePeripherals, I2C1, Peripherals, SCB, TIM2},
    prelude::*,
    rcc::Config,
    timer::{CounterMs, SysDelay},
};

use crate::{hardware::qr_scanner::ScanMode, ui};

/// Alias for the I2C bus.
pub type I2cBus = I2c<I2C1>;

/// I2C bus abstraction so it can be shared safely.
pub type BusProxy<'a> = I2cProxy<'a, CortexMMutex<I2cBus>>;

/// Holds all the hardware resources for the system.
pub struct Hardware<'a> {
    pub qr_scanner: QrScanner,
    /// The display and touch screen controller.
    pub display: Display<'a>,
    /// Shared resources that can be accessed from multiple places.
    pub shared: SharedResources,
    /// System Control Block for cache management
    scb: SCB,
}

/// Holds resources that need to be shared across different parts of the application.
pub struct SharedResources {
    /// System delay.
    pub delay: SysDelay,
    /// Timer in millis
    pub timer: CounterMs<TIM2>,
}

// fix PC1 to this display
impl<'a> Hardware<'a> {
    /// Initializes all the hardware for the system.
    pub fn new() -> Self {
        let dp = Peripherals::take().unwrap();
        let cp = CorePeripherals::take().unwrap();

        let hse_freq = 8.MHz();
        let mut rcc = dp.RCC.freeze(
            Config::hse(hse_freq)
                .pclk1(24.MHz()) // Lower APB1 clock for TIM2
                .pclk2(32.MHz())
                .sysclk(180.MHz()),
        );
        let clocks = rcc.clocks;
        let mut delay = cp.SYST.delay(&clocks);

        // Setup TIMER (TIM_) for timeouts
        defmt::info!("Initializing TIM2 for millisecond timing");
        let mut timer = dp.TIM2.counter_ms(&mut rcc);
        timer
            .start(fugit::Duration::<u32, 1, 1_000>::from_ticks(0_000))
            .unwrap();
        defmt::info!("TIM2 initialized.");

        let fmc = dp.FMC;

        let gpioa::Parts { pa6, .. } = dp.GPIOA.split(&mut rcc);

        let gpiob::Parts {
            // pb7, // LED
            pb8,
            pb9,
            ..
        } = dp.GPIOB.split(&mut rcc);

        let gpioe = dp.GPIOE.split(&mut rcc);
        let gpiof = dp.GPIOF.split(&mut rcc);
        let gpioi = dp.GPIOI.split(&mut rcc);

        let gpioc::Parts { pc0, .. } = dp.GPIOC.split(&mut rcc);

        let gpiod::Parts {
            pd0,
            pd1,
            pd8,
            pd9,
            pd10,
            pd14,
            pd15,
            ..
        } = dp.GPIOD.split(&mut rcc);

        let gpiog::Parts {
            pg0,
            pg1,
            pg4,
            pg5,
            pg8,
            pg15,
            pg9,
            pg14,
            ..
        } = dp.GPIOG.split(&mut rcc);

        // Initialize QR Scanner FIRST to test for initialization order issues
        info!("Initializing QR Scanner on pins PC6 and PC7");
        // USART6 TX: PG14 (AF8), RX: PG9 (AF8)
        let usart6 = dp.USART6;
        let qr_scanner = QrScanner::new(
            usart6,
            pg9.into_alternate(),
            pg14.into_alternate(),
            &mut rcc,
        );
        let gpioh::Parts {
            ph2,
            ph3,
            ph7,
            ph8,
            ph9,
            ph10,
            ph11,
            ph12,
            ph13,
            ph14,
            ph15,
            ..
        } = dp.GPIOH.split(&mut rcc);

        init_sdram(
            &mut rcc,
            fmc,
            &mut delay,
            board::SDRamConfig {
                gpiof,
                pg0,
                pg1,
                pg4,
                pg5,
                pg8,
                pg15,
                pd0,
                pd1,
                pd8,
                pd9,
                pd10,
                pd14,
                pd15,
                gpioe,
                gpioi,
                pc0,
                ph2,
                ph3,
                ph8,
                ph9,
                ph10,
                ph11,
                ph12,
                ph13,
                ph14,
                ph15,
            },
        );

        // Configure XCLK from the value in `constants.rs`
        info!("Configuring XCLK (PWM) on PA6 at {} Hz", XCLK_FREQUENCY_HZ);
        let pa6 = pa6.into_alternate();

        // Setup PWM according to stm32f4xx-hal 0.22.1 examples
        let (_, (ch1, _, _, _)) = dp.TIM3.pwm_hz(XCLK_FREQUENCY_HZ.Hz(), &mut rcc);
        let mut pwm_ch1 = ch1.with(pa6);
        let max_duty = pwm_ch1.get_max_duty();
        pwm_ch1.set_duty(max_duty / 2); // 50% duty cycle
        pwm_ch1.enable();

        info!("XCLK enabled");
        let i2c_scl_sda_pins = (pb8, pb9);
        let i2c = I2c::new(dp.I2C1, i2c_scl_sda_pins, 100.kHz(), &mut rcc);
        let bus: &'static _ = shared_bus::new_cortexm!(I2cBus = i2c).unwrap();
        let display_i2c_proxy = bus.acquire_i2c();

        let display = Display::new(
            display_i2c_proxy,
            dp.LTDC,
            dp.DMA2D,
            dp.DSI,
            ph7,
            &mut rcc,
            &mut delay,
        );

        Self {
            qr_scanner,
            display,
            shared: SharedResources { delay, timer },
            scb: cp.SCB,
        }
    }

    /// Clean the D-Cache for the framebuffer region
    pub fn clean_framebuffer_cache(&mut self) {
        // After drawing, clean the D-Cache for the framebuffer region
        // to ensure the LTDC peripheral sees the new data.
        unsafe {
            let framebuffer_slice = core::slice::from_raw_parts(
                &raw const display::FRAMEBUFFER as *const u32,
                WIDTH * HEIGHT,
            );
            self.scb.clean_dcache_by_slice(framebuffer_slice);
        }
    }
}

impl ui::Interactions for Hardware<'_> {
    fn scan_qr(&mut self) -> Option<&str> {
        self.qr_scanner.read_line(&self.shared.timer)
    }

    fn draw_qr(&mut self, text: &str) {
        self.display.draw_qr(text);
        self.clean_framebuffer_cache();
    }

    fn touched(&mut self) -> Option<Point> {
        self.display
            .touched(&self.shared.timer, &mut self.shared.delay)
            .map(|point| Point {
                x: point.x as i32,
                y: point.y as i32,
            })
    }

    fn manual_scan(&mut self) {
        let success = self.qr_scanner.set_scan_mode(ScanMode::Manual);
        defmt::info!("Set QR Scanner to Manual Scan Mode: {}", success);
    }

    fn delay_ms(&mut self, ms: u32) {
        self.shared.delay.delay_ms(ms);
    }

    fn auto_scan(&mut self) {
        let success = self.qr_scanner.set_scan_mode(ScanMode::Auto);
        defmt::info!("Set QR Scanner to Auto Scan Mode: {}", success);
    }
}

impl OriginDimensions for Hardware<'_> {
    fn size(&self) -> embedded_graphics::prelude::Size {
        self.display.size()
    }
}

impl DrawTarget for Hardware<'_> {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.display.draw_iter(pixels)
    }

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> {
        self.display.clear(color)
    }
}
