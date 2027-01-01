//! Which cells and totals of a table may be shown (WPM-D209, WPM-D286), DB-free.
//!
//! The people of a question are split into **atoms**, the smallest groups it can tell apart. Every figure, shown or not, is a
//! sum of atoms. A reader who has the shown figures knows exactly the sums that are linear combinations of them, so a withheld
//! figure is safe only when it is not one. This hides more of a table until no protected sum is a combination of the shown ones,
//! and until the people a shown total leaves in hidden cells are none or at least the floor.
//!
//! The arithmetic is exact: Gaussian elimination modulo a large prime over 0/1 rows. Above [`LIMIT`] the elimination is not
//! run, and every total that could say anything about a hidden cell is hidden instead.

use std::collections::{BTreeMap, BTreeSet};

use crate::suppression;

/// The Mersenne prime 2^61 - 1.
const PRIME: u64 = 2_305_843_009_213_693_951_u64;
/// `PRIME - 2`, the exponent that inverts an element.
const INVERSE_EXPONENT: u64 = 2_305_843_009_213_693_949_u64;
/// The most atoms or totals the elimination is run over.
const LIMIT: usize = 3_000_usize;

/// Whether a figure may still be hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    /// It may be.
    No,
    /// It says nothing the given figures do not, so it is shown.
    Said,
    /// Given already, by another answer: it cannot be taken back.
    Given,
}

/// One figure of a table: a cell or a total.
#[derive(Debug, Clone)]
pub(super) struct Figure {
    /// The atoms it sums.
    pub(super) atoms: Vec<usize>,
    /// A cell of the table (not a marginal or grand total).
    pub(super) cell: bool,
    /// Whether the reader is given it.
    pub(super) shown: bool,
    /// Whether it may still be hidden.
    pub(super) held: Held,
}

impl Figure {
    pub(super) const fn new(atoms: Vec<usize>, cell: bool) -> Self {
        Self {
            atoms,
            cell,
            shown: true,
            held: Held::No,
        }
    }
}

fn people(sizes: &[usize], atoms: &[usize]) -> usize {
    atoms
        .iter()
        .filter_map(|&a| sizes.get(a))
        .fold(0_usize, |sum, n| super::add_people(sum, *n))
}

/// Hide figures that are not [`Held::Given`] until the guarantee in the module text holds. A figure under the floor is hidden first.
/// `protected` are further sums of atoms that must not be worked out. Every figure hidden here is protected too. What the
/// given figures already say cannot be taken back: a protected sum among it is left to the answer that gave it, and a figure
/// among it, at or over the floor, is shown.
pub(super) fn withhold(
    sizes: &[usize],
    figures: &mut [Figure],
    protected: &[Vec<usize>],
    floor: usize,
) {
    for f in figures.iter_mut().filter(|f| f.held == Held::No) {
        f.shown = suppression::visible(people(sizes, &f.atoms), floor);
    }
    let mut said = Echelon::default();
    let totals = figures.iter().filter(|f| !f.cell).count();
    if sizes.len() > LIMIT || totals > LIMIT {
        hide_what_touches_a_hidden_cell(figures);
        return;
    }
    for (i, f) in figures.iter().enumerate() {
        if f.held == Held::Given && f.shown {
            said.insert(sum_of(&f.atoms), BTreeSet::from([i]));
        }
    }
    let is_said = |atoms: &[usize]| {
        let mut row = sum_of(atoms);
        said.reduce(&mut row, &mut BTreeSet::new());
        row.is_empty()
    };
    for f in figures.iter_mut().filter(|f| f.held == Held::No) {
        if f.shown && !f.atoms.is_empty() && is_said(&f.atoms) {
            f.held = Held::Said;
        }
    }
    let protected: Vec<Vec<usize>> = protected.iter().filter(|p| !is_said(p)).cloned().collect();
    // A round that finds something hides one figure more, so there are never more rounds than figures.
    for _ in 0..figures.len() {
        if !pass(sizes, figures, &protected, floor) {
            break;
        }
    }
}

