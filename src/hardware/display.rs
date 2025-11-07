//! Display handling module for the embedded system.
mod qr_code;

use embedded_graphics::prelude::Size;
use ft6x06::Ft6X06;

use core::ops::Sub;
use stm32f4xx_hal::ltdc::Layer;
use stm32f4xx_hal::pac::TIM2;
use stm32f4xx_hal::timer::CounterMs;
// Use the hal crate like in the original main.rs
use stm32f4xx_hal as hal;
// And bring in the prelude for useful traits.
use hal::prelude::*;

use hal::{
    dsi::{
        ColorCoding, DsiChannel, DsiCmdModeTransmissionKind, DsiConfig, DsiHost, DsiInterrupts,
        DsiMode, DsiPhyTimers, DsiPllConfig, DsiVideoMode, LaneCount,
    },
    gpio::{Input, gpioh},
    ltdc::{DisplayController, PixelFormat},
    pac::{DMA2D, DSI, LTDC},
    rcc::Rcc,
    timer::SysDelay,
};

use crate::hardware::constants::{QVGA_HEIGHT, QVGA_WIDTH, TOUCH_TIMEOUT_MS};
use crate::hardware::display::qr_code::draw_qr_into_buffer;
use crate::hardware::{BusProxy, UserInput};

use self::nt35510::Nt35510;
pub mod nt35510;

pub mod framebuffer;

pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 800;

/// Framebuffer for ARGB8888 format (4 bytes er pixel).
/// FRAMEBUFFER is the actual memory region that the display hardware (the LTDC peripheral) reads from to refresh the screen.
/// It's placed in external SDRAM.
#[unsafe(link_section = ".sdram.framebuffer")]
pub static mut FRAMEBUFFER: [u32; WIDTH * HEIGHT] = [0x00_00_00_00; WIDTH * HEIGHT];

/// Back buffer 1 of the double buffering system for QVGA images in L8 format (1 bytes per pixel).
#[unsafe(link_section = ".sdram.image1")]
pub static mut IMAGE_BUFFER_1: [u8; QVGA_WIDTH * QVGA_HEIGHT] = [0; QVGA_WIDTH * QVGA_HEIGHT];

/// Alias for the touch screen.
pub type TouchScreen<'a> = Ft6X06<BusProxy<'a>>;

/// All display-related hardware.
pub struct Display<'a> {
    /// The DSI host.
    pub _dsi_host: DsiHost,
    /// The touch screen.
    pub touch: TouchScreen<'a>,
    /// The NT35510 display driver.
    _nt35510: Nt35510,
    /// The display controller.
    _ltdc: DisplayController<u32>,
    /// The size of the display.
    size: Size,
    /// User input
    input: UserInput,
}

