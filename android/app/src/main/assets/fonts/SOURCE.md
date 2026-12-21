# Fonts

`Inter-Regular.ttf`, `Inter-Medium.ttf`, `Inter-SemiBold.ttf` and `Inter-Bold.ttf` are Inter 4.1 by
The Inter Project Authors, from https://github.com/rsms/inter/releases/tag/v4.1 (`Inter-4.1.zip`,
SHA-256 `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`, files from
`extras/ttf/`). Licence: SIL Open Font License 1.1, in `Inter-OFL.txt`.

The per-language interface fonts are subsets, made with fontTools `pyftsubset`
(`--layout-features=* --name-IDs=* --name-languages=* --name-legacy
--notdef-outline --recommended-glyphs --hinting`) over the characters in the
matching `crates/core/src/i18n/<language>.rs` messages and
`crates/core/src/i18n/brush_names/<tag>.json`, plus printable ASCII, Latin-1,
general/CJK punctuation, fullwidth forms and the CJK language autonyms:

- `ChiuKongCL-Regular.ttf` / `ChiuKongCL-Bold.ttf` (zh-Hant): ChiuKong Gothic CL,
  tightened 1.20em TTF conversion. Licence: SIL OFL 1.1, in `ChiuKongCL-OFL.txt`.
- `NotoSansSC-Regular.ttf` / `NotoSansSC-Bold.ttf` (zh-Hans),
  `NotoSansJP-Regular.ttf` / `NotoSansJP-Bold.ttf` (ja) and
  `NotoSansKR-Regular.ttf` / `NotoSansKR-Bold.ttf` (ko): the SC/JP/KR faces of
  Noto Sans (TrueType/glyf outlines; the earlier CFF-flavoured subsets were rejected
  by Android's font loader, so every language fell back to the same system face). Licence:
  SIL OFL 1.1, in `NotoSansCJK-OFL.txt`.

These subsets only cover the interface text as of 2026-12-18. Whenever a
translation or brush name gains new characters, re-collect the character set
and re-subset, or the new characters will fall back to another font.
