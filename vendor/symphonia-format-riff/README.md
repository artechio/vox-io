> A copy of symphonia-format-riff 0.5.5 for Vox I/O with one change: the texts of an INFO list (`src/wave/chunks.rs`) are read with
> `read_boxed_slice_exact`, which makes room as the bytes arrive (see symphonia-core).

# Symphonia RIFF (AIFF, AVI, WAVE) Demuxer

[![Docs](https://docs.rs/symphonia-format-riff/badge.svg)](https://docs.rs/symphonia-format-riff)

AIFF/AVI/WAVE demuxer for Project Symphonia.

**Note:** This crate is part of Symphonia. Please use the [`symphonia`](https://crates.io/crates/symphonia) crate instead of this one directly.

## Support

This crate supports demuxing media containers based off the Resource Interchange File Format (RIFF). Specific format support may be enabled or disabled using feature flags. However, by default, all formats are enabled.

| Format | Feature Flag | Default |
|--------|--------------|---------|
| AIFF   | `aiff`       | Yes     |
| WAVE   | `wav`        | Yes     |

## License

Symphonia is provided under the MPL v2.0 license. Please refer to the LICENSE file for more details.

## Contributing

Symphonia is a free and open-source project that welcomes contributions! To get started, please read our [Contribution Guidelines](https://github.com/pdeljanov/Symphonia/tree/master/CONTRIBUTING.md).