impl<'a> Display<'a> {
    /// Initializes the display and touch screen.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        i2c: BusProxy<'a>,
        ltdc: LTDC,
        dma2d: DMA2D,
        dsi: DSI,
        ph7: gpioh::PH7<Input>,
        rcc: &mut Rcc,
        delay: &mut SysDelay,
    ) -> Self {
        // Initialize touchscreen FIRST, as it has a long calibration delay
        defmt::info!("Initializing touchscreen");
        let mut touch = Ft6X06::new(i2c, 0x38);

        defmt::info!("Running touchscreen calibration (this may take a while)...");
        let tsc = touch.ts_calibration(delay);
        match tsc {
            Err(e) => defmt::warn!("Error from ts_calibration: {}", e),
            Ok(u) => defmt::info!("ts_calibration returned {}", u),
        }

        // Now initialize the display
        let hse_freq = 8.MHz();

        // Reset display
        let mut lcd_reset = ph7.into_push_pull_output();
        delay.delay_ms(20_u32);
        lcd_reset.set_high();
        delay.delay_ms(10_u32);

        // Initialize LTDC with NT35510 configuration
        defmt::info!("Initializing LTDC");
        let mut ltdc = DisplayController::new(
            ltdc,
            dma2d,
            None,
            PixelFormat::ARGB8888,
            nt35510::DISPLAY_CONFIG,
            Some(hse_freq),
        );

        // Configure the LTDC layer 1 properly.
        defmt::info!("Configuring LTDC Layer 1");
        unsafe {
            let fb = &mut *core::ptr::addr_of_mut!(FRAMEBUFFER);
            ltdc.config_layer(Layer::L1, fb, PixelFormat::ARGB8888);
        }
        ltdc.enable_layer(Layer::L1);

        // Load a grayscale CLUT (Color Look-Up Table) for L8 pixel format support.
        defmt::info!("Loading grayscale CLUT for L8 format");
        let mut clut = [0u32; 256];
        for (i, item) in clut.iter_mut().enumerate() {
            let gray = i as u8;
            // ARGB8888 format: Alpha=255, R=G=B=gray
            *item = (0xFF << 24) | ((gray as u32) << 16) | ((gray as u32) << 8) | (gray as u32);
        }

        // Manually load the CLUT using pointer arithmetic because the PAC
        // defines FGCLUT as a single register, not an array.
        let dma2d_ptr = hal::pac::DMA2D::ptr();
        unsafe {
            let clut_ptr = &(*dma2d_ptr).fgclut() as *const _ as *mut u32;
            for (i, item) in clut.iter().enumerate() {
                clut_ptr.add(i).write_volatile(*item);
            }
        }

        // Load a grayscale CLUT (Color Look-Up Table) for L8 pixel format support.
        // The L8 format uses the pixel value as an index into this 256-entry table.
        defmt::info!("Loading grayscale CLUT for L8 format");
        let mut clut = [0u32; 256];
        for (i, item) in clut.iter_mut().enumerate() {
            let gray = i as u8;
            // ARGB8888 format: Alpha=255, R=G=B=gray
            *item = (0xFF << 24) | ((gray as u32) << 16) | ((gray as u32) << 8) | (gray as u32);
        }

        // Manually load the CLUT using the as_ptr() method from the PAC
        let dma2d = ltdc.dma2d();
        let clut_ptr = dma2d.fgclut().as_ptr();
        unsafe {
            for (i, item) in clut.iter().enumerate() {
                clut_ptr.add(i).write_volatile(*item);
            }
        }

        let ltdc_freq = 27_429.kHz();
        // Initialize DSI Host with NT35510-compatible settings
        let dsi_pll_config = unsafe { DsiPllConfig::manual(99, 2, 0, 4) };
        let dsi_config = DsiConfig {
            mode: DsiMode::Video {
                mode: DsiVideoMode::Burst,
            },
            lane_count: LaneCount::DoubleLane,
            channel: DsiChannel::Ch0,
            hse_freq,
            ltdc_freq,
            interrupts: DsiInterrupts::None,
            color_coding_host: ColorCoding::TwentyFourBits,
            color_coding_wrapper: ColorCoding::TwentyFourBits,
            lp_size: 64,
            vlp_size: 64,
        };

        defmt::info!("Initializing DSI {:?} {:?}", dsi_config, dsi_pll_config);
        let mut dsi_host = DsiHost::init(
            dsi_pll_config,
            nt35510::DISPLAY_CONFIG,
            dsi_config,
            dsi,
            rcc,
        )
        .unwrap();

        dsi_host.configure_phy_timers(DsiPhyTimers {
            dataline_hs2lp: 35,
            dataline_lp2hs: 35,
            clock_hs2lp: 35,
            clock_lp2hs: 35,
            dataline_max_read_time: 0,
            stop_wait_time: 10,
        });

        dsi_host.set_command_mode_transmission_kind(DsiCmdModeTransmissionKind::AllInLowPower);
        dsi_host.start();
        dsi_host.enable_bus_turn_around();

        dsi_host.set_command_mode_transmission_kind(DsiCmdModeTransmissionKind::AllInHighSpeed);
        dsi_host.force_rx_low_power(true);

        // This call is critical and must happen before nt35510.init()

        // Initialize the LCD controller
        defmt::info!("Initializing NT35510 (B08 revision)");
        let mut nt35510 = Nt35510::new();
        nt35510.init(&mut dsi_host, delay).unwrap();

        let input = UserInput::new();

        Self {
            _dsi_host: dsi_host,
            touch,
            _nt35510: nt35510,
            _ltdc: ltdc,
            size: Size::new(WIDTH as u32, HEIGHT as u32),
            input,
        }
    }

    /// Toggles between the color test and BER test patterns.
    pub fn toggle_test_pattern(&mut self, current_pattern: &mut u8) {
        *current_pattern = 1 - *current_pattern;
        if *current_pattern == 0 {
            self._dsi_host.enable_color_test();
            defmt::info!("Color test pattern");
        } else {
            self._dsi_host.enable_ber_test();
            defmt::info!("BER test pattern");
        }
    }

    /// Draw an image from a slice of pixels
    pub fn draw_image(&mut self, x: usize, y: usize, width: usize, height: usize, image: &[u32]) {
        assert!(image.len() >= width * height, "Image buffer too small");
        assert!(
            x + width <= WIDTH && y + height <= HEIGHT,
            "Image dimensions out of bounds"
        );

        // Use raw pointers instead of references
        unsafe {
            let framebuffer_ptr = &raw mut FRAMEBUFFER as *mut u32;

            for dy in 0..height {
                let fb_offset = (y + dy) * WIDTH + x;
                let img_offset = dy * width;

                // Copy using raw pointers
                core::ptr::copy_nonoverlapping(
                    image.as_ptr().add(img_offset),
                    framebuffer_ptr.add(fb_offset),
                    width,
                );
            }
        }

        self._ltdc.reload();
    }

    /// Draw an image from QSPI Flash directly to the framebuffer using DMA2D
    pub fn draw_image_from_qspi(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        qspi_address: u32,
    ) {
        assert!(
            x + width <= WIDTH && y + height <= HEIGHT,
            "Image dimensions out of bounds"
        );

        unsafe {
            let dma2d = self._ltdc.dma2d();

            // Wait for any previous operation to complete
            while dma2d.cr().read().start().bit_is_set() {}

            // Set mode to Memory-to-Memory with Pixel Format Conversion
            dma2d.cr().write(|w| w.mode().bits(0b01));

            // Configure foreground (source from QSPI)
            dma2d.fgmar().write(|w| w.bits(qspi_address));
            dma2d.fgor().write(|w| w.bits(0)); // No offset in source

            // Set source format (depends on your image format in QSPI)
            dma2d.fgpfccr().write(|w| w.cm().bits(0b000)); // ARGB8888 format

            // Configure destination (framebuffer)
            let dest_offset = x + WIDTH * y;
            let framebuffer_ptr = &raw const FRAMEBUFFER as *const u32;
            dma2d
                .omar()
                .write(|w| w.bits((framebuffer_ptr as usize + dest_offset * 4) as u32));
            dma2d.oor().write(|w| w.bits((WIDTH - width) as u32));

            // Set output format
            dma2d.opfccr().write(|w| w.cm().bits(0b000)); // ARGB8888 format

            // Configure size
            dma2d.nlr().write(|w| {
                w.nl().bits(height as u16);
                w.pl().bits(width as u16)
            });

            // Start transfer
            dma2d.cr().modify(|_, w| w.start().set_bit());

            // Wait for completion (optional - could be made asynchronous)
            while dma2d.cr().read().start().bit_is_set() {}
        }

        // Refresh display
        self._ltdc.reload();
    }

    /// Load an image from a raw buffer of ARGB8888 pixels
    pub fn load_image(&mut self, x: usize, y: usize, width: usize, height: usize, data: &[u8]) {
        assert!(
            data.len() >= width * height * 4,
            "Image data buffer too small"
        );
        assert!(
            x + width <= WIDTH && y + height <= HEIGHT,
            "Image dimensions out of bounds"
        );

        unsafe {
            let framebuffer_ptr = &raw mut FRAMEBUFFER as *mut u32;

            for dy in 0..height {
                for dx in 0..width {
                    let fb_pos = (y + dy) * WIDTH + (x + dx);
                    let data_pos = (dy * width + dx) * 4;

                    // Convert RGBA bytes to ARGB32 word
                    let a = data[data_pos + 3] as u32;
                    let r = data[data_pos] as u32;
                    let g = data[data_pos + 1] as u32;
                    let b = data[data_pos + 2] as u32;

                    // Set directly using raw pointer
                    *framebuffer_ptr.add(fb_pos) = (a << 24) | (r << 16) | (g << 8) | b;
                }
            }
        }

        self._ltdc.reload();
    }

    /// Fills a rectangle with a specific color
    pub fn fill_rect(
        &mut self,
        top_left: (usize, usize),
        bottom_right: (usize, usize),
        color: u32,
    ) {
        unsafe {
            let dma2d = self._ltdc.dma2d();

            // Configure color mode (ARGB8888)
            dma2d.opfccr().write(|w| w.cm().bits(0b000));
            dma2d.ocolr().write(|w| w.bits(color));

            // Destination address
            let offset = top_left.0 + WIDTH * top_left.1;
            let base_ptr = &raw const FRAMEBUFFER as *const u32;
            dma2d
                .omar()
                .write(|w| w.bits((base_ptr as usize + offset * 4) as u32));

            // Line length and number of lines
            dma2d.nlr().write(|w| {
                w.pl().bits((bottom_right.0 - top_left.0) as u16);
                w.nl().bits((bottom_right.1 - top_left.1) as u16)
            });

            // Output offset
            dma2d.oor().write(|w| {
                w.lo()
                    .bits(WIDTH as u16 - (bottom_right.0 - top_left.0) as u16)
            });

            // Start transfer (register-to-memory mode)
            dma2d
                .cr()
                .modify(|_, w| w.mode().bits(0b11).start().set_bit());
        }

        // Refresh LTDC
        self._ltdc.reload();
    }

    /// Get a mutable reference to the framebuffer
    pub fn framebuffer_mut(&mut self) -> *mut u32 {
        &raw mut FRAMEBUFFER as *mut u32
    }

    /// Get a reference to the framebuffer
    pub fn framebuffer(&self) -> *const u32 {
        &raw const FRAMEBUFFER as *const u32
    }

    /// Force a display refresh
    pub fn refresh(&self) {
        self._ltdc.reload();
    }

    /// Draw a grayscale (L8: 8-bit luminance) image from a slice to a rectangular area of the framebuffer
    /// using DMA2D with pixel format conversion.
    pub fn draw_l8_slice(&mut self, x: usize, y: usize, width: usize, height: usize, image: &[u8]) {
        assert!(image.len() >= width * height, "Image buffer too small");
        assert!(
            x + width <= WIDTH && y + height <= HEIGHT,
            "Image dimensions out of bounds"
        );

        unsafe {
            let dma2d = self._ltdc.dma2d();

            // Wait for any previous operation to complete
            while dma2d.cr().read().start().bit_is_set() {}

            // Set mode to Memory-to-Memory with Pixel Format Conversion
            dma2d.cr().write(|w| w.mode().bits(0b01));

            // Configure foreground (source from the slice)
            dma2d.fgmar().write(|w| w.bits(image.as_ptr() as u32));
            dma2d.fgor().write(|w| w.lo().bits(0)); // No offset in source

            // Set source format to L8 (8-bit luminance)
            dma2d.fgpfccr().write(|w| w.cm().bits(0b0101));

            // Configure destination (framebuffer)
            let dest_offset = x + WIDTH * y;
            let framebuffer_ptr = &raw const FRAMEBUFFER as *const u32;
            dma2d
                .omar()
                .write(|w| w.bits((framebuffer_ptr as usize + dest_offset * 4) as u32));
            dma2d.oor().write(|w| w.lo().bits((WIDTH - width) as u16));

            // Set output format to ARGB8888
            dma2d.opfccr().write(|w| w.cm().bits(0b0000));

            // Configure size
            dma2d.nlr().write(|w| {
                w.nl().bits(height as u16);
                w.pl().bits(width as u16)
            });

            // Start transfer
            dma2d.cr().modify(|_, w| w.start().set_bit());

            // Wait for completion to be safe and avoid artifacts
            while dma2d.cr().read().start().bit_is_set() {}
        }
    }

    /// Draw a grayscale (L8) image from a slice to the framebuffer using the CPU.
    /// This is a diagnostic function to bypass the DMA2D.
    pub fn draw_l8_slice_cpu(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        image: &[u8],
    ) {
        assert!(image.len() >= width * height, "Image buffer too small");
        assert!(
            x + width <= WIDTH && y + height <= HEIGHT,
            "Image dimensions out of bounds"
        );

        unsafe {
            let framebuffer_ptr = self.framebuffer_mut(); // Get mutable pointer to framebuffer

            for dy in 0..height {
                for dx in 0..width {
                    let src_pos = dy * width + dx;
                    let dest_pos = (y + dy) * WIDTH + (x + dx);

                    let gray = image[src_pos];
                    let color =
                        (0xFF << 24) | ((gray as u32) << 16) | ((gray as u32) << 8) | (gray as u32);

                    // Set directly using raw pointer
                    *framebuffer_ptr.add(dest_pos) = color;
                }
            }
        }
    }

    /// Draw QR code into the [Display]'s FRAMEBUFFER
    pub fn draw_qr(&mut self, text: &str) {
        // This chooses IMAGE_BUFFER_1 and writes the QR image into it.
        // Call from an interrupt-free context or ensure exclusive access to the buffer.
        unsafe {
            // Get a mutable reference to the SDRAM buffer and draw the QR into it.
            let fb = &mut *core::ptr::addr_of_mut!(IMAGE_BUFFER_1);
            draw_qr_into_buffer(text, fb, QVGA_WIDTH, QVGA_HEIGHT);
        }

        let x = (WIDTH - QVGA_WIDTH) / 2;
        let y = (HEIGHT - QVGA_HEIGHT) / 2;

        unsafe {
            let image = &mut *core::ptr::addr_of_mut!(IMAGE_BUFFER_1);
            self.draw_l8_slice(x, y, QVGA_WIDTH, QVGA_HEIGHT, image);
        }
    }

    /// Polls for touch input
    pub fn touched(
        &mut self,
        timer: &CounterMs<TIM2>,
        delay: &mut SysDelay,
    ) -> Option<ft6x06::TouchCoordinates> {
        if timer
            .now()
            .sub(self.input.last_touch_poll)
            .to_millis()
            .gt(&TOUCH_TIMEOUT_MS)
        {
            defmt::debug!("No QR Code detected after {} attempts", self.input.attempts);
            self.input.last_touch_poll = timer.now();
            self.input.attempts += 1;

            delay.delay_ms(10);

            match self.touch.poll_coordinates_nonblocking() {
                Ok(Some(coords)) => {
                    if self.input.last_touch.is_none() {
                        defmt::info!("Touch at x={}, y={}", coords.x, coords.y);
                        self.input.last_touch = Some(coords);
                    }
                    self.input.last_touch
                }
                Ok(None) => {
                    self.input.last_touch = None;
                    None
                }
                Err(_) => {
                    // I2C error, silent to avoid spam
                    None
                }
            }
        } else {
            None
        }
    }
}

// impl Interactions for Display<'_> {
//     fn draw_qr(&mut self, text: &str) {
//         self.draw_qr(text);
//     }
//
//     fn touched(&mut self) -> Option<Point> {
//         // Touch detection is handled in the touched() method above.
//         self.touched(timer, delay)
//     }
//
//     fn manual_scan(&mut self) {
//         todo!()
//     }
// }
