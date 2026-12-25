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

fn blurred(image: &Rgb<'_>) -> Vec<u8> {
    let (w, h) = (image.width, image.height);
    let edge = [1, 2, 3].map(|i| reflect(i, w));
    let mut row = vec![0u16; w + 6];
    let mut tmp = vec![0u16; w * h];
    for (rgb, dst) in image
        .pixels
        .chunks_exact(3 * w)
        .zip(tmp.chunks_exact_mut(w))
    {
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
    let mut out = vec![0; w * h];
    for (y, dst) in out.chunks_exact_mut(w).enumerate() {
        let [a, b, c, d, e, f, g] = std::array::from_fn(|i| {
            let start = reflect((y + i) as isize - 3, h) * w;
            &tmp[start..start + w]
        });
        for x in 0..w {
            let sum = a[x] as u32
                + g[x] as u32
                + 14 * (b[x] as u32 + f[x] as u32)
                + 62 * (c[x] as u32 + e[x] as u32)
                + 102 * d[x] as u32;
            dst[x] = ((sum + 32768) >> 16) as u8;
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

static COSINES: LazyLock<[[f64; ANGLES]; SIZE]> = LazyLock::new(|| {
    std::array::from_fn(|k| {
        std::array::from_fn(|i| {
            let phase = PI * (2 * i + 1) as f64 * k as f64 / (2 * ANGLES) as f64;
            phase.cos()
        })
    })
});

fn features(image: &Rgb<'_>) -> [f64; ANGLES] {
    let pixels = blurred(image);
    let (w, h) = (image.width as i32, image.height as i32);
    let (cx, cy) = (w / 2, h / 2);
    let mut lines = [Line::default(); ANGLES];
    let mut sample = |angle: usize, x: i32, y: i32| {
        if (0..w).contains(&x) && (0..h).contains(&y) {
            lines[angle].add(pixels[(y * w + x) as usize]);
        }
    };
    // Accumulate moments directly instead of materializing each projection.
    for k in (0..=45).chain(135..ANGLES) {
        let slope = (k as f32 * PI as f32 / ANGLES as f32).tan();
        for x in 0..w.max(h) {
            let y = slope * (x - cx) as f32;
            let dy = (y + if y >= 0.0 { 0.5 } else { -0.5 }).floor() as i32;
            sample(k, x, cy + dy);
            if k < 45 {
                sample(90 - k, cx + dy, x);
            } else if k > 135 {
                // The reflected projection uses cy for both coordinates,
                // including on rectangular frames.
                sample(270 - k, cy - dy, 2 * cy - x);
            }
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
    for (k, coefficient) in coefficients.iter_mut().enumerate() {
        let mut sum = 0.0;
        for (value, weight) in values.iter().zip(&COSINES[k]) {
            sum += value * weight;
        }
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
