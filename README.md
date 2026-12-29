# radial-variance

Version 0.1.0

OpenCV-style radial variance image hashing in Rust using 180 projection angles.

| Reference | Median time saved | Speedup range | Rust faster | Exact matches |
| --- | ---: | ---: | ---: | ---: |
| OpenCV 5.1.0 IPP AVX2 | **85.35%** | 5.70×–15.62× | 5/5 | 5/5 |

Each case counts equally in the median. [See per-input timings and resource use](#performance).

## Usage

Add the library to a Rust project with Cargo.

```sh
cargo add --git https://github.com/3esmit/rust-radial-variance.git --branch main radial-variance
```

```rust
use radial_variance::Rgb;

let rgb = vec![127; 64 * 64 * 3];
let image = Rgb { width: 64, height: 64, pixels: &rgb };
let signature = radial_variance::hash(&image).unwrap();
```

Pass one decoded `Rgb` image with each dimension between 1 and 1024 pixels. Supply exactly `width * height * 3` bytes of packed RGB8 in row-major order, with orientation already applied.

The `Vec<String>` contains one 80-digit hexadecimal string. Decode the 40 coefficient bytes and compare them using OpenCV’s radial variance correlation score. Higher scores indicate closer matches.

The algorithm smooths grayscale pixels with a Gaussian filter at sigma 1, measures variance along each projection and scales 40 cosine coefficients to the byte range.

The Gaussian filter stores at most seven intermediate rows. Projection offsets use one reusable 2 KiB array per call. The implementation selects AVX2 at runtime on supported x86-64 processors and uses portable Rust elsewhere.

## Release builds

The [release workflow](.github/workflows/release.yml) builds and tests this package with Rust 1.90.0 on Linux and macOS (x86-64 and ARM64) and Windows (x86-64 MSVC). Pull requests and manual runs produce one archive per target in GitHub Actions.

Every target uses the same generated `Cargo.lock` for a given run. Each archive contains the source tree and lockfile in `source/`, the library and its Rust dependencies in `lib/`, and the compiler details in `rustc.txt`. Prebuilt `.rlib` files require the matching target and Rust toolchain. To rebuild from source, run `cargo build --release --locked --all-features` in `source/`.

Pushing a new tag matching the package version (for example, `v1.2.3` for version `1.2.3`) creates a draft GitHub release with all five archives and `SHA256SUMS` after all builds pass. Review the draft before publishing.

## Performance

Times are medians per call. Time saved is the difference between the reference and Rust times divided by the reference time. Speedup is the reference time divided by the Rust time. Values above 1× favor Rust.

### `hash` vs. OpenCV 5.1.0 IPP AVX2

| Input | Time vs. reference | Speedup | Rust (µs) | Reference (µs) |
| --- | ---: | ---: | ---: | ---: |
| 64×64 noise | **85.29% less** | 6.80× | 28.071 | 190.844 |
| 512×512 noise | **88.03% less** | 8.35× | 469.284 | 3,920.246 |
| 512×512 pattern | **85.35% less** | 6.83× | 461.645 | 3,151.227 |
| 640×480 noise | **93.60% less** | 15.62× | 496.467 | 7,755.778 |
| 1024×1024 noise | **82.45% less** | 5.70× | 1,598.175 | 9,105.254 |

<details>
<summary>hash — latency, throughput, CPU, memory, allocations and I/O</summary>

Each row uses 51 warm Rust calls and 21 reference calls. CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations.

| Input | Rust p95 µs | Ref p95 µs | Rust calls/s |
| --- | ---: | ---: | ---: |
| 64×64 noise | 194.0 | 2331.3 | 35,624 |
| 512×512 noise | 842.1 | 6917.7 | 2130.9 |
| 512×512 pattern | 796.1 | 6252.3 | 2166.2 |
| 640×480 noise | 679.4 | 13,326 | 2014.2 |
| 1024×1024 noise | 2391.6 | 22,765 | 625.7 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 35.84 | 867.3 | 2.21 | 40.45 | 1.48 | 7.20 |
| 512×512 noise | 504.8 | 4125.8 | 3.27 | 42.69 | 2.54 | 8.47 |
| 512×512 pattern | 517.5 | 3810.8 | 3.27 | 42.70 | 2.54 | 8.47 |
| 640×480 noise | 662.0 | 7733.3 | 3.44 | 43.09 | 2.71 | 8.52 |
| 1024×1024 noise | 1470.6 | 11,179 | 6.27 | 48.70 | 5.54 | 12.23 |

Each heap column is in bytes. The allocation counts separate new allocations and reallocations. Growth sums requests plus positive resize increments. Output is live heap held by the returned value.

| Input | Input B | First peak | Warm peak | Alloc / realloc | Growth | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 12,288 | 5,132 | 5,132 | 5 / 0 | 5,236 | 104 |
| 512×512 noise | 786,432 | 270,348 | 270,348 | 5 / 0 | 270,452 | 104 |
| 512×512 pattern | 786,432 | 270,348 | 270,348 | 5 / 0 | 270,452 | 104 |
| 640×480 noise | 921,600 | 317,452 | 317,452 | 5 / 0 | 317,556 | 104 |
| 1024×1024 noise | 3,145,728 | 1,064,972 | 1,064,972 | 5 / 0 | 1,065,076 | 104 |

The first call includes lazy initialization. The last two columns count minor page faults and involuntary context switches across the CPU batch. The rate uses the supplied input bytes.

| Input | First µs | MiB/s | User µs | System µs | CPU use | Batch calls | Faults | Switches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 502.7 | 417.5 | 35.84 | 0 | 100.00% | 1781 | 0 | 0 |
| 512×512 noise | 990.2 | 1598.2 | 504.8 | 0 | 100.01% | 106 | 0 | 0 |
| 512×512 pattern | 1517.1 | 1624.6 | 516.7 | 0.843 | 100.01% | 108 | 0 | 0 |
| 640×480 noise | 1201.0 | 1770.3 | 655.3 | 6.72 | 100.00% | 100 | 0 | 0 |
| 1024×1024 noise | 2689.9 | 1877.1 | 1470.6 | 0 | 100.01% | 31 | 0 | 0 |

Initial RSS includes the input. Private memory and the mapped stack are end-of-batch values. Retained bytes count live heap after dropping the first result, including any lazy tables.

| Input | Initial RSS MiB | End RSS MiB | Private MiB | Mapped stack KiB | Retained B |
| --- | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 1.75 | 2.21 | 1.43 | 132 | 0 |
| 512×512 noise | 2.68 | 3.27 | 2.49 | 132 | 0 |
| 512×512 pattern | 2.62 | 3.27 | 2.49 | 132 | 0 |
| 640×480 noise | 2.74 | 3.44 | 2.66 | 132 | 0 |
| 1024×1024 noise | 4.86 | 6.27 | 5.50 | 132 | 0 |

Disk traffic, block I/O operations and scheduling counters below cover the full CPU batch. Swap is measured at the end.

| Input | Read B | Write B | Blocks in / out | Major faults | Voluntary switches | Swap KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 512×512 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 512×512 pattern | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 640×480 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 1024×1024 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |

</details>

<details>
<summary>Additional comparison with OpenCV 4.14.0 IPP AVX2 on the same inputs</summary>

Each row uses 21 warm calls. Match compares the complete output against the selected reference.

| Input | Median µs | p95 µs | CPU µs | Peak RSS MiB | Match |
| --- | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 166.4 | 255.0 | 232.8 | 42.89 | yes |
| 512×512 noise | 1311.6 | 2169.4 | 1455.4 | 44.95 | yes |
| 512×512 pattern | 1758.7 | 2820.4 | 1811.7 | 44.94 | yes |
| 640×480 noise | 1682.7 | 2917.7 | 1891.6 | 45.28 | yes |
| 1024×1024 noise | 3763.0 | 4573.6 | 3894.9 | 51.04 | yes |

</details>

<details>
<summary>Measurement method</summary>

Tests used Rust 1.90.0 in release mode on Linux x86-64 with an Intel Xeon Platinum 8370C. Each process used one logical CPU. Different inputs could run concurrently.

Noise uses NumPy 2.3.5 with a fresh default_rng(51979) for each RGB size. The pattern combines gradients, XOR and products of pixel coordinates. RGB to BGR conversion occurs before the OpenCV timer. Rust returns hexadecimal strings. The reference timing excludes conversion to hexadecimal.

The Rust timer covers the public call on in-memory input after five warm-ups. It excludes startup, input loading, result checks and destruction. The CPU batch includes result destruction. Calls/s is the reciprocal of the median. The p95 column uses nearest rank.

A separate Rust executable measures live heap bytes above the pre-call baseline. Input, stack space and allocator overhead are excluded. All 11 warm allocation checks agreed. Exact agreement applies to the inputs and reference profiles shown.

</details>

## Implementation notes

Rust computes the cosine coefficients side by side while preserving the order of all 180 additions per frequency. It follows the reference’s reflection about the vertical center coordinate on both axes, including rectangular inputs. Using separate horizontal and vertical centers can change the signature.

### Lossless index storage

An index can store each 80-digit hexadecimal value as 40 bytes, halving the payload. Keep the original byte order and restore leading zeros when formatting the string.

## Development

Run `cargo test --all-features` with Rust 1.90 or later.

## References

- <https://github.com/opencv/opencv_contrib/tree/4.x/modules/img_hash/src>

## Origin and license

This Rust implementation is licensed under [AGPL-3.0-or-later](https://github.com/3esmit/rust-radial-variance/blob/main/LICENSE).
