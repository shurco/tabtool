//! Find and Go to Row on in-memory and large documents.

mod support;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use support::{Fixture, open_without_header};
use tabtool_core::{CellPosition, CsvConfiguration, FilterCriterion, FilterOperator};
use tabtool_document::{Document, FindField, FindStatus, GridSelection};

fn loaded(csv: &str) -> Document {
    let configuration = CsvConfiguration::default();
    let mut document = Document::new(configuration.clone());
    document
        .load_from_bytes(csv.as_bytes(), None, Some(configuration), false)
        .expect("load the fixture");
    document
}

/// The Swift `CellFinderTests` table.
fn apples() -> Document {
    loaded("apple,x\nb,Apple pie\nc,d\nAPPLE,e")
}

fn cell(row: usize, column: usize) -> Option<CellPosition> {
    Some(CellPosition { row, column })
}

fn selected_rows(document: &Document) -> Vec<usize> {
    document.selection().rows.iter().copied().collect()
}

fn select_rows(document: &mut Document, rows: impl IntoIterator<Item = usize>) {
    *document.selection_mut() = GridSelection {
        rows: rows.into_iter().collect(),
        columns: BTreeSet::new(),
    };
}

/// Filters on "column `column` contains `value`".
fn filter_contains(document: &mut Document, column: usize, value: &str) {
    let id = document.row_source().expect("source").column_ids()[column];
    document.row_filter_mut().criteria = vec![FilterCriterion {
        id: 1,
        is_enabled: true,
        column_id: Some(id),
        op: FilterOperator::Contains,
        value: value.to_owned(),
    }];
    document.apply_all_filters();
}

/// Polls until the background filter and find have landed.
fn settle(document: &mut Document) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        document.poll_large_indexing();
        let searching = matches!(document.find().status(), Some(FindStatus::Searching(_)));
        if !searching && document.filter_progress().is_none() {
            return;
        }
        assert!(Instant::now() < deadline, "the scans finish");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn find_next_walks_the_cells_in_reading_order_and_wraps() {
    let mut document = apples();
    document.set_find_query("apple");

    let mut found = Vec::new();
    for _ in 0..4 {
        document.find_next();
        found.push(document.find().last_match());
    }

    assert_eq!(found, vec![cell(0, 0), cell(1, 1), cell(3, 0), cell(0, 0)]);
    assert_eq!(selected_rows(&document), vec![0]);
    assert_eq!(document.find().status(), None);
}

#[test]
fn find_previous_walks_backwards() {
    let mut document = apples();
    document.set_find_query("APPLE");

    document.find_previous();
    assert_eq!(document.find().last_match(), cell(3, 0));
    document.find_previous();
    assert_eq!(document.find().last_match(), cell(1, 1));
}

#[test]
fn every_match_requests_a_new_reveal() {
    let mut document = apples();
    document.set_find_query("apple");

    document.find_next();
    let first = document.find().reveal().expect("a reveal request");
    document.find_next();
    let second = document.find().reveal().expect("a reveal request");

    assert_eq!(Some(first.position), cell(0, 0));
    assert_eq!(Some(second.position), cell(1, 1));
    assert!(second.id > first.id);
}

#[test]
fn find_starts_at_the_selected_row_unless_it_is_the_last_match() {
    let mut document = apples();
    document.set_find_query("apple");
    select_rows(&mut document, [2]);

    document.find_next();
    assert_eq!(document.find().last_match(), cell(3, 0));

    select_rows(&mut document, [1]);
    document.find_next();
    assert_eq!(document.find().last_match(), cell(1, 1));

    select_rows(&mut document, [1]);
    document.find_previous();
    assert_eq!(document.find().last_match(), cell(0, 0));
}

#[test]
fn find_skips_rows_the_filter_hides() {
    let mut document = apples();
    filter_contains(&mut document, 1, "e");
    document.set_find_query("apple");

    document.find_next();
    assert_eq!(document.find().last_match(), cell(1, 1));
    document.find_next();
    assert_eq!(document.find().last_match(), cell(3, 0));
    document.find_next();
    assert_eq!(document.find().last_match(), cell(1, 1));
}

#[test]
fn a_missing_query_reports_not_found_and_an_empty_query_does_nothing() {
    let mut document = apples();
    document.find_next();
    assert_eq!(document.find().status(), None);
    assert_eq!(document.find().reveal(), None);

    document.set_find_query("zzz");
    document.find_next();
    assert_eq!(document.find().status(), Some(FindStatus::NotFound));
}

#[test]
fn changing_the_query_forgets_the_match_and_the_status() {
    let mut document = apples();
    document.set_find_query("zzz");
    document.find_next();
    document.set_find_query("apple");
    document.find_next();
    assert_eq!(document.find().last_match(), cell(0, 0));

    document.set_find_query("pie");

    assert_eq!(document.find().last_match(), None);
    assert_eq!(document.find().status(), None);
}

