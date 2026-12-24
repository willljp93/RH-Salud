use std::collections::HashMap;

fn main() {
    let config = slint_build::CompilerConfiguration::new().with_library_paths(HashMap::from([(
        "slintplot".into(),
        slintplot::library_path(),
    )]));
    slint_build::compile_with_config("ui/app.slint", config).expect("compilar la interfaz Slint");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/rh-salud.ico", "1");
        res.set("ProductName", "RH Salud");
        res.set("FileDescription", "RH Salud: plantilla y nómina de salud");
        res.set("LegalCopyright", "© 2026 William Jiménez Puentes");
        println!("cargo:rerun-if-changed=assets/rh-salud.ico");
        res.compile().expect("incrustar icono de Windows");
    }
}
