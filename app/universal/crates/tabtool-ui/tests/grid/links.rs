//! Web links in cells: the link color, Command-click and Open Link.

use egui::Modifiers;
use tabtool_core::CsvTable;
use tabtool_ui::grid::{
    GridAction, GridMenuOptions, GridOptions, GridState, MenuCommand, cell_menu,
};
use tabtool_ui::harness::kittest::Queryable;

use crate::support::GridFixture;

const URL: &str = "https://example.com/a";

fn link_table() -> CsvTable {
    CsvTable::from_rows(
        vec![
            vec![URL.into(), "plain".into()],
            vec![
                "see https://example.com".into(),
                "http://example.org".into(),
            ],
        ],
        Some(vec!["Link".into(), "Note".into()]),
        2,
    )
}

fn open(url: &str) -> GridAction {
    GridAction::OpenLink {
        url: url.to_owned(),
    }
}

fn fixture(source: &CsvTable) -> GridFixture<'_> {
    let mut fixture = GridFixture::new(
        source,
        GridState::default(),
        GridOptions::default(),
        [640.0, 400.0],
    );
    fixture.run();
    fixture
}

#[test]
fn a_link_cell_menu_puts_open_link_first() {
    let entries = cell_menu(
        &GridMenuOptions::default(),
        &Default::default(),
        2,
        2,
        Some(URL),
    );
    let labels: Vec<_> = entries.iter().map(|entry| entry.label).collect();
    assert_eq!(labels, ["Open Link", "", "Copy", "Paste", "", "Select All"]);
    assert!(entries[0].enabled);
    assert_eq!(entries[0].command, Some(MenuCommand::Run(open(URL))));
}

#[test]
fn command_click_on_a_link_opens_it_and_keeps_the_selection() {
    let source = link_table();
    let mut fixture = fixture(&source);
    fixture.get_by_label("plain").click();
    fixture.run();
    fixture.take_actions();

    fixture
        .get_by_label(URL)
        .click_modifiers(Modifiers::COMMAND);
    fixture.run();

    assert_eq!(fixture.take_actions(), [open(URL)]);
    assert_eq!(fixture.selected_rows(), [0].into_iter().collect());
    assert_eq!(
        fixture.state.borrow().focus.map(|focus| focus.column),
        Some(1),
        "the click must not move the focus to the link"
    );
}

#[test]
fn a_plain_click_on_a_link_selects_without_opening() {
    let source = link_table();
    let mut fixture = fixture(&source);

    fixture.get_by_label("http://example.org").click();
    fixture.run();

    assert!(fixture.take_actions().is_empty());
    assert_eq!(fixture.selected_rows(), [1].into_iter().collect());
}

#[test]
fn command_click_on_plain_text_toggles_the_row() {
    let source = link_table();
    let mut fixture = fixture(&source);

    fixture
        .get_by_label("see https://example.com")
        .click_modifiers(Modifiers::COMMAND);
    fixture.run();

    assert!(fixture.take_actions().is_empty());
    assert_eq!(fixture.selected_rows(), [1].into_iter().collect());
}

#[test]
fn open_link_in_the_context_menu_opens_the_clicked_cell() {
    let source = link_table();
    let mut fixture = fixture(&source);

    fixture.get_by_label("http://example.org").click_secondary();
    fixture.run();
    fixture.run();
    fixture.get_by_label("Open Link").click();
    fixture.run();

    assert_eq!(fixture.take_actions(), [open("http://example.org")]);
}

#[test]
fn a_plain_cell_menu_has_no_open_link() {
    let source = link_table();
    let mut fixture = fixture(&source);

    fixture.get_by_label("plain").click_secondary();
    fixture.run();
    fixture.run();

    fixture.get_by_label("Copy");
    assert!(fixture.query_by_label("Open Link").is_none());
}

#[test]
fn a_link_cell_is_edited_like_any_other_cell() {
    let source = link_table();
    let mut fixture = fixture(&source);

    fixture.get_by_label(URL).click();
    fixture.run();
    fixture.get_by_label(URL).click();
    fixture.run();
    fixture.run();

    assert!(fixture.take_actions().is_empty());
    let state = fixture.state.borrow();
    let editor = state
        .editing
        .as_ref()
        .expect("the link cell is being edited");
    assert_eq!((editor.row, editor.column), (0, 0));
    assert_eq!(editor.text, URL);
}
