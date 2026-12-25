#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
pub mod core;
pub mod db;

use std::cell::RefCell;
use std::rc::Rc;

slint::include_modules!();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSortDirection {
    None,
    Ascending,
    Descending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnSizing {
    Flex,
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnCeiling {
    Unbounded,
    Bounded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnSourceMode {
    Position,
    Model,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnVisibility {
    Visible,
    Hidden,
}

#[derive(Clone, Debug)]
pub struct ColumnWidth {
    pub sizing: ColumnSizing,
    pub basis: f32,
    pub minimum: f32,
    pub ceiling: ColumnCeiling,
    pub maximum: f32,
    pub resizable: bool,
}

#[derive(Clone, Debug)]
pub struct TableColumnSource {
    pub mode: ColumnSourceMode,
    pub index: i32,
}

#[derive(Clone, Debug)]
pub struct TableColumn {
    pub token: i32,
    pub label: slint::SharedString,
    pub sortable: bool,
    pub sort: DataSortDirection,
    pub alignment: DataAlignment,
    pub width: ColumnWidth,
    pub source: TableColumnSource,
    pub visibility: ColumnVisibility,
}

#[derive(Clone, Debug)]
pub struct TableRow {
    pub token: i32,
    pub cells: slint::ModelRc<slint::SharedString>,
    pub content: slint::ModelRc<slint::SharedString>,
    pub selected: bool,
    pub disabled: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = AppWindow::new()?;
    slint_kit::install(&window);

    let state = Rc::new(RefCell::new(app::AppState::new()));
    app::wire_all_callbacks(&window, state.clone());
    app::sync_all(&window, &state.borrow());

    window.run()?;
    Ok(())
}
