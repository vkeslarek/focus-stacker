# Glossary

The only list of acronyms, short names and library words that identifiers may use. The
`names` guard of `crates/code-rules` reads the three tables below, and the whole words of
ordinary English come from `crates/code-rules/vocabulary.txt`. A new acronym is added here, with
its expansion, in the commit that first uses it.

## Allowed acronyms

| Acronym | Stands for |
| --- | --- |
| RAW, CR3 | camera raw file; Canon's RAW format (the test set) |
| TIFF, IFD | Tagged Image File Format; its image file directory |
| PNG, JPEG, JPG, SVG | image formats (`jpg` is also the file extension) |
| EXIF | capture metadata |
| ICC, TRC, XYZ | colour profile; its tone reproduction curve; the CIE XYZ space |
| RGB, RGBA, BGRA, SRGB, HSLA | channel orders and colour spaces |
| BT709 | ITU-R BT.709 transfer curve |
| SIFT | scale-invariant feature transform |
| RANSAC | random sample consensus |
| KNN | k nearest neighbours |
| ECC | enhanced correlation coefficient |
| FFT | fast Fourier transform |
| FGS | fast global smoother |
| DMAP, PMAX | depth-map fusion; pyramid-maximum fusion |
| DOF | degrees of freedom |
| RMSE, MSE, PSNR, ZNCC | error and similarity measures |
| LCG | linear congruential generator |
| FFI | foreign function interface |
| FNV | Fowler-Noll-Vo, the hash of the output fingerprints |
| API, CLI, UI, GPUI | interfaces; the UI framework |
| CPU, GPU | processors |
| OS, IO, UTF, XDG | platform terms |
| LOCALAPPDATA, USERPROFILE | Windows environment variables: the per-user data folder and the user's home folder |
| RSS, KB | resident set size; kilobytes (memory tests) |

## Allowed short names

| Short name | Reason |
| --- | --- |
| `x`, `y` | coordinates |
| `id` | identifier |
| `cx` | gpui's context parameter |

## Library names used as words

| Word | Library |
| --- | --- |
| `libraw` | LibRaw, the RAW decoder |
| `libvips`, `vips` | libvips, the image library |
| `opencv` | OpenCV |
| `mat` | OpenCV's `Mat`, its matrix type |
| `rayon` | the data-parallel library |
| `glib` | GLib, the C object library under libvips |

## Rust terms used as words

| Word | Meaning |
| --- | --- |
| `impl`, `impls` | the `impl` keyword and its blocks |
| `cfg` | the `cfg` attribute |
| `proc` | the `proc-macro` manifest key |
| `doc`, `docs` | the `doc` attribute and doc comments |

## Domain words

| Word | Reason |
| --- | --- |
| `auto` | the name of the alignment mode that fits several models and keeps the simplest; it is the mode's name in the docs and in the screens, so it stays whole |
