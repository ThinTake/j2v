//! Embedded KaTeX fonts exposed to the host through a tiny C ABI.
//!
//! Keeping the bytes in the optional math plugin avoids adding font payloads
//! or a static RaTeX dependency to `j2v-render`.

use std::borrow::Cow;

pub const FONT_FILES: &[(&str, &str)] = &[
    ("AMS-Regular", "KaTeX_AMS-Regular.ttf"),
    ("Caligraphic-Regular", "KaTeX_Caligraphic-Regular.ttf"),
    ("Fraktur-Regular", "KaTeX_Fraktur-Regular.ttf"),
    ("Fraktur-Bold", "KaTeX_Fraktur-Bold.ttf"),
    ("Main-Regular", "KaTeX_Main-Regular.ttf"),
    ("Main-Bold", "KaTeX_Main-Bold.ttf"),
    ("Main-Italic", "KaTeX_Main-Italic.ttf"),
    ("Main-BoldItalic", "KaTeX_Main-BoldItalic.ttf"),
    ("Math-Italic", "KaTeX_Math-Italic.ttf"),
    ("Math-BoldItalic", "KaTeX_Math-BoldItalic.ttf"),
    ("SansSerif-Regular", "KaTeX_SansSerif-Regular.ttf"),
    ("SansSerif-Bold", "KaTeX_SansSerif-Bold.ttf"),
    ("SansSerif-Italic", "KaTeX_SansSerif-Italic.ttf"),
    ("Script-Regular", "KaTeX_Script-Regular.ttf"),
    ("Typewriter-Regular", "KaTeX_Typewriter-Regular.ttf"),
    ("Size1-Regular", "KaTeX_Size1-Regular.ttf"),
    ("Size2-Regular", "KaTeX_Size2-Regular.ttf"),
    ("Size3-Regular", "KaTeX_Size3-Regular.ttf"),
    ("Size4-Regular", "KaTeX_Size4-Regular.ttf"),
];

pub fn font_bytes(font_id: &str) -> Option<&'static [u8]> {
    let file = FONT_FILES
        .iter()
        .find_map(|(id, file)| (*id == font_id).then_some(*file))?;
    ratex_katex_fonts::ttf_bytes(file).map(|bytes| match bytes {
        Cow::Borrowed(bytes) => bytes,
        Cow::Owned(bytes) => Box::leak(bytes.into_boxed_slice()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_math_font_id_has_embedded_bytes() {
        for (id, _) in FONT_FILES {
            assert!(font_bytes(id).is_some(), "missing font {id}");
        }
        assert!(font_bytes("CJK-Regular").is_none());
    }
}
