mod core;

slint::include_modules!();

fn build_label() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match option_env!("RH_BUILD_LABEL") {
        Some(label) if !label.trim().is_empty() => {
            format!("RH Salud v{version} · {}", label.trim())
        }
        _ => format!("RH Salud v{version} · build local"),
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    ui.set_build_label(build_label().into());
    ui.set_payroll_label(core::format_cents(24_929_000).into());
    ui.run()
}
