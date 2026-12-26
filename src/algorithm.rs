//! RadialVarianceHash with OpenCV's default sigma (1) and 180 angles.
//! Follows opencv_contrib/modules/img_hash/src/radial_variance_hash.cpp.
use crate::Rgb;
use perceptual_core::pixels::hex;
use std::sync::LazyLock;

const ANGLES: usize = 180;
const SIZE: usize = 40;

// BORDER_REFLECT_101 mirrors without repeating either endpoint.
fn reflect(i: isize, len: usize) -> usize {
    if len == 1 {
        return 0;
    }
    let period = 2 * (len - 1);
    let k = i.unsigned_abs() % period;
    k.min(period - k)
}

#[multiversion::multiversion(targets("x86_64+avx2"))]
fn blurred(image: &Rgb) -> Vec<u8> {
    let (w, h) = (image.width, image.height);
    let edge = [1, 2, 3].map(|i| reflect(i, w));
    let mut row = vec![0u16; w + 6];
    // The vertical pass needs at most seven horizontal rows. Produce
    // each once and reuse its slot after it leaves the vertical window.
    let mut tmp = vec![0u16; w * h.min(7)];
    let mut out = vec![0; w * h];
    let mut next_row = 0;
    for (y, output) in out.chunks_exact_mut(w).enumerate() {
        while next_row < (y + 4).min(h) {
            let rgb = &image.pixels[3 * w * next_row..][..3 * w];
            let dst = &mut tmp[(next_row % 7) * w..][..w];
            next_row += 1;
            for (gray, p) in row[3..].iter_mut().zip(rgb.chunks_exact(3)) {
                let [r, g, b] = [p[0], p[1], p[2]].map(u32::from);
                *gray = ((9798 * r + 19235 * g + 3735 * b + 16384) >> 15) as u16;
            }
            for (i, x) in edge.into_iter().enumerate() {
                row[2 - i] = row[3 + x];
                row[w + 3 + i] = row[w + 2 - x];
            }
            // The symmetric kernel sums to 256, so all eight fractional bits fit in u16.
            for (out, p) in dst.iter_mut().zip(row.windows(7)) {
                *out = p[0] + p[6] + 14 * (p[1] + p[5]) + 62 * (p[2] + p[4]) + 102 * p[3];
            }
        }

        let [a, b, c, d, e, f, g] = std::array::from_fn(|i| {
            let start = reflect((y + i) as isize - 3, h) % 7 * w;
            &tmp[start..start + w]
        });
        for x in 0..w {
            let sum = a[x] as u32
                + g[x] as u32
                + 14 * (b[x] as u32 + f[x] as u32)
                + 62 * (c[x] as u32 + e[x] as u32)
                + 102 * d[x] as u32;
            output[x] = ((sum + 32768) >> 16) as u8;
        }
    }
    out
}

#[derive(Default, Copy, Clone)]
struct Line {
    count: u32,
    sum: u32,
    squares: u32,
}

impl Line {
    fn add(&mut self, value: u8) {
        let v = value as u32;
        self.count += 1;
        self.sum += v;
        self.squares += v * v;
    }

    fn variance(self) -> f64 {
        let n = self.count as f64 + 0.00001;
        let sum = self.sum as f64;
        self.squares as f64 / n - sum * sum / (n * n)
    }
}

// OpenCV uses this truncated value for both projection and DCT.
#[allow(clippy::approx_constant)]
const PI: f64 = 3.14159;

static COSINES: LazyLock<[[f64; SIZE]; ANGLES]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        std::array::from_fn(|k| {
            let phase = PI * (2 * i + 1) as f64 * k as f64 / (2 * ANGLES) as f64;
            phase.cos()
        })
    })
});

// At this exponent adjacent f32 values differ by one. Every possible
// displacement is an integer between -1024 and 1024 after floor, so the
// addition is exact. The low 16 bits hold the signed displacement without
// a saturating float-to-int conversion in the vectorized loop.
#[inline(always)]
fn displacement(y: f32) -> i16 {
    const BIAS: f32 = (3 << 22) as f32;
    let offset = (y + if y >= 0.0 { 0.5 } else { -0.5 }).floor();
    (offset + BIAS).to_bits() as i16
}

#[multiversion::multiversion(targets("x86_64+avx2"))]
fn features(image: &Rgb) -> [f64; ANGLES] {
    let pixels = blurred(image);
    let (w, h) = (image.width, image.height);
    let (cx, cy) = ((w / 2) as i32, (h / 2) as i32);
    let mut lines = [Line::default(); ANGLES];
    // Compute just one angle at a time. The reflected projection uses
    // max(width, height) samples even for a rectangular frame.
    let mut shifts = [0i16; 1024];
    let shifts = &mut shifts[..w.max(h)];
    for k in (0..=45).chain(135..ANGLES) {
        let slope = (k as f32 * PI as f32 / ANGLES as f32).tan();
        for (x, dy) in shifts.iter_mut().enumerate() {
            *dy = displacement(slope * (x as i32 - cx) as f32);
        }
        let mut line = Line::default();
        for (x, &dy) in shifts[..w].iter().enumerate() {
            let y = (cy + i32::from(dy)) as usize;
            if y < h {
                line.add(pixels[y * w + x]);
            }
        }
        lines[k] = line;
        if k < 45 {
            let mut line = Line::default();
            for (y, &dy) in shifts[..h].iter().enumerate() {
                let x = (cx + i32::from(dy)) as usize;
                if x < w {
                    line.add(pixels[y * w + x]);
                }
            }
            lines[90 - k] = line;
        } else if k > 135 {
            // OpenCV reflects around cy in both axes, even for non-square
            // frames. An even height skips index 0 and may include index h.
            let mut line = Line::default();
            for (i, &dy) in shifts.iter().enumerate() {
                let x = (cy - i32::from(dy)) as usize;
                let y = (2 * cy - i as i32) as usize;
                if x < w && y < h {
                    line.add(pixels[y * w + x]);
                }
            }
            lines[270 - k] = line;
        }
    }
    let values = lines.map(Line::variance);
    let sum = values.iter().sum::<f64>();
    let squares = values.iter().map(|v| v * v).sum::<f64>();
    let n = ANGLES as f64;
    let deviation = (squares / n - sum * sum / (n * n)).sqrt();
    if deviation > 0.0 {
        values.map(|v| (v - sum / n) / deviation)
    } else {
        [0.0; ANGLES]
    }
}

