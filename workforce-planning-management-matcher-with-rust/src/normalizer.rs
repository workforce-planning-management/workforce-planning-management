//! Text normalisation: names, emails, phone numbers, phonetic codes.
//!
//! Every function is pure. Input that cannot be normalised gives `None`, never
//! a made-up value, so the matcher can treat it as unknown.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// Letters that do not decompose under NFD but have a plain-letter spelling.
fn fold_special(c: char) -> Option<&'static str> {
    Some(match c {
        'ß' => "ss",
        'æ' => "ae",
        'œ' => "oe",
        'ø' => "o",
        'đ' | 'ð' => "d",
        'ł' => "l",
        'þ' => "th",
        'ı' => "i",
        'ς' => "σ",
        _ => return None,
    })
}

/// Scripts whose combining marks are diacritics often omitted in typing (Latin, Greek, Cyrillic).
fn folds_its_marks(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0041..=0x024f
            | 0x1e00..=0x1eff
            | 0x2c60..=0x2c7f
            | 0xa720..=0xa7ff
            | 0xab30..=0xab6f
            | 0x0370..=0x03ff
            | 0x1f00..=0x1fff
            | 0x0400..=0x052f
            | 0x1c80..=0x1c8f
            | 0x2de0..=0x2dff
            | 0xa640..=0xa69f
    )
}

/// Optional vowel/joining marks dropped across scripts (Arabic short vowels, Hebrew points, ZWJ/ZWNJ).
fn is_optional_mark(c: char) -> bool {
    matches!(
        u32::from(c),
        0x064b..=0x065f
            | 0x0670
            | 0x0640
            | 0x0591..=0x05bd
            | 0x05bf
            | 0x05c1..=0x05c2
            | 0x05c4..=0x05c5
            | 0x05c7
            | 0x200c..=0x200d
    )
}

fn push_folded(c: char, out: &mut String) {
    for lower in c.to_lowercase() {
        if let Some(plain) = fold_special(lower) {
            out.push_str(plain);
        } else {
            out.push(lower);
        }
    }
}

/// Lowercase, strip Latin/Greek/Cyrillic diacritics (preserving non-Latin combining marks such as
/// Devanagari vowel signs), turn punctuation into single spaces.
///
/// `"Siân O'Brien-Smith"` becomes `"sian o brien smith"`. Returns `None` when
/// nothing alphanumeric is left, so an empty or punctuation-only name is
/// unknown rather than a name that matches every other empty name.
#[must_use]
pub fn fold(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut gap = true;
    let mut base_folds = false;
    for c in text.nfkc() {
        if is_optional_mark(c) {
            continue;
        }
        if is_combining_mark(c) {
            if !base_folds && !gap {
                out.push(c);
            }
            continue;
        }
        if c.is_alphanumeric() {
            base_folds = folds_its_marks(c);
            if base_folds {
                for d in c.nfd().filter(|d| !is_combining_mark(*d)) {
                    push_folded(d, &mut out);
                }
            } else {
                push_folded(c, &mut out);
            }
            gap = false;
        } else {
            base_folds = false;
            if !gap {
                out.push(' ');
                gap = true;
            }
        }
    }
    let out = out.trim_end().to_string();
    (!out.is_empty()).then_some(out)
}

/// Canonical email: trimmed, lowercase, exactly one `@`, both sides non-empty.
///
/// With `fold_gmail`, `j.smith+hr@gmail.com` becomes `jsmith@gmail.com`
/// (`googlemail.com` is the same mailbox).
pub fn email(text: &str, fold_gmail: bool) -> Option<String> {
    let lower = text.trim().to_lowercase();
    let (local, domain) = lower.split_once('@')?;
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || lower.contains(char::is_whitespace)
    {
        return None;
    }
    if fold_gmail && (domain == "gmail.com" || domain == "googlemail.com") {
        let local = local.split('+').next().unwrap_or(local).replace('.', "");
        return (!local.is_empty()).then(|| format!("{local}@gmail.com"));
    }
    Some(lower)
}