#[test]
fn find_state_is_not_an_edit() {
    let mut document = apples();
    let revision = document.revision();
    document.show_find(FindField::Find);
    document.set_find_query("apple");
    document.find_next();
    document.go_to_row("2");

    assert_eq!(document.revision(), revision);
    assert!(!document.can_undo());
}

#[test]
fn the_bar_opens_on_the_requested_field_and_closes() {
    let mut document = apples();
    assert!(document.can_find());

    document.show_find(FindField::Row);
    assert!(document.find().is_bar_visible());
    assert_eq!(document.find().focus, Some(FindField::Row));

    document.close_find();
    assert!(!document.find().is_bar_visible());
}

#[test]
fn go_to_row_selects_and_reveals_the_numbered_row() {
    let mut document = apples();
    document.selection_mut().columns = BTreeSet::from([1]);

    document.go_to_row(" 3 ");

    assert_eq!(selected_rows(&document), vec![2]);
    assert!(document.selection().columns.is_empty());
    assert_eq!(
        document.find().reveal().map(|reveal| reveal.position),
        cell(2, 1)
    );
    assert_eq!(document.find().status(), None);
}

#[test]
fn go_to_row_reports_numbers_outside_the_table() {
    let mut document = apples();
    for text in ["0", "5", "-1"] {
        document.go_to_row(text);
        assert_eq!(
            document.find().status(),
            Some(FindStatus::RowOutOfRange(4)),
            "{text:?}"
        );
    }
    assert_eq!(document.find().reveal(), None);

    document.go_to_row("two");
    assert_eq!(document.find().status(), Some(FindStatus::RowOutOfRange(4)));
    assert_eq!(document.find().reveal(), None);
}

#[test]
fn go_to_row_reports_a_row_the_filter_hides() {
    let mut document = apples();
    filter_contains(&mut document, 1, "e");

    document.go_to_row("1");
    assert_eq!(document.find().status(), Some(FindStatus::RowHidden(1)));

    document.go_to_row("2");
    assert_eq!(selected_rows(&document), vec![1]);
    assert_eq!(document.find().status(), None);
}

#[test]
fn a_large_find_runs_in_the_background_and_sees_edits() {
    let fixture = Fixture::new();
    let mut document = open_without_header(&fixture.csv(3_000));
    document
        .set_large_cell("needle", 2_500, 0)
        .expect("edit an indexed cell");
    document.set_find_query("NEEDLE");

    document.find_next();
    settle(&mut document);
    assert_eq!(document.find().last_match(), cell(2_500, 0));

    document
        .set_large_cell("needle", 10, 2)
        .expect("edit an indexed cell");
    document.find_next();
    settle(&mut document);
    assert_eq!(document.find().last_match(), cell(10, 2));

    document.find_previous();
    settle(&mut document);
    assert_eq!(document.find().last_match(), cell(2_500, 0));
    assert_eq!(selected_rows(&document), vec![2_500]);
}

#[test]
fn a_large_find_follows_the_filter() {
    let fixture = Fixture::new();
    let mut document = open_without_header(&fixture.csv(300));
    filter_contains(&mut document, 1, "v3");
    settle(&mut document);
    document.set_find_query("q 1");

    document.find_next();
    settle(&mut document);

    // Rows 10..=19 hold "q 1x"; the first one with v3 is row 10.
    assert_eq!(document.find().last_match(), cell(10, 2));
}

#[test]
fn a_large_find_reports_not_found() {
    let fixture = Fixture::new();
    let mut document = open_without_header(&fixture.csv(300));
    document.set_find_query("zzz");

    document.find_next();
    settle(&mut document);

    assert_eq!(document.find().status(), Some(FindStatus::NotFound));
}

#[test]
fn a_query_change_or_closing_the_bar_cancels_a_large_find() {
    let fixture = Fixture::new();
    let mut document = open_without_header(&fixture.large_csv(100_000));
    document.set_find_query("zzz");

    document.find_next();
    document.set_find_query("yyy");
    std::thread::sleep(Duration::from_millis(20));
    document.poll_large_indexing();
    assert_eq!(document.find().status(), None);

    document.find_next();
    document.close_find();
    std::thread::sleep(Duration::from_millis(20));
    document.poll_large_indexing();
    assert_eq!(document.find().status(), None);
}

#[test]
fn a_save_re_runs_the_filter_it_interrupted() {
    let fixture = Fixture::new();
    let mut document = open_without_header(&fixture.large_csv(100_000));
    filter_contains(&mut document, 1, "v3");
    assert!(document.filter_progress().is_some());

    document.save_large_blocking(None).expect("save");
    settle(&mut document);

    let rows = document
        .row_filter()
        .visible_rows
        .clone()
        .expect("filtered rows");
    assert_eq!(rows.len(), 100_000 / 7 + 1);
    assert!(rows.iter().all(|row| row % 7 == 3));
}
