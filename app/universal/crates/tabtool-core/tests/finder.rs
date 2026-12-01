//! Ports of the Apple `CellFinderTests` suite. The large-file case lives in
//! `tabtool-large`'s source tests.

use tabtool_core::{CellFinder, CellPosition, CsvTable, FindOutcome};

fn table() -> CsvTable {
    let rows = [
        ["apple", "x"],
        ["b", "Apple pie"],
        ["c", "d"],
        ["APPLE", "e"],
    ]
    .iter()
    .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
    .collect();
    CsvTable::from_rows(rows, None, 2)
}

fn find_in(
    query: &str,
    rows: Option<&[usize]>,
    after: Option<CellPosition>,
    forward: bool,
) -> FindOutcome {
    CellFinder::find(query, &table(), rows, after, forward, |_| false)
}

fn find(after: Option<CellPosition>, forward: bool) -> FindOutcome {
    find_in("apple", None, after, forward)
}

fn at(row: usize, column: usize) -> FindOutcome {
    FindOutcome::Found(CellPosition { row, column })
}

fn cell(row: usize, column: usize) -> Option<CellPosition> {
    Some(CellPosition { row, column })
}

#[test]
fn finds_from_the_top_without_a_start() {
    assert_eq!(find(None, true), at(0, 0));
    assert_eq!(find(None, false), at(3, 0));
}

#[test]
fn finds_the_next_cell_in_reading_order_and_wraps() {
    assert_eq!(find(cell(0, 0), true), at(1, 1));
    assert_eq!(find(cell(1, 1), true), at(3, 0));
    assert_eq!(find(cell(3, 0), true), at(0, 0));
}

#[test]
fn finds_backwards() {
    assert_eq!(find(cell(3, 0), false), at(1, 1));
    assert_eq!(find(cell(0, 0), false), at(3, 0));
}

#[test]
fn a_single_match_finds_itself_again() {
    assert_eq!(find_in("pie", None, cell(1, 1), true), at(1, 1));
    assert_eq!(find_in("pie", None, cell(1, 1), false), at(1, 1));
}

#[test]
fn searches_only_shown_rows() {
    assert_eq!(
        find_in("apple", Some(&[0, 2, 3]), cell(0, 0), true),
        at(3, 0)
    );
    assert_eq!(
        find_in("apple", Some(&[2]), None, true),
        FindOutcome::NotFound
    );
}

#[test]
fn a_hidden_start_row_starts_at_the_next_shown_row() {
    assert_eq!(find_in("apple", Some(&[0, 3]), cell(1, 1), true), at(3, 0));
    assert_eq!(find_in("apple", Some(&[0, 3]), cell(2, 0), false), at(0, 0));
}

#[test]
fn an_empty_query_or_missing_text_finds_nothing() {
    assert_eq!(find_in("", None, None, true), FindOutcome::NotFound);
    assert_eq!(find_in("zzz", None, None, true), FindOutcome::NotFound);
}

#[test]
fn find_stops_when_asked() {
    assert_eq!(
        CellFinder::find("zzz", &table(), None, None, true, |_| true),
        FindOutcome::Stopped
    );
}

#[test]
fn find_reports_every_row_checked_at_the_end() {
    let mut checks = Vec::new();
    let outcome = CellFinder::find("zzz", &table(), None, None, true, |checked| {
        checks.push(checked);
        false
    });
    assert_eq!(outcome, FindOutcome::NotFound);
    // The start row is checked twice: its cells after the start, then before.
    assert_eq!(checks, vec![0, 5]);
}

#[test]
fn cells_of_rows_reads_each_cell_and_pads_invalid_rows() {
    let table = table();
    assert_eq!(
        tabtool_core::RowSource::cells_of_rows(&table, &[1, 9]),
        vec![
            vec!["b".to_owned(), "Apple pie".to_owned()],
            vec![String::new(), String::new()]
        ]
    );
}
