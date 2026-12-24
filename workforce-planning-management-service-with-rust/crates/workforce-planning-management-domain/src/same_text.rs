//! Whether two names a person typed are the same name (WPM-T823).
//!
//! A department or a job title is free text in two places: on the worker, and in a rule that is aimed at them. The two are the same when
//! they differ only in the spaces around them or in the case of any letter, accented ones included. Two ways of storing one accented
//! letter (composed and decomposed) are not taken as the same.

/// Whether `a` and `b` are the same name.
#[must_use]
pub fn same_text(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_around_a_name_and_the_case_of_any_letter_do_not_matter() {
        for (a, b) in [
            ("Nursing", "nursing"),
            (" Nursing", "Nursing "),
            ("Élevage", "élevage"),
            ("ÅRHUS", "Århus"),
        ] {
            assert!(same_text(a, b), "{a:?} and {b:?}");
        }
        for (a, b) in [
            ("Nursing", "Nursery"),
            ("Élevage", "Elevage"),
            ("A B", "AB"),
        ] {
            assert!(!same_text(a, b), "{a:?} and {b:?}");
        }
    }
}
