> A copy of symphonia-codec-vorbis 0.5.5 for Vox I/O with one change: `VorbisCodebook::read` in `src/codebook.rs` refuses a codebook of more than
> 2^18 values. A few bytes could ask for terabytes, and that ends the program.

# Symphonia Vorbis Codec

[![Docs](https://docs.rs/symphonia-codec-vorbis/badge.svg)](https://docs.rs/symphonia-codec-vorbis)

Vorbis decoder for Project Symphonia.

**Note:** This crate is part of Symphonia. Please use the [`symphonia`](https://crates.io/crates/symphonia) crate instead of this one directly.

## License

Symphonia is provided under the MPL v2.0 license. Please refer to the LICENSE file for more details.

## Contributing

Symphonia is a free and open-source project that welcomes contributions! To get started, please read our [Contribution Guidelines](https://github.com/pdeljanov/Symphonia/tree/master/CONTRIBUTING.md).
