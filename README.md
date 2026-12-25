# perceptual-radial-variance

OpenCV-style radial variance image hashing in Rust using 180 projection angles.

## Usage

Add the library to a Rust project with Cargo.

```sh
cargo add --git https://github.com/3esmit/perceptual-radial-variance.git perceptual-radial-variance
```

```rust
use perceptual_radial_variance::Rgb;

let rgb = vec![127; 64 * 64 * 3];
let image = Rgb { width: 64, height: 64, pixels: &rgb };
let signature = perceptual_radial_variance::hash(&image).unwrap();
```

Pass one decoded `Rgb` image with each dimension between 1 and 1024 pixels. Supply exactly `width * height * 3` bytes of packed RGB8 in row-major order, with orientation already applied.

The `Vec<String>` contains one 80-digit hexadecimal string. Decode the 40 coefficient bytes and compare them using OpenCV’s radial variance correlation score. Higher scores indicate closer matches.

The algorithm smooths grayscale pixels with a Gaussian filter at sigma 1, measures variance along each projection and scales 40 cosine coefficients to the byte range.

## Development

Run `cargo test --all-features` with Rust 1.90 or later. This library can be built and used independently of PhotoPrism.

## References

- <https://github.com/opencv/opencv_contrib/tree/4.x/modules/img_hash/src>

## Origin and license

Extracted from the Rust similarity implementation in `3esmit/photoprism` at `cf2593cf24a7f5633393ce2afda87690086749eb`. See [AGPL-3.0-or-later](LICENSE).