fn sum_of(atoms: &[usize]) -> BTreeMap<usize, u64> {
    atoms.iter().map(|&a| (a, 1_u64)).collect()
}

/// The fallback: no shown total that covers a hidden cell, and no new figure beside a fixed one.
fn hide_what_touches_a_hidden_cell(figures: &mut [Figure]) {
    if figures.iter().any(|f| f.held == Held::Given) {
        for f in figures.iter_mut().filter(|f| f.held != Held::Given) {
            f.shown = false;
        }
        return;
    }
    let shown: BTreeSet<usize> = figures
        .iter()
        .filter(|f| f.cell && f.shown)
        .flat_map(|f| f.atoms.iter().copied())
        .collect();
    for f in figures.iter_mut().filter(|f| !f.cell) {
        if f.atoms.iter().any(|a| !shown.contains(a)) {
            f.shown = false;
        }
    }
}

/// One round: find what the shown figures give away, and hide one more figure against each. `true` if anything was hidden.
fn pass(sizes: &[usize], figures: &mut [Figure], protected: &[Vec<usize>], floor: usize) -> bool {
    // A shown single atom is simply known; only the rest need eliminating.
    let known: BTreeSet<usize> = figures
        .iter()
        .filter(|f| f.shown && f.atoms.len() == 1_usize)
        .flat_map(|f| f.atoms.iter().copied())
        .collect();
    let unknown = |atoms: &[usize]| -> BTreeMap<usize, u64> {
        atoms
            .iter()
            .filter(|a| !known.contains(a))
            .map(|&a| (a, 1_u64))
            .collect()
    };
    let mut basis = Echelon::default();
    for (i, f) in figures.iter().enumerate() {
        if f.shown {
            basis.insert(unknown(&f.atoms), BTreeSet::from([i]));
        }
    }

    // Each violation: the atoms given away, and the shown totals that give them.
    let mut violations: Vec<(Vec<usize>, BTreeSet<usize>)> = Vec::new();
    // A hidden figure the given answer already states is no secret (and was never made `fixed` if under the floor).
    let hidden = figures
        .iter()
        .filter(|f| !f.shown && f.held != Held::Given)
        .map(|f| &f.atoms);
    for target in hidden.chain(protected.iter()) {
        if people(sizes, target) == 0_usize {
            continue;
        }
        let mut row = unknown(target);
        let mut sources = BTreeSet::new();
        basis.reduce(&mut row, &mut sources);
        if row.is_empty() {
            violations.push((target.clone(), sources));
        }
    }
    // The people a shown total leaves in this table's hidden cells.
    let in_shown_cells: BTreeSet<usize> = figures
        .iter()
        .filter(|f| f.held != Held::Given && f.cell && f.shown)
        .flat_map(|f| f.atoms.iter().copied())
        .collect();
    for (i, f) in figures.iter().enumerate() {
        if f.held != Held::No || f.cell || !f.shown {
            continue;
        }
        let rest: Vec<usize> = f
            .atoms
            .iter()
            .copied()
            .filter(|a| !in_shown_cells.contains(a))
            .collect();
        if !suppression::visible(people(sizes, &rest), floor) {
            violations.push((f.atoms.clone(), BTreeSet::from([i])));
        }
    }

    let mut hid = false;
    // The atoms of what was hidden this round.
    let mut touched: BTreeSet<usize> = BTreeSet::new();
    for (atoms, sources) in violations {
        let near: BTreeSet<usize> = sources
            .iter()
            .filter_map(|&s| figures.get(s))
            .flat_map(|f| f.atoms.iter().copied())
            .chain(atoms.iter().copied())
            .collect();
        // Something hidden this round may already have broken this chain: look again next round, so no more is hidden than
        // one violation at a time needs.
        if near.iter().any(|a| touched.contains(a)) {
            continue;
        }
        let open = |f: &Figure| f.shown && f.held == Held::No && people(sizes, &f.atoms) > 0_usize;
        let smallest = |wanted: &dyn Fn(usize, &Figure) -> bool| {
            figures
                .iter()
                .enumerate()
                .filter(|(i, f)| open(f) && wanted(*i, f))
                .min_by_key(|(i, f)| (people(sizes, &f.atoms), *i))
                .map(|(i, _)| i)
        };
        // The smallest cell in the chain; else a total in the chain; else anything at all, so that each round makes progress.
        let choice = smallest(&|_, f| f.cell && f.atoms.iter().any(|a| near.contains(a)))
            .or_else(|| smallest(&|i, _| sources.contains(&i)))
            .or_else(|| smallest(&|_, f| f.atoms.iter().any(|a| near.contains(a))))
            .or_else(|| smallest(&|_, _| true));
        if let Some(f) = choice.and_then(|i| figures.get_mut(i)) {
            f.shown = false;
            hid = true;
            touched.extend(f.atoms.iter().copied());
        }
    }
    hid
}

