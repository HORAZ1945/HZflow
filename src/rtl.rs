use arabic_reshaper::arabic_reshape;
use unicode_bidi::{BidiInfo, Level};

/// Returns true if the text contains Arabic/Persian script characters.
pub fn contains_rtl(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x0600..=0x06FF
                | 0x0750..=0x077F
                | 0x08A0..=0x08FF
                | 0xFB50..=0xFDFF
                | 0xFE70..=0xFEFF
        )
    })
}

/// Shapes connected Persian/Arabic glyphs and reorders mixed RTL/LTR lines
/// so egui renders Persian text naturally from right to left.
pub fn shape_fa(text: &str) -> String {
    if text.is_empty() || !contains_rtl(text) {
        return text.to_string();
    }

    text.split('\n')
        .map(|line| {
            if line.is_empty() || !contains_rtl(line) {
                return line.to_string();
            }
            let reshaped = arabic_reshape(line);
            let bidi = BidiInfo::new(&reshaped, Some(Level::rtl()));
            if bidi.paragraphs.is_empty() {
                return reshaped;
            }
            let mut out = String::with_capacity(reshaped.len());
            for para in &bidi.paragraphs {
                let reordered = bidi.reorder_line(para, para.range.clone());
                out.push_str(&reordered);
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}
