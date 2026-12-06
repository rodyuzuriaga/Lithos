fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../src-tauri/icons/icon.ico");
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon("../../src-tauri/icons/icon.ico");
        res.set("ProductName", "Lithos Setup");
        res.set("FileDescription", "Lithos Installer");
        res.set("CompanyName", "Rody Uzuriaga");
        res.compile().expect("failed to compile Windows resources");
    }
}
