# Changelog

## Unreleased

- Mutation tests run with cargo-nextest, which kills a test that a mutant makes hang (WPM-T526). It runs no doctests.

## 0.3.4 (2027-01-01)

- Different dates of birth cap a match at review, however near (WPM-T910).

- An Italian number written nationally keeps its leading zero and matches its international form (WPM-T910).

- Raise `rust-version` to `1.99` (N-2 MSRV for stable Rust 1.101.0; WPM-T857).

## 0.3.3 (2026-12-26)

- `jiff` 1.1.1.

## 0.3.2 (2026-12-25)

- **Similar spelling alone no longer counts as a nickname** (WPM-T831). The review floor needs equal normalized given names or a pair from the nickname table. Similarity still contributes to the score.

- **A rehire with new contact details is proposed** (WPM-T807). When the family name and date of birth are the same, and the given name is the same or a nickname in the
  table, the decision is at least `Decision::Review`. Before, a different email and phone took the score to 0.64, under the review line. The score itself is unchanged, so a
  `Review` may now carry a score under `review_threshold`; a caller that compares scores itself should use the decision. This holds for `MatchConfig::strict` too.
- **A phone extension is not part of the number** (WPM-T717): `ext. 12`, `x12`, `#12`, `,,12` and `;ext=12` are left out. Their digits were added to the number.
  A number is read from its first digit or `+`, so `(+44) 20 7946 0958` and `tel:+44-20-7946-0958` are understood, and it ends at a letter, `,` or `;`.

## 0.3.1 (2026-12-20)

- Folded `tests/contract.rs` into `tests/main.rs` (`tests/contract/mod.rs`), added `[profile.mutants]` (`inherits = "test"`, `debug = "none"`, `incremental = false`), updated dependencies, and updated `README.md`.
- Cargo profiles (WPM-T762): `[profile.dev.package."*"] opt-level = 2` (keeping `debug = false`), `[profile.test] opt-level = 1` with `overflow-checks = true`, and `[profile.release] overflow-checks = true`.

## 0.3.0 (2026-12-10)

- `jiff` 1.1.0.
- **Breaking:** the crate moves to `jiff` 1.0, so `WorkerRecord::date_of_birth` is a `jiff` 1.0
  `civil::Date`, a different type from the one in 0.2.0 (which uses `jiff` 0.2). A caller on `jiff` 0.2 must move to 1.0 to pass a date
  in; `with_date_of_birth(year, month, day)` is unchanged. The service keeps using 0.2.0 until 0.3.0 is published, so it compiles both
  `jiff` versions until then.
- Mutation testing (WPM-T541) uses cargo-mutants' default incremental test
  profile; controlled cold and warm runs were both faster than the former,
  unused non-incremental profile.
- Coverage (WPM-T539): 98.75% of lines (317 of 321) with `cargo tarpaulin --engine llvm`; CI holds it at 95%.

## 0.2.0 - 2026-11-17

- **Breaking:** `WorkerRecord::date_of_birth` is `Option<jiff::civil::Date>`, was `Option<chrono::NaiveDate>` (WPM-T528); the crate
  depends on `jiff` 0.2 (with `serde`) in place of `chrono`, which RUSTSEC-2026-0543 marks unmaintained. `with_date_of_birth(year,
  month, day)` keeps its signature and still gives `None` for a day that does not exist; a date of birth serialises as before,
  `YYYY-MM-DD`.
- Tests only (WPM-T526): nine tests from a cargo-mutants run, so every viable mutant is caught (192 of 194; one equivalent
  mutant is left out in `.cargo/mutants.toml`). No change to the code or the API.
- `rust-version` is 1.98, the N-2 MSRV (spec/rust-msrv-n-minus-2), down from 0.1.0's 1.99: first 1.97 (WPM-T389), then 1.98
  when stable reached 1.100 (WPM-T492). CI checks it there.

## 0.1.0 - 2026-10-19

- First version: `WorkerRecord`, `MatchingEngine`, `MatchConfig` (strict, default,
  lenient), `Decision`, `Basis`, `Breakdown`, `NicknameTable`, normalizer and scorer.
- Modelled on the sixarm `person-matcher` crate, narrowed to what WPM may hold:
  no national identifiers, nothing about health; employer worker numbers are
  scoped to their organization.
- Unknown fields score `None`; fewer than `min_fields` comparable fields is
  `Decision::Insufficient`; a differing date of birth or a different worker number
  in the same organization caps a match at `Review`.
