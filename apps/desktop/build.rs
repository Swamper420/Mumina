fn main() {
    slint_build::compile("ui/app.slint").expect("compile Slint UI");

    // Embed the app icon and version info into the Windows executable (Explorer, taskbar,
    // installer shortcuts). The window icon itself is set in `ui/app.slint`.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/icon.ico");
        res.set("ProductName", "Mumina");
        res.set("FileDescription", "Mumina");
        res.compile().expect("embed Windows resources");
    }
}
