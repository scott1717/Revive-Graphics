# Embedded typefaces

Both files are unmodified. The desktop check verifies [SHA-256 hashes](SHA256SUMS).

- [DejaVu Sans Mono 2.37](https://github.com/dejavu-fonts/dejavu-fonts/releases/tag/version_2_37), from the TTF distribution. See [license](DejaVu-LICENSE.txt). The chart sets advances and baselines explicitly.
- [Bravura 1.482](https://github.com/steinbergmedia/bravura/tree/37b194378b710cc40e406ab6c4b07608bb9548ae/redist), under the [SIL Open Font License](Bravura-LICENSE.txt). For [SMuFL noteheads](https://smufl.formats.music/latest/tables/noteheads.html) U+E0A4 and U+E0A3, use [Bravura.json](https://github.com/steinbergmedia/bravura/blob/37b194378b710cc40e406ab6c4b07608bb9548ae/redist/Bravura.json) anchors `stemUpSE [1.18, 0.168]` and `stemDownNW [0, -0.168]`. Multiply by the eight-unit staff space and invert y. The 32-unit em spans four spaces.
