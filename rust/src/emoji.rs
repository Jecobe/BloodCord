// emoji_len and its tables, from RustCord's vendored epaint (egui, MIT OR Apache-2.0).

const BMP_PRESENTATION: &[u32] = &[
    0x231A, 0x231B, 0x23E9, 0x23EA, 0x23EB, 0x23EC, 0x23F0, 0x23F3, 0x25FD, 0x25FE, 0x2614, 0x2615,
    0x2648, 0x2649, 0x264A, 0x264B, 0x264C, 0x264D, 0x264E, 0x264F, 0x2650, 0x2651, 0x2652, 0x2653,
    0x267F, 0x2693, 0x26A1, 0x26AA, 0x26AB, 0x26BD, 0x26BE, 0x26C4, 0x26C5, 0x26CE, 0x26D4, 0x26EA,
    0x26F2, 0x26F3, 0x26F5, 0x26FA, 0x26FD, 0x2705, 0x270A, 0x270B, 0x2728, 0x274C, 0x274E, 0x2753,
    0x2754, 0x2755, 0x2757, 0x2795, 0x2796, 0x2797, 0x27B0, 0x27BF, 0x2B1B, 0x2B1C, 0x2B50, 0x2B55,
];

fn is_regional(c: u32) -> bool {
    (0x1F1E6..=0x1F1FF).contains(&c)
}

fn is_pictograph(c: u32) -> bool {
    // (Nearly every letter: no need to look it up.)
    if c < BMP_PRESENTATION[0] {
        return false;
    }
    matches!(c,
        0x1F004 | 0x1F0CF | 0x1F18E | 0x1F191..=0x1F19A | 0x1F201 | 0x1F21A | 0x1F22F
        | 0x1F232..=0x1F23A | 0x1F250 | 0x1F251 | 0x1F300..=0x1F64F | 0x1F680..=0x1F6FF
        | 0x1F7E0..=0x1F7F0 | 0x1F900..=0x1F9FF | 0x1FA70..=0x1FAFF)
        || BMP_PRESENTATION.contains(&c)
}

fn is_text_default(c: u32) -> bool {
    matches!(c,
        0x00A9 | 0x00AE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2194..=0x2199 | 0x21A9 | 0x21AA
        | 0x231A..=0x23FF | 0x24C2 | 0x25AA..=0x25FE | 0x2600..=0x27BF | 0x2934 | 0x2935
        | 0x2B05..=0x2B55 | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x1F170..=0x1F17F | 0x1F321..=0x1F3FF)
}

fn is_skin_tone(c: u32) -> bool {
    (0x1F3FB..=0x1F3FF).contains(&c)
}

pub fn emoji_len(chars: &[char], i: usize) -> Option<usize> {
    let c = *chars.get(i)? as u32;
    let next = chars.get(i + 1).map(|c| *c as u32);

    // Keycaps: 1️⃣ #️⃣ *️⃣
    if chars[i].is_ascii_digit() || chars[i] == '#' || chars[i] == '*' {
        let mut j = i + 1;
        if chars.get(j) == Some(&'\u{FE0F}') {
            j += 1;
        }
        return (chars.get(j) == Some(&'\u{20E3}')).then_some(j + 1 - i);
    }
    // Flags: a pair of regional indicators.
    if is_regional(c) {
        return next.filter(|n| is_regional(*n)).map(|_| 2);
    }
    let toned = matches!(c, 0x261D | 0x26F9 | 0x270C | 0x270D) && next.is_some_and(is_skin_tone);
    if !(is_pictograph(c) || toned || (is_text_default(c) && next == Some(0xFE0F))) {
        return None;
    }

    let mut j = i + 1;
    loop {
        match chars.get(j).map(|c| *c as u32) {
            Some(0xFE0F | 0x20E3 | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F) => j += 1,
            // (Not a line break or a letter behind a joiner left over.)
            Some(0x200D) if chars.get(j + 1).is_some_and(|c| is_pictograph(*c as u32) || is_text_default(*c as u32)) => j += 2,
            _ => break,
        }
    }
    Some(j - i)
}
