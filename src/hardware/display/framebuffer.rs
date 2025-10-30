//! A display driver that writes to a framebuffer.
use embedded_graphics::{
    Pixel,
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::Rgb888,
    prelude::RgbColor as _,
};

use super::{HEIGHT, WIDTH};

/// A display driver that writes to the framebuffer.
pub struct Framebuffer {
    framebuffer: *mut u32,
    size: Size,
}

impl Framebuffer {
    /// Creates a new display driver.
    ///
    /// # Safety
    ///
    /// The caller must ensure that the framebuffer pointer is valid and points to a
    /// memory region of at least `WIDTH * HEIGHT` `u32`s.
    pub unsafe fn new(framebuffer: *mut u32) -> Self {
        Self {
            framebuffer,
            size: Size::new(WIDTH as u32, HEIGHT as u32),
        }
    }
}

impl OriginDimensions for Framebuffer {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Framebuffer {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(coord, color) in pixels.into_iter() {
            // Check if the pixel is within the framebuffer bounds.
            if coord.x >= 0
                && coord.y >= 0
                && (coord.x as u32) < self.size.width
                && (coord.y as u32) < self.size.height
            {
                let x = coord.x as u32;
                let y = coord.y as u32;
                let index = (y * self.size.width + x) as usize;
                let r = color.r();
                let g = color.g();
                let b = color.b();
                let argb = (0xFF << 24) | (r as u32) << 16 | (g as u32) << 8 | (b as u32);

                // # Safety
                //
                // The `new` function ensures that the framebuffer is valid.
                // The bounds check above ensures that we don't write out of bounds.
                unsafe {
                    self.framebuffer.add(index).write_volatile(argb);
                }
            }
        }

        Ok(())
    }
}
