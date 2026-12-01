//! The touch find bar: overflow entries, native field edits, buttons and the
//! grid reveal.

use tabtool_document::FindField;
use tabtool_ui::mobile::{MobileEditTarget, OverflowItem, TouchTextInputOutcome};

use crate::support::{self, EditorFixture};

fn with_bar(field: FindField) -> EditorFixture {
    let mut document = support::small_document();
    document.show_find(field);
    let mut fixture = EditorFixture::phone(document);
    fixture.run();
    fixture
}

fn selected_rows(fixture: &EditorFixture) -> Vec<usize> {
    fixture
        .document
        .borrow()
        .selection()
        .rows
        .iter()
        .copied()
        .collect()
}

#[test]
fn the_overflow_offers_find_and_go_to_row() {
    let mut fixture = EditorFixture::phone(support::small_document());
    fixture.run();
    fixture.click("More");
    assert!(fixture.has_label("Find…"));
    fixture.click("Go to Row…");

    assert_eq!(
        fixture.take_response().toolbar.overflow,
        Some(OverflowItem::GoToRow)
    );
}

#[test]
fn a_committed_query_finds_the_first_match_and_reveals_it() {
    let mut fixture = with_bar(FindField::Find);
    fixture.click("Find");
    assert_eq!(
        fixture.edit_target(),
        Some(MobileEditTarget::Find(FindField::Find))
    );
    assert_eq!(
        fixture.input.request().map(|request| request.text),
        Some(String::new())
    );

    fixture
        .input
        .finish(TouchTextInputOutcome::Committed("bob".to_owned()));
    fixture.run();
    fixture.run();

    assert_eq!(fixture.document.borrow().find().query(), "bob");
    assert_eq!(selected_rows(&fixture), [1]);
    assert_eq!(fixture.selection().rows, [1].into_iter().collect());
    let state = fixture.state.borrow();
    assert_eq!(
        state.focus.map(|focus| (focus.row, focus.column)),
        Some((1, 0))
    );
}

#[test]
fn next_commits_the_open_field_first_and_searches_once() {
    let mut fixture = with_bar(FindField::Find);
    fixture.click("Find");
    fixture.input.set_draft("a");

    fixture.click("Next");
    fixture.run();
    fixture.run();

    assert_eq!(fixture.document.borrow().find().query(), "a");
    assert_eq!(
        fixture
            .document
            .borrow()
            .find()
            .last_match()
            .map(|cell| cell.row),
        Some(0),
        "one search from the top lands on Alice"
    );
    assert_eq!(fixture.edit_target(), None);
}

#[test]
fn the_row_field_goes_to_the_row() {
    let mut fixture = with_bar(FindField::Row);
    fixture.click("Row");
    fixture
        .input
        .finish(TouchTextInputOutcome::Committed("3".to_owned()));
    fixture.run();
    fixture.run();

    assert_eq!(selected_rows(&fixture), [2]);

    fixture.click("Row");
    fixture
        .input
        .finish(TouchTextInputOutcome::Committed("9".to_owned()));
    fixture.run();
    fixture.run();
    assert!(fixture.has_label("Enter a row from 1 to 3."));
}

#[test]
fn done_hides_the_bar() {
    let mut fixture = with_bar(FindField::Find);
    assert!(fixture.has_label("Go"));

    fixture.click("Done");

    assert!(!fixture.has_label("Go"));
    assert!(!fixture.document.borrow().find().is_bar_visible());
}
