//! Shared pattern utilities from Persistent Bodyguard.
pub(super) fn pattern(text: &str) -> Vec<Option<u8>> {
    text.split_whitespace().map(|b| u8::from_str_radix(b, 16).ok()).collect()
}

pub(super) fn matches(code: &[u8], pat: &[Option<u8>]) -> bool {
    code.len() >= pat.len() && pat.iter().zip(code).all(|(p, c)| p.is_none_or(|p| p == *c))
}

/// The executable sections of the image at `base`: (start, length).
///
/// # Safety
/// `base` is a mapped image, its headers on its first page.
pub(super) unsafe fn code_sections(base: usize) -> Vec<(usize, usize)> {
    // SAFETY: the caller's image headers.
    let head = unsafe { std::slice::from_raw_parts(base as *const u8, 0x1000) };
    let u16_at = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]) as usize;
    let u32_at = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]) as usize;
    let pe = u32_at(0x3C).min(0xE00);
    let count = u16_at(pe + 6).min(64);
    let first = pe + 24 + u16_at(pe + 20);
    (0..count)
        .map(|i| first + i * 40)
        .filter(|&s| s + 40 <= head.len() && u32_at(s + 36) & 0x2000_0000 != 0)
        .map(|s| (base + u32_at(s + 12), u32_at(s + 8)))
        .collect()
}

/// Where `text` is in the image's code: the one place, else nothing (none, or more than one).
pub(super) fn scan(sections: &[(usize, usize)], text: &str) -> Option<usize> {
    let pat = pattern(text);
    let (lead, first) = pat.iter().enumerate().find_map(|(i, b)| b.map(|b| (i, b)))?;
    let mut found = None;
    for &(start, len) in sections {
        // SAFETY: an executable section of the loaded image, mapped whole.
        let code = unsafe { std::slice::from_raw_parts(start as *const u8, len) };
        let mut at = 0;
        while let Some(i) = code.get(at + lead..).and_then(|rest| rest.iter().position(|&b| b == first)) {
            let here = at + i;
            if here + pat.len() > code.len() {
                break;
            }
            if matches(&code[here..], &pat) {
                if found.is_some() {
                    return None;
                }
                found = Some(start + here);
            }
            at = here + 1;
        }
    }
    found
}

/// The address a rel32 at `at` points to.
///
/// # Safety
/// `at` is readable code.
pub(super) unsafe fn rel(at: usize) -> usize {
    // SAFETY: the caller's code.
    let d = unsafe { (at as *const i32).read_unaligned() };
    (at as isize + 4 + d as isize) as usize
}

/// The code at `at` starts with `text`.
///
/// # Safety
/// `at` is readable code at least as long as the pattern.
pub(super) unsafe fn expect(at: usize, text: &str) -> bool {
    let pat = pattern(text);
    // SAFETY: the caller's code.
    matches(unsafe { std::slice::from_raw_parts(at as *const u8, pat.len()) }, &pat)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_with_wildcards() {
        let pat = pattern("48 ?? 01");
        assert!(matches(&[0x48, 0x99, 0x01, 0x00], &pat));
        assert!(!matches(&[0x48, 0x99, 0x02], &pat));
        assert!(!matches(&[0x48, 0x99], &pat));
    }

    #[test]
    fn a_scan_finds_the_one_place() {
        let code: Vec<u8> = vec![0, 1, 0x56, 0x57, 9, 0x56, 0x58];
        let sections = [(code.as_ptr() as usize, code.len())];
        assert_eq!(scan(&sections, "56 57"), Some(code.as_ptr() as usize + 2));
        assert_eq!(scan(&sections, "56 ??"), None, "two places is none");
        assert_eq!(scan(&sections, "57 57"), None);
    }

    #[test]
    fn rel32_points_past_itself() {
        let bytes: [u8; 4] = 16i32.to_le_bytes();
        let at = bytes.as_ptr() as usize;
        assert_eq!(unsafe { rel(at) }, at + 4 + 16);
    }
}
