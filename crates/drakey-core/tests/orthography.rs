//! Orthography corpus: real Vietnamese syllables must validate and round-trip.
//!
//! These are not generated: each word is a real syllable chosen to cover an
//! onset, nucleus or coda that the rules in `syllable.rs` must accept.

use drakey_core::{ToneStyle, Word};

const VALID: &[&str] = &[
    ""việt"",
    ""nam"",
    ""người"",
    ""được"",
    ""trường"",
    ""chuyện"",
    ""quyển"",
    ""giường"",
    ""nghiêng"",
    ""quốc"",
    ""huých"",
    ""khuya"",
    ""nguyễn"",
    ""thuyền"",
    ""xoong"",
    ""toán"",
    ""tuần"",
    ""muốn"",
    ""tiếng"",
    ""yêu"",
    ""yểu"",
    ""ửng"",
    ""ương"",
    ""ướt"",
    ""ướp"",
    ""oái"",
    ""oay"",
    ""uyên"",
    ""uyển"",
    ""huỳnh"",
    ""khuỷu"",
    ""chăm"",
    ""nghiêm"",
    ""yểm"",
    ""ướm"",
    ""trăm"",
    ""quăn"",
    ""hoặc"",
    ""khuấy"",
    ""thoăn"",
];

const INVALID: &[&str] = &["ce", "ka", "ngha", "qe", "viet", "aa", "bb", "ff"];

#[test]
fn real_syllables_validate() {
    let mut failures = Vec::new();
    for word in VALID {
        if !Word::parse(word).is_valid_syllable() {
            failures.push(*word);
        }
    }
    assert!(
        failures.is_empty(),
        "validator rejected real syllables: {failures:?}"
    );
}

#[test]
fn impossible_syllables_are_rejected() {
    let mut failures = Vec::new();
    for word in INVALID {
        if Word::parse(word).is_valid_syllable() {
            failures.push(*word);
        }
    }
    assert!(
        failures.is_empty(),
        "validator accepted impossible syllables: {failures:?}"
    );
}

#[test]
fn precomposed_words_round_trip() {
    // Words whose tone placement does not depend on the old/new style.
    let words = [
        ""việt"",
        ""nam"",
        ""người"",
        ""được"",
        ""trường"",
        ""chuyện"",
        ""quyển"",
        ""giường"",
        ""nghiêng"",
        ""quốc"",
        ""nguyễn"",
        ""thuyền"",
        ""toán"",
        ""tuần"",
        ""muốn"",
        ""tiếng"",
        ""yêu"",
        ""ướt"",
        ""oái"",
        ""huỳnh"",
    ];
    for word in words {
        let parsed = Word::parse(word);
        assert_eq!(parsed.render(ToneStyle::Old), word, "round trip of {word}");
    }
}

#[test]
fn style_only_changes_open_oa_oe_uy() {
    for (old, new) in [("hòa", "hoà"), ("khỏe", "khoẻ"), ("thủy", "thuỷ")] {
        assert_eq!(Word::parse(old).render(ToneStyle::Old), old);
        assert_eq!(Word::parse(new).render(ToneStyle::New), new);
        // Same letters, different tone position.
        assert_eq!(Word::parse(old).render(ToneStyle::New), new);
    }
}
