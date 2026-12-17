use std::fs;
use std::path::Path;

use crate::config::{ConfigBundle, ThemePalette};
use crate::ui::osd_logic::{bar_fraction, osd_layout};
use crate::ui::osd_render::{OsdBitmap, OsdFrame, OsdRenderer};

const EVIDENCE_DPI: f32 = 192.0;

fn render(
    bundle: &ConfigBundle,
    palette: &ThemePalette,
    (label, value_text, value): (&str, &str, u8),
    dpi: f32,
) -> OsdBitmap {
    let renderer = OsdRenderer::new(&bundle.theme, bundle.app.osd.clone()).unwrap();
    let fraction = bar_fraction(value, 0, 100);
    renderer.render(&OsdFrame { label, value_text, fraction, dpi, palette }).unwrap()
}

fn alpha_of(px: u32) -> u8 {
    (px >> 24) as u8
}

#[test]
fn osd_bitmap_has_transparent_corner_and_opaque_card() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let bmp = render(&bundle, &bundle.theme.dark, ("Dell U2720Q", "62%", 62), 96.0);
    assert_eq!((bmp.width, bmp.height), (232, 72));
    let px = bmp.pixels();
    assert_eq!(alpha_of(px[0]), 0, "rounded corner pixel stays transparent");
    let mid = (36 * bmp.width + 116) as usize;
    assert!(alpha_of(px[mid]) > 200, "card interior is nearly opaque");
}

#[test]
fn osd_bar_fill_scales_with_value() {
    let bundle = ConfigBundle::load_embedded().unwrap();
    let lay = osd_layout(&bundle.app.osd);
    let y = lay.bar.center_y() as i32;
    let count_fill = |value: u8| {
        let bmp = render(&bundle, &bundle.theme.dark, ("A", "x", value), 96.0);
        let row = &bmp.pixels()[(y * bmp.width) as usize..((y + 1) * bmp.width) as usize];
        let accent = bundle.theme.dark.slider_fill.to_u8_tuple();
        row.iter()
            .filter(|p| {
                let (b, g, r) = ((**p & 0xFF) as i32, ((**p >> 8) & 0xFF) as i32, ((**p >> 16) & 0xFF) as i32);
                (r - i32::from(accent.0)).abs() < 12 && (g - i32::from(accent.1)).abs() < 12 && (b - i32::from(accent.2)).abs() < 12
            })
            .count()
    };
    let (low, high) = (count_fill(20), count_fill(80));
    assert!(high > low * 2, "80% fill ({high}px) must be far wider than 20% ({low}px)");
}

// OSD_EVIDENCE_DIR ayarlıysa gerçek D2D çıktısını PNG olarak yazar / Writes real D2D output as PNG when requested
#[test]
fn write_osd_evidence_when_requested() {
    let Ok(dir) = std::env::var("OSD_EVIDENCE_DIR") else { return };
    let bundle = ConfigBundle::load_embedded().unwrap();
    let cases = [
        ("q12-osd-dark.png", &bundle.theme.dark, ("DELL U2720Q", "62%", 62u8), [24u8, 24, 28]),
        ("q12-osd-light.png", &bundle.theme.light, ("DELL U2720Q", "62%", 62u8), [200, 205, 215]),
        ("q12-osd-all-tr-dark.png", &bundle.theme.dark, (bundle.locales.tr.flyout.all_displays.as_str(), "100%", 100u8), [24, 24, 28]),
        ("q12-osd-long-light.png", &bundle.theme.light, ("Generic PnP Monitor With A Very Long Display Name", "5%", 5u8), [200, 205, 215]),
    ];
    for (file, palette, content, backdrop) in cases {
        let bmp = render(&bundle, palette, content, EVIDENCE_DPI);
        write_png_over_backdrop(&Path::new(&dir).join(file), &bmp, backdrop);
    }
}

fn write_png_over_backdrop(path: &Path, bmp: &OsdBitmap, bg: [u8; 3]) {
    let (w, h) = (bmp.width as usize, bmp.height as usize);
    let pad = 24usize;
    let (ow, oh) = (w + pad * 2, h + pad * 2);
    let mut rgb = vec![0u8; ow * oh * 3];
    for px in rgb.chunks_mut(3) {
        px.copy_from_slice(&bg);
    }
    for y in 0..h {
        for x in 0..w {
            let p = bmp.pixels()[y * w + x];
            let a = u32::from((p >> 24) as u8);
            let src = [(p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF];
            let o = ((y + pad) * ow + x + pad) * 3;
            for c in 0..3 {
                // Ön-çarpılmış kaynak: out = src + dst * (1 - a)
                let out = src[c] + u32::from(rgb[o + c]) * (255 - a) / 255;
                rgb[o + c] = out.min(255) as u8;
            }
        }
    }
    fs::write(path, encode_png(ow as u32, oh as u32, &rgb)).unwrap();
}

pub(super) fn encode_png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    for row in rgb.chunks(w as usize * 3) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65535).peekable();
    while let Some(block) = blocks.next() {
        z.push(u8::from(blocks.peek().is_none()));
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    for (kind, data) in [(b"IHDR", ihdr), (b"IDAT", z), (b"IEND", Vec::new())] {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(&data);
        png.extend_from_slice(&body);
        png.extend_from_slice(&crc32(&body).to_be_bytes());
    }
    png
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
