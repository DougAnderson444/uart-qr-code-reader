use qrcodegen_no_heap::QrCode;
use qrcodegen_no_heap::QrCodeEcc;
use qrcodegen_no_heap::Version;

/// Draws a simple "Hello, world!" QR Code into the supplied L8 (1 byte per pixel) buffer.
/// The buffer must be width * height long (row-major), where width/height are QVGA dimensions.
pub fn draw_qr_into_buffer(text: &str, target: &mut [u8], width: usize, height: usize) {
    // Short text to encode and ECC level.
    // let text: &str = "Hello, world!";
    let errcorlvl: QrCodeEcc = QrCodeEcc::Low;

    // Static temporary buffers for qrcodegen_no_heap to avoid stack/heap allocation.
    // Version::MAX.buffer_len() is used as a compile-time constant in the original crate.
    // These are safe to keep static because qrcodegen_no_heap only writes to them.
    static mut OUTBUFFER: [u8; Version::MAX.buffer_len()] = [0u8; Version::MAX.buffer_len()];
    static mut TEMPBUFFER: [u8; Version::MAX.buffer_len()] = [0u8; Version::MAX.buffer_len()];

    // Obtain mutable slices to pass into the encoder. This is unsafe only because we're
    // reading static mut; ensure no other code mutates these concurrently.
    let (outbuf_slice, tempbuf_slice) = unsafe { (&mut OUTBUFFER[..], &mut TEMPBUFFER[..]) };

    // Encode QR code (no heap). On success, `qr` has references into outbuf_slice.
    let qr = match QrCode::encode_text(
        text,
        tempbuf_slice,
        outbuf_slice,
        errcorlvl,
        Version::MIN,
        Version::MAX,
        None,
        true,
    ) {
        Ok(q) => q,
        Err(_) => {
            // In embedded, you might want to indicate error by clearing buffer or setting a pattern.
            clear_buffer_white(target);
            return;
        }
    };

    // Prepare the target image: L8 format, 0 = black, 255 = white.
    // Fill with white background first.
    for px in target.iter_mut() {
        *px = 255u8;
    }

    // Compute scale so the QR fits comfortably within the target image, centered.
    let qr_size = qr.size() as usize; // modules per side
    if qr_size == 0 {
        return;
    }
    let scale = core::cmp::min(width / qr_size, height / qr_size).max(1);
    let total_qr_px_w = qr_size * scale;
    let total_qr_px_h = qr_size * scale;
    if total_qr_px_w > width || total_qr_px_h > height {
        // Shouldn't happen with the scale calc above, but guard anyway.
        clear_buffer_white(target);
        return;
    }
    let offset_x = (width - total_qr_px_w) / 2;
    let offset_y = (height - total_qr_px_h) / 2;

    // Paint black squares for each QR module that's set.
    for my in 0..qr_size {
        for mx in 0..qr_size {
            if qr.get_module(mx as i32, my as i32) {
                // top-left pixel of the module area
                let start_x = offset_x + mx * scale;
                let start_y = offset_y + my * scale;

                // Fill a scale x scale block with black (0)
                for py in 0..scale {
                    let row = start_y + py;
                    let row_start = row * width + start_x;
                    // Use slice assignment/loop for each px
                    for px in 0..scale {
                        target[row_start + px] = 0u8;
                    }
                }
            }
        }
    }
}

/// Clears the supplied buffer to white (255).
fn clear_buffer_white(target: &mut [u8]) {
    for px in target.iter_mut() {
        *px = 255u8;
    }
}

// Note: If you prefer to force a particular mask (as in the desktop example),
// call QrCode::encode_text with Some(Mask::new(n)) instead of None above.
// Example:
// let qr = QrCode::encode_text(text, tempbuf_slice, outbuf_slice,
//     errcorlvl, Version::MIN, Version::MAX, Some(Mask::new(3)), true).unwrap();
