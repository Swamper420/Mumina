//! Checks that a picture drawn by OpenGL is the one it was meant to be. For imports that some
//! drivers only claim to do.

use glow::HasContext;

use super::{Gl, OutputTexture};

/// Fields across and down the picture whose mean colours are compared.
const FIELDS: usize = 4;

/// Scaling and rounding change a mean colour far less than this.
const TOLERANCE: u32 = 16;

/// Compare `drawn` with tightly packed BGRA pixels of the same picture at another size.
pub fn same_picture(
    gl: &Gl,
    drawn: &OutputTexture,
    bgra: &[u8],
    (width, height): (u32, u32),
) -> Result<(), String> {
    let (w, h) = drawn.size();
    let mut rgba = vec![0; w as usize * h as usize * 4];
    drawn.bind(gl);
    // SAFETY: `rgba` holds the whole target, and nothing sets other pack parameters.
    unsafe {
        let into = glow::PixelPackData::Slice(Some(&mut rgba));
        let (w, h) = (w.cast_signed(), h.cast_signed());
        gl.read_pixels(0, 0, w, h, glow::RGBA, glow::UNSIGNED_BYTE, into);
    }
    gl.check("reading a picture back")?;
    let expected = fields(bgra, (width, height)).ok_or("the copy has another size")?;
    let found = fields(&rgba, (w, h)).ok_or("the drawing has another size")?;
    for ([b, g, r], got) in expected.into_iter().zip(found) {
        if [r, g, b]
            .into_iter()
            .zip(got)
            .any(|(want, got)| want.abs_diff(got) > TOLERANCE)
        {
            return Err("the driver draws another picture".into());
        }
    }
    Ok(())
}

/// Mean of the first three channels in each field.
fn fields(pixels: &[u8], (w, h): (u32, u32)) -> Option<Vec<[u32; 3]>> {
    let (w, h) = (w as usize, h as usize);
    if w < FIELDS || h < FIELDS || pixels.len() != w * h * 4 {
        return None;
    }
    let mut sums = vec![[0u64; 4]; FIELDS * FIELDS];
    for (y, row) in pixels.chunks_exact(w * 4).enumerate() {
        for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            let sum = &mut sums[y * FIELDS / h * FIELDS + x * FIELDS / w];
            for (sum, &v) in sum.iter_mut().zip(&pixel[..3]) {
                *sum += u64::from(v);
            }
            sum[3] += 1;
        }
    }
    Some(
        sums.into_iter()
            .map(|[a, b, c, n]| [a, b, c].map(|v| (v / n) as u32))
            .collect(),
    )
}
