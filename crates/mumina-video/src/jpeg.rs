//! Pure-Rust baseline JPEG (YCbCr 4:2:0) encoder for still pictures such as chat thumbnails.
//! Video never uses it.
//!
//! Uses ITU-T T.81 Annex K standard Huffman & quantization tables and the AAN fast 8x8 DCT.
//! Zero `unsafe` code and zero external C/assembly dependencies.

use std::f32::consts::FRAC_1_SQRT_2;

/// Natural-order (row-major) luminance quantization table from ITU-T T.81 Annex K.1.
const STD_LUMINANCE_QUANT: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

/// Natural-order (row-major) chrominance quantization table from ITU-T T.81 Annex K.1.
const STD_CHROMINANCE_QUANT: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

/// Zig-zag order index -> natural 8x8 index.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// AAN scale factors: a_0 = 1.0, a_k = cos(k * pi / 16) * sqrt(2) for k = 1..7.
const AAN_SCALE: [f32; 8] = [
    1.0,
    1.387_039_9,
    1.306_563,
    1.175_875_5,
    1.0,
    0.785_694_96,
    0.541_196_1,
    0.275_899_38,
];

const STD_DC_LUM_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const STD_DC_LUM_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const STD_DC_CHR_BITS: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
const STD_DC_CHR_VALS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const STD_AC_LUM_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125];
const STD_AC_LUM_VALS: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
    0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5,
    0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

