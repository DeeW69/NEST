//! NEST icon, generated procedurally: an outer square frame holding a solid
//! module in its lower-right corner ("a container on the desktop").
//! Pure geometry, so it stays crisp at 16×16 and needs no binary asset.

use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

const FRAME: u32 = 0xFF_E6_E6_E6; // ARGB light grey
const MODULE: u32 = 0xFF_2F_8F_FF; // ARGB accent blue

/// ARGB pixel at (x, y) of a `size`×`size` icon.
pub fn pixel(x: u32, y: u32, size: u32) -> u32 {
    let unit = (size / 16).max(1); // 1 px at 16, 2 px at 32
    let stroke = 2 * unit;
    let inside = x < size && y < size;
    let on_frame = inside && (x < stroke || y < stroke || x >= size - stroke || y >= size - stroke);
    if on_frame {
        return FRAME;
    }
    // Module: square in the lower-right, separated from the frame by a 1-unit gap.
    let start = size / 2;
    let end = size - stroke - unit;
    if (start..end).contains(&x) && (start..end).contains(&y) {
        return MODULE;
    }
    0 // transparent
}

/// Create an `HICON` of the given size. The caller owns it (DestroyIcon).
pub fn create_icon(size: i32) -> windows::core::Result<HICON> {
    let size_u = size.max(16) as u32;
    let pixels: Vec<u32> = (0..size_u * size_u)
        .map(|i| pixel(i % size_u, i / size_u, size_u))
        .collect();
    let mask = vec![0u8; (size_u.div_ceil(16) * 2 * size_u) as usize];
    unsafe {
        let color = CreateBitmap(
            size_u as i32,
            size_u as i32,
            1,
            32,
            Some(pixels.as_ptr().cast()),
        );
        let mask_bmp = CreateBitmap(
            size_u as i32,
            size_u as i32,
            1,
            1,
            Some(mask.as_ptr().cast()),
        );
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(color);
        let _ = DeleteObject(mask_bmp);
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_16_has_frame_module_and_gap() {
        assert_eq!(pixel(0, 0, 16), FRAME);
        assert_eq!(pixel(15, 15, 16), FRAME);
        assert_eq!(pixel(4, 4, 16), 0, "centre-left is empty");
        assert_eq!(pixel(10, 10, 16), MODULE);
        assert_eq!(pixel(13, 13, 16), 0, "gap between module and frame");
    }

    #[test]
    fn icon_scales_to_32() {
        assert_eq!(pixel(3, 3, 32), FRAME);
        assert_eq!(pixel(20, 20, 32), MODULE);
    }
}
