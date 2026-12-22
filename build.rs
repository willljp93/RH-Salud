fn main() {
    slint_build::compile("ui/app.slint").expect("compilar la interfaz Slint");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/rh-salud.ico");
        res.set("ProductName", "RH Salud");
        res.set("FileDescription", "RH Salud: plantilla y nómina de salud");
        res.set("LegalCopyright", "© 2026 William Jiménez Puentes");
        println!("cargo:rerun-if-changed=assets/rh-salud.ico");
        res.compile().expect("incrustar icono de Windows");
    }
}