const STD_AC_CHR_BITS: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119];
const STD_AC_CHR_VALS: [u8; 162] = [
    0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71,
    0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0,
    0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
    0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48,
    0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68,
    0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87,
    0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5,
    0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3,
    0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda,
    0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

#[derive(Clone, Copy, Default)]
struct HuffCode {
    code: u16,
    len: u8,
}

fn build_huff_table(bits: &[u8; 16], vals: &[u8]) -> [HuffCode; 256] {
    let mut table = [HuffCode::default(); 256];
    let mut code: u32 = 0;
    let mut val_idx = 0usize;
    for (len_idx, &count) in bits.iter().enumerate() {
        let bit_len = (len_idx + 1) as u8;
        for _ in 0..count {
            let sym = vals[val_idx] as usize;
            table[sym] = HuffCode {
                code: code as u16,
                len: bit_len,
            };
            code += 1;
            val_idx += 1;
        }
        code <<= 1;
    }
    table
}

/// Reusable baseline JPEG encoder with precomputed quantization and Huffman tables.
pub struct JpegEncoder {
    quality: u8,
    lum_q_zz: [u8; 64],
    chr_q_zz: [u8; 64],
    lum_fdtbl: [f32; 64],
    chr_fdtbl: [f32; 64],
    y_dc: [HuffCode; 256],
    y_ac: [HuffCode; 256],
    c_dc: [HuffCode; 256],
    c_ac: [HuffCode; 256],
}

impl JpegEncoder {
    #[must_use]
    pub fn new(quality: u8) -> Self {
        let q = quality.clamp(1, 100);
        let scale: u32 = if q < 50 {
            5000 / u32::from(q)
        } else {
            200 - 2 * u32::from(q)
        };

        let mut lum_q_nat = [0u8; 64];
        let mut chr_q_nat = [0u8; 64];
        for i in 0..64 {
            lum_q_nat[i] =
                ((u32::from(STD_LUMINANCE_QUANT[i]) * scale + 50) / 100).clamp(1, 255) as u8;
            chr_q_nat[i] =
                ((u32::from(STD_CHROMINANCE_QUANT[i]) * scale + 50) / 100).clamp(1, 255) as u8;
        }

        let mut lum_q_zz = [0u8; 64];
        let mut chr_q_zz = [0u8; 64];
        for (zz, &nat) in ZIGZAG.iter().enumerate() {
            lum_q_zz[zz] = lum_q_nat[nat];
            chr_q_zz[zz] = chr_q_nat[nat];
        }

        let mut lum_fdtbl = [0.0f32; 64];
        let mut chr_fdtbl = [0.0f32; 64];
        for (row, &ar) in AAN_SCALE.iter().enumerate() {
            for (col, &ac) in AAN_SCALE.iter().enumerate() {
                let idx = row * 8 + col;
                let aan = 8.0 * ar * ac;
                lum_fdtbl[idx] = 1.0 / (aan * f32::from(lum_q_nat[idx]));
                chr_fdtbl[idx] = 1.0 / (aan * f32::from(chr_q_nat[idx]));
            }
        }

        Self {
            quality: q,
            lum_q_zz,
            chr_q_zz,
            lum_fdtbl,
            chr_fdtbl,
            y_dc: build_huff_table(&STD_DC_LUM_BITS, &STD_DC_LUM_VALS),
            y_ac: build_huff_table(&STD_AC_LUM_BITS, &STD_AC_LUM_VALS),
            c_dc: build_huff_table(&STD_DC_CHR_BITS, &STD_DC_CHR_VALS),
            c_ac: build_huff_table(&STD_AC_CHR_BITS, &STD_AC_CHR_VALS),
        }
    }

    #[must_use]
    pub const fn quality(&self) -> u8 {
        self.quality
    }

    /// Encode an RGB24 buffer (`width * height * 3` bytes) into baseline 4:2:0 JPEG bytes.
    pub fn encode_rgb(&self, rgb: &[u8], width: usize, height: usize, out: &mut Vec<u8>) {
        self.encode_rgb_region(rgb, width, 0, 0, width, height, out);
    }

    /// Encode a rectangular sub-region `(rx, ry, rw, rh)` of an RGB24 image with stride `full_width`.
    #[allow(clippy::too_many_arguments)]
    pub fn encode_rgb_region(
        &self,
        rgb: &[u8],
        full_width: usize,
        rx: usize,
        ry: usize,
        rw: usize,
        rh: usize,
        out: &mut Vec<u8>,
    ) {
        debug_assert!(rw > 0 && rh > 0);
        debug_assert!(rw <= u16::MAX as usize && rh <= u16::MAX as usize);

        out.clear();
        out.reserve((rw * rh / 4).max(1024));

        // SOI
        out.extend_from_slice(&[0xFF, 0xD8]);

        // APP0 (JFIF 1.01)
        out.extend_from_slice(&[
            0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
            0x00, 0x01, 0x00, 0x00,
        ]);

        // DQT (table 0 = lum, table 1 = chrom)
        write_dqt(out, 0, &self.lum_q_zz);
        write_dqt(out, 1, &self.chr_q_zz);

        // SOF0 (Baseline DCT, 4:2:0)
        out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
        out.extend_from_slice(&(rh as u16).to_be_bytes());
        out.extend_from_slice(&(rw as u16).to_be_bytes());
        out.extend_from_slice(&[
            0x03, // 3 components
            0x01, 0x22, 0x00, // Y: 2x2 sampling, QT 0
            0x02, 0x11, 0x01, // Cb: 1x1 sampling, QT 1
            0x03, 0x11, 0x01, // Cr: 1x1 sampling, QT 1
        ]);

        // DHT
        write_dht(out, 0x00, &STD_DC_LUM_BITS, &STD_DC_LUM_VALS);
        write_dht(out, 0x10, &STD_AC_LUM_BITS, &STD_AC_LUM_VALS);
        write_dht(out, 0x01, &STD_DC_CHR_BITS, &STD_DC_CHR_VALS);
        write_dht(out, 0x11, &STD_AC_CHR_BITS, &STD_AC_CHR_VALS);

        // SOS
        out.extend_from_slice(&[
            0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00,
        ]);

        let mut bw = BitWriter::new(out);
        let mut prev_dc_y = 0i32;
        let mut prev_dc_cb = 0i32;
        let mut prev_dc_cr = 0i32;

        let mut y_blocks = [[0.0f32; 64]; 4];
        let mut cb_block = [0.0f32; 64];
        let mut cr_block = [0.0f32; 64];

        let max_x = rw - 1;
        let max_y = rh - 1;
        let row_stride = full_width * 3;

        let mut my = 0;
        while my < rh {
            let mut mx = 0;
            while mx < rw {
                // Fill four 8x8 Y blocks + subsampled 8x8 Cb/Cr blocks (2x2 average).
                for by in 0..8 {
                    let sy0 = (my + by * 2).min(max_y);
                    let sy1 = (my + by * 2 + 1).min(max_y);
                    let row0 = (ry + sy0) * row_stride;
                    let row1 = (ry + sy1) * row_stride;
                    let y_quad_row = (by >= 4) as usize * 2;
                    let local_y0 = (by * 2) & 7;
                    let local_y1 = local_y0 + 1;

                    for bx in 0..8 {
                        let sx0 = (mx + bx * 2).min(max_x);
                        let sx1 = (mx + bx * 2 + 1).min(max_x);
                        let p00 = row0 + (rx + sx0) * 3;
                        let p01 = row0 + (rx + sx1) * 3;
                        let p10 = row1 + (rx + sx0) * 3;
                        let p11 = row1 + (rx + sx1) * 3;

                        let (y00, cb00, cr00) = rgb_to_ycbcr(rgb[p00], rgb[p00 + 1], rgb[p00 + 2]);
                        let (y01, cb01, cr01) = rgb_to_ycbcr(rgb[p01], rgb[p01 + 1], rgb[p01 + 2]);
                        let (y10, cb10, cr10) = rgb_to_ycbcr(rgb[p10], rgb[p10 + 1], rgb[p10 + 2]);
                        let (y11, cb11, cr11) = rgb_to_ycbcr(rgb[p11], rgb[p11 + 1], rgb[p11 + 2]);

                        let b_idx = y_quad_row + usize::from(bx >= 4);
                        let local_x0 = (bx * 2) & 7;
                        let local_x1 = local_x0 + 1;

                        let yb = &mut y_blocks[b_idx];
                        yb[local_y0 * 8 + local_x0] = y00;
                        yb[local_y0 * 8 + local_x1] = y01;
                        yb[local_y1 * 8 + local_x0] = y10;
                        yb[local_y1 * 8 + local_x1] = y11;

                        let c_idx = by * 8 + bx;
                        cb_block[c_idx] = 0.25 * (cb00 + cb01 + cb10 + cb11);
                        cr_block[c_idx] = 0.25 * (cr00 + cr01 + cr10 + cr11);
                    }
                }

                for yb in &mut y_blocks {
                    prev_dc_y = encode_block(
                        yb,
                        &self.lum_fdtbl,
                        prev_dc_y,
                        &self.y_dc,
                        &self.y_ac,
                        &mut bw,
                    );
                }
                prev_dc_cb = encode_block(
                    &mut cb_block,
                    &self.chr_fdtbl,
                    prev_dc_cb,
                    &self.c_dc,
                    &self.c_ac,
                    &mut bw,
                );
                prev_dc_cr = encode_block(
                    &mut cr_block,
                    &self.chr_fdtbl,
                    prev_dc_cr,
                    &self.c_dc,
                    &self.c_ac,
                    &mut bw,
                );

                mx += 16;
            }
            my += 16;
        }

        bw.flush();
        // EOI
        out.extend_from_slice(&[0xFF, 0xD9]);
    }
}

#[inline]
fn rgb_to_ycbcr(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = f32::from(r);
    let gf = f32::from(g);
    let bf = f32::from(b);
    let y = 0.299 * rf + 0.587 * gf + 0.114 * bf - 128.0;
    let cb = -0.168_736 * rf - 0.331_264 * gf + 0.5 * bf;
    let cr = 0.5 * rf - 0.418_688 * gf - 0.081_312 * bf;
    (y, cb, cr)
}

fn write_dqt(out: &mut Vec<u8>, id: u8, table_zz: &[u8; 64]) {
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, id]);
    out.extend_from_slice(table_zz);
}

