> A copy of symphonia-core 0.5.5 for Vox I/O with one change: `read_boxed_slice_exact` in `src/io/mod.rs` makes room as the bytes
> arrive, not for the whole length that a file claims. Too large a request ends the program.

# Symphonia Core

[![Docs](https://docs.rs/symphonia-core/badge.svg)](https://docs.rs/symphonia-core)

Core structs, traits, helpers, and more for Project Symphonia.

**Note:** This crate should only be used if developing Project Symphonia decoders and demuxers. For other use cases please use the [`symphonia`](https://crates.io/crates/symphonia) crate.

## License

Symphonia is provided under the MPL v2.0 license. Please refer to the LICENSE file for more details.

## Contributing

Symphonia is a free and open-source project that welcomes contributions! To get started, please read our [Contribution Guidelines](https://github.com/pdeljanov/Symphonia/tree/master/CONTRIBUTING.md).
