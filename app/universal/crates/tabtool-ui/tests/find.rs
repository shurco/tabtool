//! The find bar: Find Next and Previous, Go to Row, the status line and the
//! grid's reveal.

#[path = "document/support.rs"]
mod support;

use tabtool_core::{CsvConfiguration, Locale};
use tabtool_document::{FindField, FindStatus};
use tabtool_i18n::Language;
use tabtool_ui::find::status_text;
use tabtool_ui::harness::kittest::Queryable;

use support::{Fixture, MemoryStorage, loaded};

const CSV: &[u8] = b"name,kind\napple,fruit\ncarrot,veg\napricot,fruit\n";

fn fixture() -> Fixture {
    let configuration = CsvConfiguration {
        first_row_as_header: true,
        ..CsvConfiguration::default()
    };
    let storage = MemoryStorage::new(CSV);
    Fixture::new(
        loaded(&storage, configuration),
        MemoryStorage::new(CSV),
        Default::default(),
    )
}

fn open(field: FindField) -> Fixture {
    let mut fixture = fixture();
    fixture.with_document_mut(|document| document.show_find(field));
    fixture.run();
    fixture.run();
    fixture
}

fn type_into(fixture: &mut Fixture, label: &str, text: &str) {
    fixture.get_by_label(label).focus();
    fixture.run();
    fixture.get_by_label(label).type_text(text);
    fixture.run();
}

fn selected_rows(fixture: &Fixture) -> Vec<usize> {
    fixture.with_document(|document| document.selection().rows.iter().copied().collect())
}

#[test]
fn return_finds_the_next_match_and_the_grid_reveals_it() {
    let mut fixture = open(FindField::Find);
    type_into(&mut fixture, "Find", "ap");

    fixture.key_press(egui::Key::Enter);
    fixture.run();
    assert_eq!(selected_rows(&fixture), [0]);
    assert_eq!(fixture.grid().selection.rows, [0].into_iter().collect());

    fixture.key_press(egui::Key::Enter);
    fixture.run();
    assert_eq!(selected_rows(&fixture), [2]);
    let grid = fixture.grid();
    assert_eq!(grid.selection.rows, [2].into_iter().collect());
    assert_eq!(
        grid.focus.map(|focus| (focus.row, focus.column)),
        Some((2, 0))
    );
    assert_eq!(
        Some(grid.revealed),
        fixture.with_document(|document| document.find().reveal().map(|reveal| reveal.id))
    );
}

#[test]
fn previous_and_next_buttons_walk_the_matches() {
    let mut fixture = open(FindField::Find);
    type_into(&mut fixture, "Find", "fruit");

    fixture.get_by_label("Previous").click();
    fixture.run();
    assert_eq!(selected_rows(&fixture), [2]);
    fixture.get_by_label("Previous").click();
    fixture.run();
    assert_eq!(selected_rows(&fixture), [0]);
    fixture.get_by_label("Next").click();
    fixture.run();
    assert_eq!(selected_rows(&fixture), [2]);
}

#[test]
fn a_missing_query_reports_not_found() {
    let mut fixture = open(FindField::Find);
    type_into(&mut fixture, "Find", "zzz");

    fixture.get_by_label("Next").click();
    fixture.run();

    assert!(fixture.query_by_label("Not found").is_some());
}

#[test]
fn go_to_row_selects_the_row_or_explains_why_not() {
    let mut fixture = open(FindField::Row);
    type_into(&mut fixture, "Row", "3");
    fixture.get_by_label("Go").click();
    fixture.run();
    assert_eq!(selected_rows(&fixture), [2]);

    fixture.with_document_mut(|document| document.find_mut().row_text.clear());
    fixture.run();
    type_into(&mut fixture, "Row", "9");
    fixture.get_by_label("Go").click();
    fixture.run();
    assert!(fixture.query_by_label("Enter a row from 1 to 3.").is_some());
}

#[test]
fn done_closes_the_bar() {
    let mut fixture = open(FindField::Find);
    assert!(fixture.query_by_label("Find").is_some());

    fixture.get_by_label("Done").click();
    fixture.run();

    assert!(fixture.query_by_label("Go").is_none());
    assert!(!fixture.with_document(|document| document.find().is_bar_visible()));
}

#[test]
fn a_narrow_bar_still_shows_every_control() {
    let configuration = CsvConfiguration::default();
    let storage = MemoryStorage::new(CSV);
    let mut fixture = Fixture::sized(
        loaded(&storage, configuration),
        MemoryStorage::new(CSV),
        Default::default(),
        [380.0, 500.0],
    );
    fixture.with_document_mut(|document| document.show_find(FindField::Find));
    fixture.run();

    for label in ["Find", "Previous", "Next", "Row", "Go", "Done"] {
        assert!(fixture.query_by_label(label).is_some(), "{label} is shown");
    }
}

#[test]
fn status_texts_use_the_catalog_and_grouped_numbers() {
    let locale = Locale::try_from_str("en").expect("locale");
    let text = |status| status_text(Language::En, &locale, status);

    assert_eq!(text(FindStatus::Searching(0.42)), "Searching… 42%");
    assert_eq!(text(FindStatus::NotFound), "Not found");
    assert_eq!(
        text(FindStatus::RowNotIndexed(1_234_567)),
        "Row 1,234,567 is not indexed yet."
    );
    assert_eq!(
        text(FindStatus::RowOutOfRange(13_600_000)),
        "Enter a row from 1 to 13,600,000."
    );
    assert_eq!(
        text(FindStatus::RowHidden(7)),
        "Row 7 is hidden by the filter."
    );
    assert_eq!(
        status_text(
            Language::De,
            &Locale::try_from_str("de").expect("locale"),
            FindStatus::NotFound
        ),
        "Nicht gefunden"
    );
}