fn times(a: u64, b: u64) -> u64 {
    // Two 64-bit factors always fit in 128 bits and the prime is not zero, so the fallback is never taken.
    u128::from(a)
        .checked_mul(u128::from(b))
        .and_then(|product| product.checked_rem(u128::from(PRIME)))
        .and_then(|r| u64::try_from(r).ok())
        .unwrap_or(0_u64)
}

/// `a - b` in the field; both are already below the prime.
const fn minus(a: u64, b: u64) -> u64 {
    if a >= b {
        a.abs_diff(b)
    } else {
        // b - a is under the prime, so this is prime - (b - a).
        PRIME.abs_diff(a.abs_diff(b))
    }
}

/// The inverse of a non-zero element, as `a^(p-2)`.
fn inverse(a: u64) -> u64 {
    let (mut base, mut exponent, mut result) = (a, INVERSE_EXPONENT, 1_u64);
    while exponent != 0_u64 {
        if exponent & 1_u64 == 1_u64 {
            result = times(result, base);
        }
        base = times(base, base);
        exponent >>= 1_u32;
    }
    result
}

/// `row -= factor * other`, dropping what becomes zero.
fn subtract(row: &mut BTreeMap<usize, u64>, factor: u64, other: &BTreeMap<usize, u64>) {
    for (&column, &value) in other {
        let next = minus(
            row.get(&column).copied().unwrap_or(0_u64),
            times(factor, value),
        );
        if next == 0_u64 {
            row.remove(&column);
        } else {
            row.insert(column, next);
        }
    }
}

/// A reduced row echelon basis, each row remembering which figures it came from.
#[derive(Debug, Default)]
struct Echelon {
    rows: BTreeMap<usize, (BTreeMap<usize, u64>, BTreeSet<usize>)>,
}

impl Echelon {
    /// Take out of `row` everything the basis spans. No basis row holds another's pivot, so one pass is enough.
    fn reduce(&self, row: &mut BTreeMap<usize, u64>, sources: &mut BTreeSet<usize>) {
        let pivots: Vec<usize> = row
            .keys()
            .copied()
            .filter(|c| self.rows.contains_key(c))
            .collect();
        for pivot in pivots {
            if let (Some(&factor), Some((other, from))) = (row.get(&pivot), self.rows.get(&pivot)) {
                subtract(row, factor, other);
                sources.extend(from.iter().copied());
            }
        }
    }

