//! The standard Arabic positional forms, from the Unicode database (compatibility decompositions of U+FE70-FEFF).
//!
//! A letter's shape in a word is decided by what it joins to, and the codepoint that draws that shape is the same
//! whichever face is in use. Asking the face instead (src/shape.rs used to probe its GSUB output) answers nothing for
//! a glyph the shaping built, and the one answer it did give for the final yaa of "محليًا" was wrong - it named an
//! alef. This table is the face-independent answer: the letter and the position pick the codepoint, and the face's
//! own design for that codepoint is what draws.
//!
//! Only the single-letter decompositions are here: U+FEF5-U+FEFC decompose to two letters (lam with alef), which is a
//! ligature, not a form of the lam, and src/shape.rs builds those from the joining context.

/// The four positions, in the order the block carries them: isolated, final, initial, medial.
pub fn form(c: char, pos: u8) -> Option<char> {
    FORMS
        .binary_search_by(|(base, _)| (*base as u32).cmp(&(c as u32)))
        .ok()
        .and_then(|i| FORMS[i].1[(pos as usize).min(3)])
}

/// base letter -> [isolated, final, initial, medial]
static FORMS: &[(char, [Option<char>; 4])] = &[
    ('\u{0621}', [Some('\u{FE80}'), None, None, None]),
    ('\u{0622}', [Some('\u{FE81}'), Some('\u{FE82}'), None, None]),
    ('\u{0623}', [Some('\u{FE83}'), Some('\u{FE84}'), None, None]),
    ('\u{0624}', [Some('\u{FE85}'), Some('\u{FE86}'), None, None]),
    ('\u{0625}', [Some('\u{FE87}'), Some('\u{FE88}'), None, None]),
    ('\u{0626}', [Some('\u{FE89}'), Some('\u{FE8A}'), Some('\u{FE8B}'), Some('\u{FE8C}')]),
    ('\u{0627}', [Some('\u{FE8D}'), Some('\u{FE8E}'), None, None]),
    ('\u{0628}', [Some('\u{FE8F}'), Some('\u{FE90}'), Some('\u{FE91}'), Some('\u{FE92}')]),
    ('\u{0629}', [Some('\u{FE93}'), Some('\u{FE94}'), None, None]),
    ('\u{062A}', [Some('\u{FE95}'), Some('\u{FE96}'), Some('\u{FE97}'), Some('\u{FE98}')]),
    ('\u{062B}', [Some('\u{FE99}'), Some('\u{FE9A}'), Some('\u{FE9B}'), Some('\u{FE9C}')]),
    ('\u{062C}', [Some('\u{FE9D}'), Some('\u{FE9E}'), Some('\u{FE9F}'), Some('\u{FEA0}')]),
    ('\u{062D}', [Some('\u{FEA1}'), Some('\u{FEA2}'), Some('\u{FEA3}'), Some('\u{FEA4}')]),
    ('\u{062E}', [Some('\u{FEA5}'), Some('\u{FEA6}'), Some('\u{FEA7}'), Some('\u{FEA8}')]),
    ('\u{062F}', [Some('\u{FEA9}'), Some('\u{FEAA}'), None, None]),
    ('\u{0630}', [Some('\u{FEAB}'), Some('\u{FEAC}'), None, None]),
    ('\u{0631}', [Some('\u{FEAD}'), Some('\u{FEAE}'), None, None]),
    ('\u{0632}', [Some('\u{FEAF}'), Some('\u{FEB0}'), None, None]),
    ('\u{0633}', [Some('\u{FEB1}'), Some('\u{FEB2}'), Some('\u{FEB3}'), Some('\u{FEB4}')]),
    ('\u{0634}', [Some('\u{FEB5}'), Some('\u{FEB6}'), Some('\u{FEB7}'), Some('\u{FEB8}')]),
    ('\u{0635}', [Some('\u{FEB9}'), Some('\u{FEBA}'), Some('\u{FEBB}'), Some('\u{FEBC}')]),
    ('\u{0636}', [Some('\u{FEBD}'), Some('\u{FEBE}'), Some('\u{FEBF}'), Some('\u{FEC0}')]),
    ('\u{0637}', [Some('\u{FEC1}'), Some('\u{FEC2}'), Some('\u{FEC3}'), Some('\u{FEC4}')]),
    ('\u{0638}', [Some('\u{FEC5}'), Some('\u{FEC6}'), Some('\u{FEC7}'), Some('\u{FEC8}')]),
    ('\u{0639}', [Some('\u{FEC9}'), Some('\u{FECA}'), Some('\u{FECB}'), Some('\u{FECC}')]),
    ('\u{063A}', [Some('\u{FECD}'), Some('\u{FECE}'), Some('\u{FECF}'), Some('\u{FED0}')]),
    ('\u{0641}', [Some('\u{FED1}'), Some('\u{FED2}'), Some('\u{FED3}'), Some('\u{FED4}')]),
    ('\u{0642}', [Some('\u{FED5}'), Some('\u{FED6}'), Some('\u{FED7}'), Some('\u{FED8}')]),
    ('\u{0643}', [Some('\u{FED9}'), Some('\u{FEDA}'), Some('\u{FEDB}'), Some('\u{FEDC}')]),
    ('\u{0644}', [Some('\u{FEDD}'), Some('\u{FEDE}'), Some('\u{FEDF}'), Some('\u{FEE0}')]),
    ('\u{0645}', [Some('\u{FEE1}'), Some('\u{FEE2}'), Some('\u{FEE3}'), Some('\u{FEE4}')]),
    ('\u{0646}', [Some('\u{FEE5}'), Some('\u{FEE6}'), Some('\u{FEE7}'), Some('\u{FEE8}')]),
    ('\u{0647}', [Some('\u{FEE9}'), Some('\u{FEEA}'), Some('\u{FEEB}'), Some('\u{FEEC}')]),
    ('\u{0648}', [Some('\u{FEED}'), Some('\u{FEEE}'), None, None]),
    ('\u{0649}', [Some('\u{FEEF}'), Some('\u{FEF0}'), None, None]),
    ('\u{064A}', [Some('\u{FEF1}'), Some('\u{FEF2}'), Some('\u{FEF3}'), Some('\u{FEF4}')]),
];
