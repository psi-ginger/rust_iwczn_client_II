//! Operator-only frame dump (`GOONZU_FRAME_DUMP`) — the evidence seam for a
//! live run.
//!
//! The client has no screenshot path (a Win32 capture can miss a
//! GDI-presented backbuffer entirely), so the backbuffer itself is written
//! out as a 24-bit BMP: the exact pixels the Step 7.1 decoders produced,
//! which is what a "did the real KR assets render?" question is really about.
//!
//! Everything here is inert unless [`ENV_FRAME_DUMP`] is set, so the five
//! mandatory gates and every unit test are unaffected — no gate sets it, and
//! [`maybe_dump`] returns before touching the environment's cached path when
//! it is absent. Failures are swallowed: a dump must never break rendering.

use std::path::PathBuf;
use std::sync::OnceLock;

use super::framebuffer::Framebuffer;

/// Operator env var: the BMP path to overwrite with rendered frames.
pub const ENV_FRAME_DUMP: &str = "GOONZU_FRAME_DUMP";

/// Frames between overwrites. The file always holds a recent frame, so a run
/// that ends early still leaves evidence behind (frame 1 dumps unconditionally
/// for the same reason).
const DUMP_EVERY_FRAMES: u64 = 30;

/// Resolved once: the first frame a process renders decides whether dumping is
/// on, and later frames reuse that answer.
fn target() -> Option<PathBuf> {
    static TARGET: OnceLock<Option<PathBuf>> = OnceLock::new();
    TARGET
        .get_or_init(|| {
            std::env::var_os(ENV_FRAME_DUMP)
                .map(PathBuf::from)
                .filter(|path| !path.as_os_str().is_empty())
        })
        .clone()
}

/// Whether `frame` is a dump frame: frame 1 (so an early exit still leaves an
/// artifact) and then every `DUMP_EVERY_FRAMES` frames. Frame 0 never
/// renders — the counter is bumped before the draw — so it is excluded.
#[must_use]
pub fn should_dump(frame: u64) -> bool {
    frame > 0 && (frame == 1 || frame.is_multiple_of(DUMP_EVERY_FRAMES))
}

/// Writes `fb` to [`ENV_FRAME_DUMP`] on frame 1 and every `DUMP_EVERY_FRAMES`
/// frames thereafter. No-op when the variable is unset.
/// Best effort by contract: an unwritable path is ignored rather than
/// surfaced, because this runs inside the render loop.
pub fn maybe_dump(frame: u64, fb: &Framebuffer) {
    if !should_dump(frame) {
        return;
    }
    let Some(path) = target() else {
        return;
    };
    let _ = std::fs::write(path, encode_bmp(fb));
}

/// Encodes `fb` as an uncompressed 24-bit bottom-up BMP (`BITMAPINFOHEADER`),
/// padded to 4-byte rows — no image crate, so the encoder stays dependency
/// free and the bytes are assertable in a unit test.
#[must_use]
pub fn encode_bmp(fb: &Framebuffer) -> Vec<u8> {
    let width = fb.width as i32;
    let height = fb.height as i32;
    let stride = (fb.width * 3).div_ceil(4) * 4;
    let image_len = stride * fb.height;
    let file_len = 54 + image_len;

    let mut out = Vec::with_capacity(file_len);
    // BITMAPFILEHEADER (14 bytes).
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_len as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER (40 bytes).
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes()); // positive = bottom-up
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&24u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(image_len as u32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes()); // ppm x
    out.extend_from_slice(&0i32.to_le_bytes()); // ppm y
    out.extend_from_slice(&0u32.to_le_bytes()); // colours used
    out.extend_from_slice(&0u32.to_le_bytes()); // colours important

    for y in (0..fb.height).rev() {
        let row_start = out.len();
        for x in 0..fb.width {
            let (r, g, b) = rgb565_to_888(fb.pixels[y * fb.width + x]);
            out.extend_from_slice(&[b, g, r]);
        }
        out.resize(row_start + stride, 0);
    }
    out
}

/// `RGB16` 5-6-5 to 8-8-8, expanding each channel by replicating its high
/// bits (the inverse of `palette::rgb_to_565`'s `TSpr.cpp:185-187` pack).
fn rgb565_to_888(color: u16) -> (u8, u8, u8) {
    let r = ((color >> 11) & 0x1F) as u8;
    let g = ((color >> 5) & 0x3F) as u8;
    let b = (color & 0x1F) as u8;
    (
        (r << 3) | (r >> 2),
        (g << 2) | (g >> 4),
        (b << 3) | (b >> 2),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_bmp_writes_a_well_formed_header_and_padded_bottom_up_rows() {
        // 3 pixels wide -> 9 bytes of colour, padded to a 12-byte stride.
        let mut fb = Framebuffer::new(3, 2).expect("small framebuffer allocates");
        fb.pixels = vec![0xF800, 0x07E0, 0x001F, 0x0000, 0xFFFF, 0x5678];

        let bmp = encode_bmp(&fb);
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(
            u32::from_le_bytes(bmp[2..6].try_into().unwrap()),
            54 + 12 * 2,
            "file length covers both padded rows"
        );
        assert_eq!(i32::from_le_bytes(bmp[18..22].try_into().unwrap()), 3);
        assert_eq!(i32::from_le_bytes(bmp[22..26].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(bmp[28..30].try_into().unwrap()), 24);

        // Bottom-up: the first stored row is the framebuffer's last row
        // (black, white, 0x5678 -> RGB (82, 207, 198) -> BGR 198, 207, 82).
        assert_eq!(
            &bmp[54..63],
            &[0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 198, 207, 82]
        );
        assert_eq!(&bmp[63..66], &[0, 0, 0], "row padding is zero-filled");
        // Second stored row is the framebuffer's first row: red, green, blue.
        assert_eq!(
            &bmp[66..75],
            &[0x00, 0x00, 0xFF, 0x00, 0xFF, 0x00, 0xFF, 0x00, 0x00]
        );
        assert_eq!(
            &bmp[75..78],
            &[0, 0, 0],
            "both rows pad to a 12-byte stride"
        );
    }

    #[test]
    fn rgb565_channels_expand_by_replication() {
        assert_eq!(rgb565_to_888(0xFFFF), (255, 255, 255));
        assert_eq!(rgb565_to_888(0x0000), (0, 0, 0));
        assert_eq!(rgb565_to_888(0xF800), (255, 0, 0));
        assert_eq!(rgb565_to_888(0x07E0), (0, 255, 0));
        assert_eq!(rgb565_to_888(0x001F), (0, 0, 255));
        // Mid-scale: 5-bit 16 -> (16 << 3) | (16 >> 2) = 132.
        assert_eq!(rgb565_to_888(16 << 11), (132, 0, 0));
    }

    #[test]
    fn only_frame_one_and_every_thirtieth_frame_is_a_dump_frame() {
        assert!(should_dump(1), "frame 1 always leaves an artifact");
        assert!(should_dump(30));
        assert!(should_dump(60));
        assert!(!should_dump(0), "frame 0 never renders");
        assert!(!should_dump(2));
        assert!(!should_dump(31));
    }
}
