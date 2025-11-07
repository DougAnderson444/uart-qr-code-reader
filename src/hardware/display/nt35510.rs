// Rewritten NT35510 driver (Rust) to align with the reference C implementation.
// - Corrected timing (HSYNC/HBP/HFP and VSYNC/VBP/VFP).
// - Longer SLPOUT delay (120ms) consistent with typical panel requirements.
// - write_cmd accepts Option<u8> so "no param" commands are explicit.
// - Added orientation, brightness and display on/off helpers to mirror the C API.
// - Added small Error enum for clearer error handling.
#![allow(dead_code)]
use stm32f4xx_hal::{hal::delay::DelayNs as _, timer::SysDelay};

use super::hal::{dsi::DsiHost, ltdc};

pub const CMD_NOP: u8 = 0x00;
pub const CMD_SWRESET: u8 = 0x01;
pub const CMD_RDDID: u8 = 0x04;
pub const CMD_RDID1: u8 = 0xDA;
pub const CMD_RDID2: u8 = 0xDB;
pub const CMD_RDID3: u8 = 0xDC;
pub const CMD_SLPOUT: u8 = 0x11;
pub const CMD_DISPON: u8 = 0x29;
pub const CMD_DISPOFF: u8 = 0x28;
pub const CMD_CASET: u8 = 0x2A;
pub const CMD_RASET: u8 = 0x2B;
pub const CMD_RAMWR: u8 = 0x2C;
pub const CMD_MADCTL: u8 = 0x36;
pub const CMD_COLMOD: u8 = 0x3A;
pub const CMD_WRDISBV: u8 = 0x51;
pub const CMD_WRCTRLD: u8 = 0x53;
pub const CMD_WRCABC: u8 = 0x55;
pub const CMD_WRCABCMB: u8 = 0x5E;

// Panel COLMOD payloads (controller-specific values; 0x77 is common for some NT35xx RGB888)
pub const COLMOD_RGB565: u8 = 0x55; // many controllers use 0x55 for 16bpp
pub const COLMOD_RGB888: u8 = 0x77; // keep the value you used; confirm with hw datasheet

// MADCTL bits commonly used (these are generic bit definitions; adapt if your panel differs)
pub const MADCTL_MY: u8 = 0x80; // Row Address Order
pub const MADCTL_MX: u8 = 0x40; // Column Address Order
pub const MADCTL_MV: u8 = 0x20; // Row/Column Exchange
pub const MADCTL_ML: u8 = 0x10; // Vertical Refresh Order
pub const MADCTL_BGR: u8 = 0x08; // BGR vs RGB
pub const MADCTL_MH: u8 = 0x04; // Horizontal Refresh ORDER

// Portrait mode bits baseline (C driver uses 0 for portrait; other bits are used to control BGR and flips)
pub const MADCTR_MODE_PORTRAIT: u8 = 0x00;

// DISPLAY_CONFIG matching nt35510.h timing for 480x800 portrait mode
pub const DISPLAY_CONFIG: ltdc::DisplayConfig = ltdc::DisplayConfig {
    active_width: super::WIDTH as _,
    active_height: super::HEIGHT as _,
    h_back_porch: 34,
    h_front_porch: 34,
    h_sync: 2,
    // Vertical timings to target PCLK of ~31.35MHz
    v_back_porch: 65,
    v_front_porch: 65,
    v_sync: 20,
    frame_rate: 60,
    h_sync_pol: true,
    v_sync_pol: true,
    no_data_enable_pol: false,
    pixel_clock_pol: true,
};

#[derive(Debug)]
pub enum Error {
    Dsi,
    NotInitialized,
    InvalidParam,
}

pub struct Nt35510 {
    pub initialized: bool,
    orientation: u8, // store current MADCTL value for convenience
}

impl Nt35510 {
    pub fn new() -> Self {
        Self {
            initialized: false,
            orientation: MADCTR_MODE_PORTRAIT,
        }
    }