/// The part of `text` that is the number itself: from its first digit or `+` to what follows it.
///
/// What is in front may be `tel:`, a word or a bracket. A letter, `#`, `,` or `;` ends the number: `ext. 12`,
/// `x12`, `poste 12`, `;ext=12`, a pause that dials an extension, or a second number.
fn number_itself(text: &str) -> &str {
    let is_number = |c: char| c == '+' || c.is_ascii_digit();
    let from = text.trim_start_matches(|c| !is_number(c));
    from.split(|c: char| c.is_alphabetic() || matches!(c, '#' | ',' | ';'))
        .next()
        .unwrap_or(from)
}

/// Phone number in `+<digits>` form, or `None`.
///
/// `+44 20 7946 0958`, `(+44) 20 7946 0958`, `tel:+44-20-7946-0958`, `+44 (0) 20 7946 0958` and
/// `0044 20 7946 0958` are international. An extension is left out, so everyone behind one
/// switchboard shares its number. A number
/// with a leading `0` (or a 10-digit NANP number when `default_country_code` is `"1"`) is national
/// and needs `default_country_code` (digits, no `+`); Italy (`"39"`) keeps that `0` in the international form. Without one it is unknown, because guessing a
/// country would match strangers. Anything outside 8 to 15 digits is not a phone number.
pub fn phone(text: &str, default_country_code: Option<&str>) -> Option<String> {
    let trimmed = number_itself(text);
    // International forms often write the national trunk prefix in parentheses, e.g. "+44 (0) 20…". Italy dials its leading
    // zero from abroad too, so there it is part of the number.
    let italian = trimmed.starts_with("+39") || trimmed.starts_with("0039");
    let without_trunk = if !italian && (trimmed.starts_with('+') || trimmed.starts_with("00")) {
        trimmed.replacen("(0)", "", 1)
    } else {
        trimmed.to_string()
    };
    let digits: String = without_trunk.chars().filter(char::is_ascii_digit).collect();
    let international = if trimmed.starts_with('+') {
        digits
    } else if let Some(rest) = digits.strip_prefix("00") {
        rest.to_string()
    } else if let Some(rest) = digits.strip_prefix('0') {
        match default_country_code? {
            "39" => format!("39{digits}"),
            country => format!("{country}{rest}"),
        }
    } else if default_country_code == Some("1") && digits.len() == 10 && !digits.starts_with('1') {
        format!("1{digits}")
    } else if default_country_code == Some("1") && digits.len() == 11 && digits.starts_with('1') {
        digits
    } else {
        return None;
    };
    (8..=15)
        .contains(&international.len())
        .then(|| format!("+{international}"))
}

/// An employer worker number with case, spaces and dashes removed.
pub fn worker_number(text: &str) -> Option<String> {
    let n: String = text
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    (!n.is_empty()).then_some(n)
}

