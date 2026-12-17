//! Windows executable icon extraction.
//!
//! Pulls the large icon resource out of a `.exe`, converts it to straight
//! RGBA rows with GDI and encodes the result as a base64 PNG data URI that the
//! frontend can drop straight into an `<img src>`. Everything here is
//! best-effort: a missing file, a resource-less binary or a monochrome icon
//! returns `None` and the caller renders a vector badge instead.

use base64::Engine;
use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

/// Hard ceiling on extracted icon edge length. The shell never returns more
/// than 256 px for a single icon, but a hand-crafted resource could claim
/// anything and we allocate `w * h * 4` bytes from it.
const MAX_ICON_EDGE: i32 = 512;

/// Returns a `data:image/png;base64,...` URI for the icon embedded in `path`.
pub fn executable_icon_data_uri(path: &str) -> Option<String> {
    let (width, height, rgba) = extract_rgba(path)?;
    let png = encode_png(width, height, &rgba);
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    Some(format!("data:image/png;base64,{encoded}"))
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value).encode_wide().chain(Some(0)).collect()
}

fn extract_rgba(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    if path.trim().is_empty() {
        return None;
    }
    let wide_path = wide(path);

    let mut large: HICON = ptr::null_mut();
    let mut small: HICON = ptr::null_mut();
    let extracted = unsafe {
        ExtractIconExW(
            wide_path.as_ptr(),
            0,
            &mut large as *mut HICON,
            &mut small as *mut HICON,
            1,
        )
    };
    if extracted == 0 {
        return None;
    }

    let hicon = if !large.is_null() { large } else { small };
    if hicon.is_null() {
        destroy_pair(large, small);
        return None;
    }

    let result = unsafe { icon_to_rgba(hicon) };
    destroy_pair(large, small);
    result
}

fn destroy_pair(large: HICON, small: HICON) {
    unsafe {
        if !large.is_null() {
            DestroyIcon(large);
        }
        if !small.is_null() && small != large {
            DestroyIcon(small);
        }
    }
}

unsafe fn icon_to_rgba(hicon: HICON) -> Option<(u32, u32, Vec<u8>)> {
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(hicon, &mut info) == 0 {
        return None;
    }

    let release = |bitmaps: &ICONINFO| {
        if !bitmaps.hbmColor.is_null() {
            DeleteObject(bitmaps.hbmColor);
        }
        if !bitmaps.hbmMask.is_null() {
            DeleteObject(bitmaps.hbmMask);
        }
    };

    if info.hbmColor.is_null() {
        // 1-bit icons carry only a mask; there is no colour bitmap to sample.
        release(&info);
        return None;
    }

    let mut bitmap: BITMAP = std::mem::zeroed();
    let copied = GetObjectW(
        info.hbmColor,
        std::mem::size_of::<BITMAP>() as i32,
        &mut bitmap as *mut BITMAP as *mut c_void,
    );
    if copied == 0 {
        release(&info);
        return None;
    }

    let width = bitmap.bmWidth;
    let height = bitmap.bmHeight;
    if width <= 0 || height <= 0 || width > MAX_ICON_EDGE || height > MAX_ICON_EDGE {
        release(&info);
        return None;
    }

    let dc = CreateCompatibleDC(ptr::null_mut());
    if dc.is_null() {
        release(&info);
        return None;
    }

    let mut header: BITMAPINFO = std::mem::zeroed();
    header.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        // Negative height asks GDI for top-down rows, matching PNG scan order.
        biHeight: -height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };

    let pixel_count = (width as usize) * (height as usize);
    let mut bgra = vec![0u8; pixel_count * 4];
    let lines = GetDIBits(
        dc,
        info.hbmColor,
        0,
        height as u32,
        bgra.as_mut_ptr() as *mut c_void,
        &mut header as *mut BITMAPINFO,
        DIB_RGB_COLORS,
    );
    DeleteDC(dc);
    release(&info);

    if lines == 0 {
        return None;
    }

    let mut rgba = vec![0u8; pixel_count * 4];
    let mut any_alpha = false;
    for index in 0..pixel_count {
        let offset = index * 4;
        rgba[offset] = bgra[offset + 2];
        rgba[offset + 1] = bgra[offset + 1];
        rgba[offset + 2] = bgra[offset];
        let alpha = bgra[offset + 3];
        rgba[offset + 3] = alpha;
        any_alpha |= alpha != 0;
    }

    // Pre-Vista icons store no alpha channel at all; treat the colour bitmap
    // as fully opaque rather than rendering an invisible image.
    if !any_alpha {
        for pixel in rgba.chunks_exact_mut(4) {
            pixel[3] = 0xFF;
        }
    }

    Some((width as u32, height as u32, rgba))
}

/// Minimal PNG writer: signature, IHDR, one zlib stream of stored (uncompressed)
/// deflate blocks, IEND. Stored blocks keep the encoder dependency-free and the
/// output is still a spec-valid PNG that every browser decodes.
fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for row in 0..height as usize {
        raw.push(0); // filter type: None
        let start = row * stride;
        raw.extend_from_slice(&rgba[start..start + stride]);
    }

    let mut png = Vec::with_capacity(raw.len() + 128);
    png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit, RGBA, deflate, no filter, no interlace
    write_chunk(&mut png, b"IHDR", &ihdr);

    write_chunk(&mut png, b"IDAT", &zlib_stored(&raw));
    write_chunk(&mut png, b"IEND", &[]);
    png
}

fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 1024 + 16);
    out.extend_from_slice(&[0x78, 0x01]);

    let mut offset = 0usize;
    loop {
        let chunk = (data.len() - offset).min(0xFFFF);
        let last = offset + chunk == data.len();
        out.push(if last { 1 } else { 0 });
        let length = chunk as u16;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(&(!length).to_le_bytes());
        out.extend_from_slice(&data[offset..offset + chunk]);
        offset += chunk;
        if last {
            break;
        }
    }

    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let mut body = Vec::with_capacity(payload.len() + 4);
    body.extend_from_slice(kind);
    body.extend_from_slice(payload);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut low: u32 = 1;
    let mut high: u32 = 0;
    for &byte in data {
        low = (low + byte as u32) % 65_521;
        high = (high + low) % 65_521;
    }
    (high << 16) | low
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_roundtrip_has_valid_chunks() {
        let rgba = vec![0x40u8, 0x80, 0xC0, 0xFF].repeat(4);
        let png = encode_png(2, 2, &rgba);
        assert_eq!(&png[1..4], b"PNG");
        // Signature + IHDR(25) + IDAT + IEND(12)
        assert!(png.len() > 45);
        assert_eq!(&png[12..16], b"IHDR");
    }

    #[test]
    fn zlib_stream_ends_with_adler() {
        let data = b"wincore";
        let stream = zlib_stored(data);
        let tail = &stream[stream.len() - 4..];
        assert_eq!(
            u32::from_be_bytes([tail[0], tail[1], tail[2], tail[3]]),
            adler32(data)
        );
    }

    #[test]
    fn system_binary_yields_icon() {
        // Every Windows install has notepad-ish shell binaries; explorer.exe is
        // guaranteed. Skip silently on non-Windows-dev boxes where it is absent.
        let candidate = std::env::var("SystemRoot")
            .map(|root| format!("{root}\\explorer.exe"))
            .unwrap_or_default();
        if !std::path::Path::new(&candidate).is_file() {
            return;
        }
        let uri = executable_icon_data_uri(&candidate).expect("icon for explorer.exe");
        assert!(uri.starts_with("data:image/png;base64,"));
    }
}