    /// Initialize NT35510 controller with the proprietary sequence.
    /// This follows the C sequence closely (register values preserved).
    pub fn init(&mut self, dsi_host: &mut DsiHost, delay: &mut SysDelay) -> Result<(), Error> {
        defmt::info!("Initializing NT35510 (Rust port aligned to reference C) ...");

        // Page 1 enable (LV2)
        self.write_reg(dsi_host, 0xF0, &[0x55, 0xAA, 0x52, 0x08, 0x01])?;
        self.write_reg(dsi_host, 0xB0, &[0x03, 0x03, 0x03])?;
        self.write_reg(dsi_host, 0xB6, &[0x46, 0x46, 0x46])?;
        self.write_reg(dsi_host, 0xB1, &[0x03, 0x03, 0x03])?;
        self.write_reg(dsi_host, 0xB7, &[0x36, 0x36, 0x36])?;
        self.write_reg(dsi_host, 0xB2, &[0x00, 0x00, 0x02])?;
        self.write_reg(dsi_host, 0xB8, &[0x26, 0x26, 0x26])?;
        self.write_reg(dsi_host, 0xBF, &[0x01])?;
        self.write_reg(dsi_host, 0xB3, &[0x09, 0x09, 0x09])?;
        self.write_reg(dsi_host, 0xB9, &[0x36, 0x36, 0x36])?;
        self.write_reg(dsi_host, 0xB5, &[0x08, 0x08, 0x08])?;
        self.write_reg(dsi_host, 0xBA, &[0x26, 0x26, 0x26])?;
        self.write_reg(dsi_host, 0xBC, &[0x00, 0x80, 0x00])?;
        self.write_reg(dsi_host, 0xBD, &[0x00, 0x80, 0x00])?;
        self.write_reg(dsi_host, 0xBE, &[0x00, 0x50])?;

        // Page 0 enable
        self.write_reg(dsi_host, 0xF0, &[0x55, 0xAA, 0x52, 0x08, 0x00])?;
        self.write_reg(dsi_host, 0xB1, &[0xFC, 0x00])?;
        self.write_reg(dsi_host, 0xB6, &[0x03])?;
        self.write_reg(dsi_host, 0xB5, &[0x51])?;
        self.write_reg(dsi_host, 0xB7, &[0x00, 0x00])?;
        self.write_reg(dsi_host, 0xB8, &[0x01, 0x02, 0x02, 0x02])?;
        self.write_reg(dsi_host, 0xBC, &[0x00, 0x00, 0x00])?;
        self.write_reg(dsi_host, 0xCC, &[0x03, 0x00, 0x00])?;
        self.write_reg(dsi_host, 0xBA, &[0x01])?;

        // Vendor sequence uses a longer pause here in the C reference - keep it.
        delay.delay_ms(200u32);

        // Set orientation (portrait baseline)
        self.set_orientation(dsi_host, NT35510Orientation::Portrait)?;

        // Set column address: 0 .. (WIDTH-1) as big-endian pairs
        let w = super::WIDTH as u16;
        self.write_reg(
            dsi_host,
            CMD_CASET,
            &[0x00, 0x00, ((w - 1) >> 8) as u8, ((w - 1) & 0xFF) as u8],
        )?;

        // Set row address: 0 .. (HEIGHT-1)
        let h = super::HEIGHT as u16;
        self.write_reg(
            dsi_host,
            CMD_RASET,
            &[0x00, 0x00, ((h - 1) >> 8) as u8, ((h - 1) & 0xFF) as u8],
        )?;

        // Sleep out: use conservative delay after this (C reference uses larger delay)
        self.write_cmd(dsi_host, CMD_SLPOUT, None)?;
        delay.delay_ms(120u32); // 120ms to ensure panel exits sleep reliably

        // Set pixel format to RGB888 (confirm with module datasheet; 0x77 used here)
        self.write_cmd(dsi_host, CMD_COLMOD, Some(COLMOD_RGB888))?;

        // CABC settings (as in your original sequence)
        self.write_cmd(dsi_host, CMD_WRDISBV, Some(0x7F))?;
        self.write_cmd(dsi_host, CMD_WRCTRLD, Some(0x2C))?;
        self.write_cmd(dsi_host, CMD_WRCABC, Some(0x02))?;
        self.write_cmd(dsi_host, CMD_WRCABCMB, Some(0xFF))?;

        // Display on
        self.write_cmd(dsi_host, CMD_DISPON, None)?;

        // Memory write (start)
        self.write_cmd(dsi_host, CMD_RAMWR, None)?;

        self.initialized = true;
        defmt::info!("NT35510 initialization complete (Rust)");
        Ok(())
    }

    /// Deinitialize driver (best-effort)
    pub fn deinit(&mut self, dsi_host: &mut DsiHost) -> Result<(), Error> {
        if !self.initialized {
            return Err(Error::NotInitialized);
        }
        // Turn display off
        self.write_cmd(dsi_host, CMD_DISPOFF, None)?;
        self.initialized = false;
        Ok(())
    }

    /// Set display brightness (maps to WRDISBV)
    /// brightness: 0..255 (panel-specific range)
    pub fn set_brightness(&self, dsi_host: &mut DsiHost, brightness: u8) -> Result<(), Error> {
        if !self.initialized {
            return Err(Error::NotInitialized);
        }
        self.write_cmd(dsi_host, CMD_WRDISBV, Some(brightness))
    }

