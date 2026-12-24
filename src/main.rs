#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
pub mod core;
pub mod db;

use std::cell::RefCell;
use std::rc::Rc;

slint::include_modules!();

pub use slint_kit::{
    ColumnCeiling, ColumnSizing, ColumnSourceMode, ColumnVisibility, ColumnWidth, DataAlignment,
    DataSortDirection, TableColumn, TableColumnSource, TableRow,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let window = AppWindow::new()?;
    slint_kit::install(&window);

    let state = Rc::new(RefCell::new(app::AppState::new()));
    app::wire_all_callbacks(&window, state.clone());
    app::sync_all(&window, &state.borrow());

    window.run()?;
    Ok(())
}
