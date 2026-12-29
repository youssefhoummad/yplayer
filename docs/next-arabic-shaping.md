# Arabic shaping: what 0.8.162 left undone, and how it lands

Her decision (2026-12-22, relayed by main): Arabic has to be right everywhere in the app, subtitles included -
«في كل مكان في البرنامج، حتى الترجمة».

## What is already in place (0.8.162)
- `theme.rs` install_fonts() appends an Arabic-capable system face ("arabic") behind the chosen UI face in the
  Proportional family, and `install_subtitle_font()` puts the interface list behind the "sub" family. Glyphs now have
  a face to come from, so Arabic no longer falls through to a box.
- Nothing shapes or reorders: the letters still come out unjoined and in logical order.

## Why it is two layers
epaint 0.32 lays text out char by char (cmap lookup, no shaping, no bidi). Two separate things are missing:
1. joining - an Arabic letter takes its isolated/initial/medial/final form from its neighbours;
2. bidi - a right-to-left run must be laid out from the right, and the runs inside a mixed line ordered per UAX #9.

## The plan
Add `src/shape.rs` with one entry point, `shape(s: &str) -> Cow<str>`:
- short-circuit: if the string holds no bidi class R/AL character, return it borrowed, untouched. Latin, digits and
  every existing string keep the exact bytes they have today, so no Latin layout can move.
- otherwise: unicode-bidi resolves the paragraph into visual runs (the crate is already in the offline cargo cache),
  then a joining state machine maps each Arabic letter to its Arabic Presentation Forms-B codepoint, and the RTL runs
  are emitted in visual order. Noto Sans Arabic's cmap carries 140 of the 144 presentation-B forms, so the forms draw
  from the same face the atlas already holds.
Then every string that reaches the painter goes through it, at the choke points rather than at 78 call sites:
the reference's own text primitives (the shared label/measure helpers) plus the two paths that draw text directly:
`player_view.rs`'s subtitle line and `menu.rs`'s measured rows (a menu width has to be measured from the shaped string,
or a menu sizes itself to the wrong text).

## Proof it needs
- the same Arabic name in the New playlist name field, a card title and the search field, beside a Latin string;
- an Arabic subtitle line over a playing file, with the Settings subtitle face still first in the stack;
- a Latin-only frame showing nothing moved.

## The choke points, found 2026-12-22
Text does not go to the painter from 78 places. It goes through `src/controls/t.rs`:
- `font(px)` - the one place every interface size is made (13 -> 14, her instruction of 20 Dec);
- `t(painter, pos, anchor, text, px, color)` - the label primitive, and the only `painter.text` in the UI;
- `t_elided(...)` - the same, with the reference's Text.ElideRight.
Two paths draw text of their own: `ui/player_view.rs:474` (the subtitle line, `FontFamily::Name("sub")`) and
`ui/whatsnew.rs:110` (`face()`, the Markdown bold/italic faces). Shaping belongs in t.rs's two functions and in
player_view's subtitle line; whatsnew can go through the same helper.

## Crates, confirmed in the offline cache (2026-12-22)
rustybuzz 0.20.1, unicode-bidi 0.3.18, ttf-parser 0.25.1 (with unicode-bidi-mirroring 0.4.0, unicode-ccc 0.4.0,
unicode-script 0.5.9, unicode-vo 0.1.0) are all in ~/.cargo/registry/cache, so `cargo build --offline` can take them
without a network. The reverse map is the trick that keeps epaint in charge of drawing: rustybuzz gives glyph ids,
ttf-parser's cmap is walked backwards to a codepoint per glyph (preferring U+FE70-FEFF, then the base Arabic block),
and the resulting codepoints in visual order are what t.rs hands to painter.text. Nothing about epaint's atlas,
the font stack or the Latin path changes; only the string that arrives there does.