    /// Turn display on
    pub fn display_on(&self, dsi_host: &mut DsiHost) -> Result<(), Error> {
        if !self.initialized {
            return Err(Error::NotInitialized);
        }
        self.write_cmd(dsi_host, CMD_DISPON, None)
    }

    /// Turn display off
    pub fn display_off(&self, dsi_host: &mut DsiHost) -> Result<(), Error> {
        if !self.initialized {
            return Err(Error::NotInitialized);
        }
        self.write_cmd(dsi_host, CMD_DISPOFF, None)
    }

    /// Set MADCTL according to orientation (and keep BGR bit set consistent with panel expected ordering).
    pub fn set_orientation(
        &mut self,
        dsi_host: &mut DsiHost,
        orientation: NT35510Orientation,
    ) -> Result<(), Error> {
        let madctl_val = match orientation {
            NT35510Orientation::Portrait => {
                // baseline portrait. If your panel wants BGR order, add MADCTL_BGR here:
                MADCTR_MODE_PORTRAIT // keep BGR bit off by default; set if panel is BGR
            }
            NT35510Orientation::Landscape => {
                // Swap X/Y (MV) and optionally flip/rotate bits; this mirrors typical MADCTL mapping
                MADCTR_MODE_PORTRAIT | MADCTL_MV
            }
        };

        self.orientation = madctl_val;
        // Write MADCTL. Use Some(value) because MADCTL requires 1 byte param
        self.write_cmd(dsi_host, CMD_MADCTL, Some(madctl_val))?;
        Ok(())
    }

    /// Set the column and row rectangle cursor (X and Y in pixels)
    pub fn set_cursor(
        &self,
        dsi_host: &mut DsiHost,
        x0: u16,
        y0: u16,
        x1: u16,
        y1: u16,
    ) -> Result<(), Error> {
        if !self.initialized {
            return Err(Error::NotInitialized);
        }
        self.write_reg(
            dsi_host,
            CMD_CASET,
            &[
                ((x0 >> 8) & 0xFF) as u8,
                (x0 & 0xFF) as u8,
                ((x1 >> 8) & 0xFF) as u8,
                (x1 & 0xFF) as u8,
            ],
        )?;
        self.write_reg(
            dsi_host,
            CMD_RASET,
            &[
                ((y0 >> 8) & 0xFF) as u8,
                (y0 & 0xFF) as u8,
                ((y1 >> 8) & 0xFF) as u8,
                (y1 & 0xFF) as u8,
            ],
        )?;
        Ok(())
    }

    // -- Low level DSI helpers --

    /// Write DCS command. If `param` is None we perform a zero-parameter short DCS write.
    ///
    /// Note: some DSI host APIs expose a dedicated "short write with no parameter" variant.
    /// If your embedded_display_controller::dsi::DsiWriteCommand offers a DcsShortP0 or DcsShortNoParam
    /// variant, replace the current fallback (short P1 with 0) with that variant for strict DSI compliance.
    fn write_cmd(&self, dsi_host: &mut DsiHost, cmd: u8, param: Option<u8>) -> Result<(), Error> {
        use embedded_display_controller::dsi::{DsiHostCtrlIo, DsiWriteCommand};

        match param {
            Some(p) => dsi_host
                .write(DsiWriteCommand::DcsShortP1 { arg: cmd, data: p })
                .map_err(|_| Error::Dsi),
            None => {
                // Fallback: if the DSI implementation does not have a zero-parameter short write enum,
                // sending short P1 with 0 is commonly accepted. If you have a DcsShortP0 variant,
                // change this to use that for correctness.
                dsi_host
                    .write(DsiWriteCommand::DcsShortP1 { arg: cmd, data: 0 })
                    .map_err(|_| Error::Dsi)
            }
        }
    }

    /// Write a register with arbitrary data. For 0 or 1 byte, we use short writes; for >1 bytes, long write.
    fn write_reg(&self, dsi_host: &mut DsiHost, reg: u8, data: &[u8]) -> Result<(), Error> {
        use embedded_display_controller::dsi::{DsiHostCtrlIo, DsiWriteCommand};

        if data.is_empty() {
            // no-data command
            self.write_cmd(dsi_host, reg, None)
        } else if data.len() == 1 {
            self.write_cmd(dsi_host, reg, Some(data[0]))
        } else {
            // DcsLongWrite expects the command in `arg` and the rest in `data`
            dsi_host
                .write(DsiWriteCommand::DcsLongWrite { arg: reg, data })
                .map_err(|_| Error::Dsi)
        }
    }
}

/// Simple orientation enum to mirror the C header constants.
pub enum NT35510Orientation {
    Portrait,
    Landscape,
}