/// Return the first 40 normalized cosine coefficients as a single hex digest.
pub fn hash(image: &Rgb<'_>) -> Vec<String> {
    let values = features(image);
    let mut coefficients = [0.0; SIZE];
    let (mut low, mut high) = (0.0_f64, 0.0_f64);
    // Adjacent lanes represent different frequencies. Each accumulator
    // still sees all 180 terms in the original order.
    for (value, weights) in values.iter().zip(COSINES.iter()) {
        for (sum, weight) in coefficients.iter_mut().zip(weights) {
            *sum += value * weight;
        }
    }
    for (k, coefficient) in coefficients.iter_mut().enumerate() {
        let mut sum = *coefficient;
        if k != 0 {
            sum *= std::f64::consts::SQRT_2;
        }
        *coefficient = sum / (ANGLES as f64).sqrt();
        low = low.min(*coefficient);
        high = high.max(*coefficient);
    }
    let bytes = if high > low {
        coefficients.map(|v| (255.0 * (v - low) / (high - low)) as u8)
    } else {
        [0; SIZE]
    };
    vec![hex(&bytes)]
}

#[test]
fn reflects_across_both_edges_on_narrow_frames() {
    let pixels = [31, 68, 105, 142, 179, 216].map(|v| [v; 3]);
    let mut image = Rgb {
        width: 2,
        height: 3,
        pixels: pixels.as_flattened(),
    };
    assert_eq!(blurred(&image), [102, 102, 123, 124, 145, 145]);
    image.width = 3;
    image.height = 2;
    assert_eq!(blurred(&image), [112, 123, 133, 114, 124, 135]);
}

#[test]
fn matches_opencv_radial_variance() {
    for (width, height, expected) in [
        (
            17,
            23,
            "7ea0227500ac4dc79871e71aff779db6728a8489758dbf5761565352a477818e64636c849e8a7d6e",
        ),
        (
            32,
            24,
            "6dff14bf00a1b0877f5999426734696c7e2fa04e8c546d826c675f646052615873547b58776d6872",
        ),
        (
            1,
            27,
            "84900062ffb81946e0c8373ec6cc4d3cb0cd653e98c57a4b87b4865d80a4896b7f988a777f8b8783",
        ),
    ] {
        let pixels: Vec<u8> = (0..width * height * 3)
            .map(|i| (37 * i + 13) as u8)
            .collect();
        assert_eq!(
            hash(&Rgb {
                width,
                height,
                pixels: &pixels
            }),
            [expected]
        );
    }
    assert_eq!(
        hash(&Rgb {
            width: 1,
            height: 1,
            pixels: &[0; 3]
        }),
        ["00".repeat(SIZE)]
    );
}

#[test]
fn rolling_rows_match_a_direct_gaussian_at_the_borders() {
    const WEIGHTS: [u32; 7] = [1, 14, 62, 102, 62, 14, 1];
    for width in [1, 2, 3, 4, 7, 15, 16, 17, 33] {
        for height in 1..=16 {
            let pixels: Vec<u8> = (0..width * height * 3)
                .map(|i| (i * 37 + 97) as u8)
                .collect();
            let actual = blurred(&Rgb {
                width,
                height,
                pixels: &pixels,
            });
            for (i, &value) in actual.iter().enumerate() {
                let mut total = 0;
                for (dy, wy) in WEIGHTS.iter().enumerate() {
                    let y = reflect((i / width + dy) as isize - 3, height);
                    for (dx, wx) in WEIGHTS.iter().enumerate() {
                        let x = reflect((i % width + dx) as isize - 3, width);
                        let p = &pixels[3 * (y * width + x)..];
                        let gray =
                            (9798 * p[0] as u32 + 19235 * p[1] as u32 + 3735 * p[2] as u32 + 16384)
                                >> 15;
                        total += wy * wx * gray;
                    }
                }
                assert_eq!(value, ((total + 32768) >> 16) as u8);
            }
        }
    }
}

#[test]
fn displacement_matches_scalar_projection_for_the_full_input_range() {
    for k in (0..=45).chain(135..ANGLES) {
        let slope = (k as f32 * PI as f32 / ANGLES as f32).tan();
        // The index is in 0..max(width, height) and cx is in 0..=512.
        for dx in -512..1024 {
            let y = slope * dx as f32;
            let expected = (y + if y >= 0.0 { 0.5 } else { -0.5 }).floor() as i32;
            assert_eq!(i32::from(displacement(y)), expected);
        }
    }
}