    fn insert(&mut self, mut row: BTreeMap<usize, u64>, mut sources: BTreeSet<usize>) {
        self.reduce(&mut row, &mut sources);
        let Some((&pivot, &lead)) = row.first_key_value() else {
            return;
        };
        let scale = inverse(lead);
        for value in row.values_mut() {
            *value = times(*value, scale);
        }
        for (other, from) in self.rows.values_mut() {
            if let Some(&factor) = other.get(&pivot) {
                subtract(other, factor, &row);
                from.extend(sources.iter().copied());
            }
        }
        self.rows.insert(pivot, (row, sources));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// More atoms than the elimination is run over, the first of them a single person.
    fn many_atoms() -> Vec<usize> {
        let mut sizes = vec![20_usize; LIMIT.checked_add(1).expect("small")];
        sizes[0] = 1;
        sizes
    }

    fn table() -> Vec<Figure> {
        vec![
            Figure::new(vec![0], true),
            Figure::new(vec![1], true),
            Figure::new(vec![0, 1], false),
            Figure::new(vec![1], false),
        ]
    }

    fn shown(figures: &[Figure]) -> Vec<bool> {
        figures.iter().map(|f| f.shown).collect()
    }

    #[test]
    fn a_table_too_large_to_eliminate_hides_every_total_that_covers_a_hidden_cell() {
        let mut figures = table();
        withhold(&many_atoms(), &mut figures, &[], 10);
        assert_eq!(shown(&figures), [false, true, false, true]);
    }

    #[test]
    fn a_table_too_large_to_eliminate_adds_nothing_beside_a_given_figure() {
        let mut figures = table();
        figures[3].held = Held::Given;
        withhold(&many_atoms(), &mut figures, &[], 10);
        assert_eq!(shown(&figures), [false, false, false, true]);
    }

    /// Two hidden cells of three people, a shown one of twenty, and `cells` cells and `totals` totals in all, over `atoms`
    /// atoms. The elimination shows the total over the three, as six people are left in hidden cells; the fallback hides it.
    fn total_is_shown(atoms: usize, cells: usize, totals: usize) -> bool {
        let mut sizes = vec![20_usize; atoms];
        sizes[0] = 3;
        sizes[1] = 3;
        let mut figures: Vec<Figure> = (0..cells)
            .map(|i| Figure::new(vec![i.min(2)], true))
            .collect();
        figures.extend((0..totals).map(|_| Figure::new(vec![0, 1, 2], false)));
        withhold(&sizes, &mut figures, &[], 5);
        figures.last().expect("a total").shown
    }

    #[test]
    fn the_fallback_starts_only_above_the_limit_of_atoms_or_totals() {
        assert!(total_is_shown(LIMIT, 3, 1));
        assert!(!total_is_shown(LIMIT + 1, 3, 1));
        assert!(total_is_shown(3, 3, LIMIT));
        assert!(!total_is_shown(3, 3, LIMIT + 1));
        // Cells are not what is counted.
        assert!(total_is_shown(3, LIMIT + 1, 1));
    }

    #[test]
    fn a_figure_that_says_only_what_was_given_is_left_shown() {
        let mut figures = vec![
            Figure::new(vec![0, 1], false),
            Figure::new(vec![0, 1], true),
            Figure::new(vec![2], true),
        ];
        figures[0].held = Held::Given;
        withhold(&[5, 5, 20], &mut figures, &[vec![0, 1, 2]], 5);
        assert_eq!(shown(&figures), [true, true, false]);
    }

    #[test]
    fn what_a_given_total_leaves_hidden_is_left_to_the_answer_that_gave_it() {
        let mut figures = vec![Figure::new(vec![0, 1], false), Figure::new(vec![2], true)];
        figures[0].held = Held::Given;
        withhold(&[1, 2, 20], &mut figures, &[], 5);
        assert_eq!(shown(&figures), [true, true]);
    }

    #[test]
    fn a_hidden_total_hides_nothing_more() {
        let mut figures = vec![Figure::new(vec![0], false), Figure::new(vec![1], true)];
        withhold(&[3, 20], &mut figures, &[], 5);
        assert_eq!(shown(&figures), [false, true]);
    }

    #[test]
    fn the_second_figure_hidden_is_a_cell_of_the_chain_with_people_in_it() {
        // One person's cell is hidden, and the total would give it back from the cell of twenty: that one goes, not a
        // smaller cell outside the total, nor a cell of nobody inside it.
        for (sizes, total) in [([1, 20, 6], vec![0, 1]), ([1, 20, 0], vec![0, 1, 2])] {
            let mut figures = vec![
                Figure::new(vec![0], true),
                Figure::new(vec![1], true),
                Figure::new(vec![2], true),
                Figure::new(total, false),
            ];
            withhold(&sizes, &mut figures, &[], 5);
            assert_eq!(shown(&figures), [false, false, true, true], "{sizes:?}");
        }
    }
}
