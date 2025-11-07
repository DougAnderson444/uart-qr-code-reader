//! A display driver that writes to a framebuffer.
use embedded_graphics::{
    Pixel,
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::Rgb888,
    prelude::RgbColor as _,
};

use crate::hardware::display::Display;

impl<'a> OriginDimensions for Display<'a> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<'a> DrawTarget for Display<'a> {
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
                let framebuffer = &raw mut super::FRAMEBUFFER as *mut u32;
                unsafe {
                    framebuffer.add(index).write_volatile(argb);
                }
            }
        }

        Ok(())
    }

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> {
        defmt::info!(
            "Clearing framebuffer to color: R={}, G={}, B={}",
            color.r(),
            color.g(),
            color.b()
        );
        // self.fill_rect((0, 0), (WIDTH, HEIGHT), 0xFF000000);
        self.fill_rect(
            (0, 0),
            (self.size.width as usize, self.size.height as usize),
            (0xFF << 24)
                | ((color.r() as u32) << 16)
                | ((color.g() as u32) << 8)
                | (color.b() as u32),
        );
        Ok(())
    }
}