fn write_dht(out: &mut Vec<u8>, class_id: u8, bits: &[u8; 16], vals: &[u8]) {
    let len = (2 + 1 + 16 + vals.len()) as u16;
    out.extend_from_slice(&[0xFF, 0xC4]);
    out.extend_from_slice(&len.to_be_bytes());
    out.push(class_id);
    out.extend_from_slice(bits);
    out.extend_from_slice(vals);
}

struct BitWriter<'a> {
    out: &'a mut Vec<u8>,
    bit_buf: u32,
    bit_count: u8,
}

impl<'a> BitWriter<'a> {
    fn new(out: &'a mut Vec<u8>) -> Self {
        Self {
            out,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    #[inline]
    fn write_bits(&mut self, bits: u16, count: u8) {
        self.bit_buf = (self.bit_buf << count) | u32::from(bits);
        self.bit_count += count;
        while self.bit_count >= 8 {
            self.bit_count -= 8;
            let byte = ((self.bit_buf >> self.bit_count) & 0xFF) as u8;
            self.out.push(byte);
            if byte == 0xFF {
                self.out.push(0x00);
            }
        }
    }

    fn flush(&mut self) {
        if self.bit_count > 0 {
            let pad = 8 - self.bit_count;
            let mask = (1u16 << pad) - 1;
            self.write_bits(mask, pad);
        }
    }
}

#[inline]
fn category_and_bits(val: i32) -> (u8, u16) {
    if val == 0 {
        return (0, 0);
    }
    let abs_val = val.unsigned_abs();
    let cat = (32 - abs_val.leading_zeros()) as u8;
    let bits = if val > 0 {
        val as u16
    } else {
        ((1i32 << cat) - 1 + val) as u16
    };
    (cat, bits)
}

/// In-place 8x8 AAN fast forward DCT (row pass + column pass).
fn fdct_aan(d: &mut [f32; 64]) {
    const C1: f32 = 0.382_683_43; // cos(3*pi/8)
    const C2: f32 = 0.541_196_1; // sqrt(2)*cos(3*pi/8)
    const C3: f32 = FRAC_1_SQRT_2; // cos(pi/4)
    const C4: f32 = 1.306_563; // sqrt(2)*cos(pi/8)

    // Pass 1: rows
    for row in 0..8 {
        let i = row * 8;
        let tmp0 = d[i] + d[i + 7];
        let tmp7 = d[i] - d[i + 7];
        let tmp1 = d[i + 1] + d[i + 6];
        let tmp6 = d[i + 1] - d[i + 6];
        let tmp2 = d[i + 2] + d[i + 5];
        let tmp5 = d[i + 2] - d[i + 5];
        let tmp3 = d[i + 3] + d[i + 4];
        let tmp4 = d[i + 3] - d[i + 4];

        let tmp10 = tmp0 + tmp3;
        let tmp13 = tmp0 - tmp3;
        let tmp11 = tmp1 + tmp2;
        let tmp12 = tmp1 - tmp2;

        d[i] = tmp10 + tmp11;
        d[i + 4] = tmp10 - tmp11;

        let z1 = (tmp12 + tmp13) * C3;
        d[i + 2] = tmp13 + z1;
        d[i + 6] = tmp13 - z1;

        let tmp10 = tmp4 + tmp5;
        let tmp11 = tmp5 + tmp6;
        let tmp12 = tmp6 + tmp7;

        let z5 = (tmp10 - tmp12) * C1;
        let z2 = C2 * tmp10 + z5;
        let z4 = C4 * tmp12 + z5;
        let z3 = tmp11 * C3;

        let z11 = tmp7 + z3;
        let z13 = tmp7 - z3;

        d[i + 5] = z13 + z2;
        d[i + 3] = z13 - z2;
        d[i + 1] = z11 + z4;
        d[i + 7] = z11 - z4;
    }

    // Pass 2: columns
    for col in 0..8 {
        let tmp0 = d[col] + d[56 + col];
        let tmp7 = d[col] - d[56 + col];
        let tmp1 = d[8 + col] + d[48 + col];
        let tmp6 = d[8 + col] - d[48 + col];
        let tmp2 = d[16 + col] + d[40 + col];
        let tmp5 = d[16 + col] - d[40 + col];
        let tmp3 = d[24 + col] + d[32 + col];
        let tmp4 = d[24 + col] - d[32 + col];

        let tmp10 = tmp0 + tmp3;
        let tmp13 = tmp0 - tmp3;
        let tmp11 = tmp1 + tmp2;
        let tmp12 = tmp1 - tmp2;

        d[col] = tmp10 + tmp11;
        d[32 + col] = tmp10 - tmp11;

        let z1 = (tmp12 + tmp13) * C3;
        d[16 + col] = tmp13 + z1;
        d[48 + col] = tmp13 - z1;

        let tmp10 = tmp4 + tmp5;
        let tmp11 = tmp5 + tmp6;
        let tmp12 = tmp6 + tmp7;

        let z5 = (tmp10 - tmp12) * C1;
        let z2 = C2 * tmp10 + z5;
        let z4 = C4 * tmp12 + z5;
        let z3 = tmp11 * C3;

        let z11 = tmp7 + z3;
        let z13 = tmp7 - z3;

        d[40 + col] = z13 + z2;
        d[24 + col] = z13 - z2;
        d[8 + col] = z11 + z4;
        d[56 + col] = z11 - z4;
    }
}

fn encode_block(
    block: &mut [f32; 64],
    fdtbl: &[f32; 64],
    prev_dc: i32,
    dc_huff: &[HuffCode; 256],
    ac_huff: &[HuffCode; 256],
    bw: &mut BitWriter<'_>,
) -> i32 {
    fdct_aan(block);

    let mut zz = [0i32; 64];
    for (i, &nat) in ZIGZAG.iter().enumerate() {
        zz[i] = (block[nat] * fdtbl[nat]).round() as i32;
    }

    // DC coefficient
    let dc = zz[0];
    let diff = dc - prev_dc;
    let (dc_cat, dc_bits) = category_and_bits(diff);
    let h = dc_huff[dc_cat as usize];
    bw.write_bits(h.code, h.len);
    if dc_cat > 0 {
        bw.write_bits(dc_bits, dc_cat);
    }

    // Find last non-zero AC coefficient
    let mut end_pos = 63usize;
    while end_pos > 0 && zz[end_pos] == 0 {
        end_pos -= 1;
    }

    if end_pos == 0 {
        let eob = ac_huff[0x00];
        bw.write_bits(eob.code, eob.len);
        return dc;
    }

    let mut i = 1usize;
    while i <= end_pos {
        let mut zero_run = 0u8;
        while zz[i] == 0 && i <= end_pos {
            zero_run += 1;
            i += 1;
        }
        while zero_run >= 16 {
            let zrl = ac_huff[0xF0];
            bw.write_bits(zrl.code, zrl.len);
            zero_run -= 16;
        }
        let (ac_cat, ac_bits) = category_and_bits(zz[i]);
        let sym = ((zero_run << 4) | ac_cat) as usize;
        let hc = ac_huff[sym];
        bw.write_bits(hc.code, hc.len);
        bw.write_bits(ac_bits, ac_cat);
        i += 1;
    }

    if end_pos != 63 {
        let eob = ac_huff[0x00];
        bw.write_bits(eob.code, eob.len);
    }

    dc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_gradient_rgb(w: usize, h: usize) -> Vec<u8> {
        let mut buf = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) * 3;
                buf[idx] = ((x * 255) / w.max(1)) as u8;
                buf[idx + 1] = ((y * 255) / h.max(1)) as u8;
                buf[idx + 2] = (((x + y) * 127) / (w + h).max(1)) as u8;
            }
        }
        buf
    }

    #[test]
    fn encodes_valid_jpeg_markers_and_quality_scales_size() {
        let rgb = synthetic_gradient_rgb(160, 90);
        let low = JpegEncoder::new(40);
        let high = JpegEncoder::new(90);

        let mut low_out = Vec::new();
        let mut high_out = Vec::new();
        low.encode_rgb(&rgb, 160, 90, &mut low_out);
        high.encode_rgb(&rgb, 160, 90, &mut high_out);

        assert_eq!(&low_out[..2], &[0xFF, 0xD8]);
        assert_eq!(&low_out[low_out.len() - 2..], &[0xFF, 0xD9]);
        assert_eq!(&high_out[..2], &[0xFF, 0xD8]);
        assert_eq!(&high_out[high_out.len() - 2..], &[0xFF, 0xD9]);
        assert!(
            high_out.len() > low_out.len(),
            "higher quality ({}) should produce larger JPEG than lower quality ({})",
            high_out.len(),
            low_out.len()
        );
    }

    #[test]
    fn encodes_non_multiple_of_16_dimensions_and_subregions() {
        let rgb = synthetic_gradient_rgb(137, 83);
        let enc = JpegEncoder::new(75);
        let mut full = Vec::new();
        enc.encode_rgb(&rgb, 137, 83, &mut full);
        assert_eq!(&full[..2], &[0xFF, 0xD8]);
        assert_eq!(&full[full.len() - 2..], &[0xFF, 0xD9]);

        let mut tile = Vec::new();
        enc.encode_rgb_region(&rgb, 137, 64, 16, 64, 64, &mut tile);
        assert_eq!(&tile[..2], &[0xFF, 0xD8]);
        assert_eq!(&tile[tile.len() - 2..], &[0xFF, 0xD9]);
        assert!(tile.len() < full.len());
    }

    #[test]
    fn jpeg_decodes_accurately_with_ffmpeg_when_installed() {
        use std::io::Write;
        use std::process::{Command, Stdio};

        let Ok(mut child) = Command::new("ffmpeg")
            .args([
                "-v", "error", "-f", "mjpeg", "-i", "pipe:0", "-f", "rawvideo", "-pix_fmt",
                "rgb24", "pipe:1",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        else {
            return;
        };

        let w = 160usize;
        let h = 96usize;
        let rgb = synthetic_gradient_rgb(w, h);
        let enc = JpegEncoder::new(85);
        let mut jpg = Vec::new();
        enc.encode_rgb(&rgb, w, h, &mut jpg);

        {
            let mut stdin = child.stdin.take().expect("stdin");
            stdin.write_all(&jpg).expect("write jpeg to ffmpeg");
        }
        let output = child.wait_with_output().expect("wait ffmpeg");
        assert!(
            output.status.success(),
            "ffmpeg rejected JPEG: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.stderr.is_empty(),
            "ffmpeg emitted warnings: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.stdout.len(), w * h * 3);

        // Verify average per-channel reconstruction error is tiny (< 5 / 255).
        let total_err: u64 = rgb
            .iter()
            .zip(output.stdout.iter())
            .map(|(&a, &b)| u64::from(a.abs_diff(b)))
            .sum();
        let mean_err = total_err as f64 / rgb.len() as f64;
        assert!(
            mean_err < 5.0,
            "decoded JPEG mean pixel error too high: {mean_err:.2}"
        );
    }
}