/// American Soundex of a folded name, or `None` when it has no letters.
///
/// Used only as a tie-breaker for spelling variants (`Stephen` / `Steven`), never
/// as evidence by itself.
pub fn soundex(folded: &str) -> Option<String> {
    fn code(c: char) -> u8 {
        match c {
            'b' | 'f' | 'p' | 'v' => b'1',
            'c' | 'g' | 'j' | 'k' | 'q' | 's' | 'x' | 'z' => b'2',
            'd' | 't' => b'3',
            'l' => b'4',
            'm' | 'n' => b'5',
            'r' => b'6',
            _ => 0,
        }
    }
    let mut letters = folded.chars().filter(char::is_ascii_lowercase);
    let first = letters.next()?;
    let mut out = String::from(first.to_ascii_uppercase());
    let mut last = code(first);
    for c in letters {
        let k = code(c);
        if k != 0 && k != last {
            out.push(k as char);
            if out.len() == 4 {
                break;
            }
        }
        // h and w do not separate equal codes; vowels do
        if c != 'h' && c != 'w' {
            last = k;
        }
    }
    while out.len() < 4 {
        out.push('0');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_strips_diacritics_case_and_punctuation() {
        assert_eq!(fold("Siân").as_deref(), Some("sian"));
        assert_eq!(fold("  O'Brien-Smith ").as_deref(), Some("o brien smith"));
        assert_eq!(fold("Müller").as_deref(), Some("muller"));
        assert_eq!(fold("Strauß").as_deref(), Some("strauss"));
        assert_eq!(fold("Łukasz").as_deref(), Some("lukasz"));
    }

    #[test]
    fn fold_of_nothing_is_unknown() {
        assert_eq!(fold(""), None);
        assert_eq!(fold("  -- ' "), None);
    }

    #[test]
    fn email_is_canonical_or_unknown() {
        assert_eq!(
            email(" Jo@Example.COM ", false).as_deref(),
            Some("jo@example.com")
        );
        assert_eq!(email("no-at-sign", false), None);
        assert_eq!(email("a@b@c", false), None);
        assert_eq!(email("@example.com", false), None);
        assert_eq!(email("jo @example.com", false), None);
    }

    #[test]
    fn gmail_folding_is_opt_in() {
        assert_eq!(
            email("J.Smith+hr@gmail.com", false).as_deref(),
            Some("j.smith+hr@gmail.com")
        );
        assert_eq!(
            email("J.Smith+hr@gmail.com", true).as_deref(),
            Some("jsmith@gmail.com")
        );
        assert_eq!(
            email("jsmith@googlemail.com", true).as_deref(),
            Some("jsmith@gmail.com")
        );
        assert_eq!(
            email("j.smith@example.com", true).as_deref(),
            Some("j.smith@example.com")
        );
    }

    #[test]
    fn phone_international_forms_agree() {
        let a = phone("+44 20 7946 0958", None);
        assert_eq!(a.as_deref(), Some("+442079460958"));
        assert_eq!(phone("0044 (20) 7946-0958", None), a);
        assert_eq!(phone("020 7946 0958", Some("44")), a);
    }

    #[test]
    fn phone_national_without_a_country_is_unknown() {
        assert_eq!(phone("020 7946 0958", None), None);
        assert_eq!(phone("2079460958", Some("44")), None);
        assert_eq!(phone("+1234", None), None);
        assert_eq!(phone("+1234567890123456", None), None);
    }

    // Italy dials the leading zero from abroad too, so it is part of the number.
    #[test]
    fn an_italian_landline_keeps_its_leading_zero() {
        let international = phone("+39 06 1234 5678", None);
        assert_eq!(international.as_deref(), Some("+390612345678"));
        assert_eq!(phone("06 1234 5678", Some("39")), international);
        assert_eq!(phone("0039 06 1234 5678", None), international);
        assert_eq!(phone("+39 (0)6 1234 5678", None), international);
        assert_eq!(
            phone("020 7946 0958", Some("44")).as_deref(),
            Some("+442079460958")
        );
    }

    #[test]
    fn worker_number_ignores_case_and_separators() {
        assert_eq!(worker_number(" ab-1042 ").as_deref(), Some("ab1042"));
        assert_eq!(worker_number("---"), None);
    }

    #[test]
    fn soundex_matches_the_reference_codes() {
        assert_eq!(soundex("robert").as_deref(), Some("R163"));
        assert_eq!(soundex("rupert").as_deref(), Some("R163"));
        assert_eq!(soundex("stephen"), soundex("steven"));
        assert_eq!(soundex("ashcraft").as_deref(), Some("A261"));
        assert_eq!(soundex("lee").as_deref(), Some("L000"));
        assert_eq!(soundex("123"), None);
    }

    // Mutation-checked (WPM-T526): each letter that NFKD leaves alone has its own spelling.
    #[test]
    fn fold_spells_out_each_letter_that_does_not_decompose() {
        assert_eq!(fold("Æsa").as_deref(), Some("aesa"));
        assert_eq!(fold("Œuvre").as_deref(), Some("oeuvre"));
        assert_eq!(fold("Øre").as_deref(), Some("ore"));
        assert_eq!(fold("Đorđe").as_deref(), Some("dorde"));
        assert_eq!(fold("Guðrún").as_deref(), Some("gudrun"));
        assert_eq!(fold("Þór").as_deref(), Some("thor"));
        assert_eq!(fold("Işık").as_deref(), Some("isik"));
        assert_eq!(fold("Νίκος").as_deref(), Some("νικοσ"));
    }

    // Mutation-checked (WPM-T526): the codes for l (4) and for m and n (5).
    #[test]
    fn soundex_codes_l_m_and_n() {
        assert_eq!(soundex("miller").as_deref(), Some("M460"));
        assert_eq!(soundex("lennon").as_deref(), Some("L550"));
        assert_eq!(soundex("amy").as_deref(), Some("A500"));
    }

    #[test]
    fn fold_preserves_non_latin_combining_marks() {
        assert_ne!(fold("राम"), fold("रम"));
        // Arabic short vowel marks are optional and stripped; Devanagari combining marks stay.
        assert_eq!(fold("مُحَمَّد"), fold("محمد"));
        assert_eq!(fold("क\u{094d}ष"), Some("क\u{094d}ष".to_string()));
        // A combining mark on a Latin base that does not compose under NFKC is stripped, as is a leading mark.
        assert_eq!(fold("k\u{0301}"), Some("k".to_string()));
        assert_eq!(fold("\u{0301}a"), Some("a".to_string()));
    }

    #[test]
    fn phone_handles_international_trunk_prefix_and_nanp() {
        assert_eq!(
            phone("+44 (0) 20 7946 0958", None).as_deref(),
            Some("+442079460958")
        );
        assert_eq!(
            phone("(415) 555-0199", Some("1")).as_deref(),
            Some("+14155550199")
        );
        assert_eq!(
            phone("1-415-555-0199", Some("1")).as_deref(),
            Some("+14155550199")
        );
        assert_eq!(phone("(415) 555-0199", None), None);
    }

    // WPM-T717: extension digits were added to the number, so it matched nothing or, at 15 digits or fewer, a stranger.
    #[test]
    fn a_phone_extension_is_not_part_of_the_number() {
        for written in [
            "+44 20 7946 0958 ext. 12",
            "+44 20 7946 0958 x12",
            "+44 20 7946 0958 #12",
            "+44 20 7946 0958,,12",
            "+33 20 7946 0958 poste 12",
            "tel:+44-20-7946-0958;ext=12",
        ] {
            let number = phone(written, None).unwrap();
            assert!(number.ends_with("2079460958"), "{written}: {number}");
        }
        assert_eq!(
            phone("020 7946 0958 ext 12", Some("44")).as_deref(),
            Some("+442079460958")
        );
        assert_eq!(phone("0800 CALL 123", Some("44")), None);
    }

    // WPM-T807: the country code in brackets, and an RFC 3966 address.
    #[test]
    fn a_phone_number_may_have_something_in_front() {
        for written in [
            "(+44) 20 7946 0958",
            "tel:+442079460958",
            "TEL: +44 20 7946 0958",
            "(0044) 20 7946 0958",
            "mobile +44 (0)20 7946 0958",
        ] {
            assert_eq!(
                phone(written, None).as_deref(),
                Some("+442079460958"),
                "{written}"
            );
        }
        assert_eq!(
            phone("(020) 7946 0958", Some("44")).as_deref(),
            Some("+442079460958")
        );
        assert_eq!(phone("ext.", Some("44")), None);
        assert_eq!(phone("", Some("44")), None);
    }
}
