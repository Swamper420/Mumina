fn main() {
    // Slint's code generator only knows this environment variable, and a cargo feature cannot
    // set one, so `--features preview` does it here.
    if std::env::var_os("CARGO_FEATURE_PREVIEW").is_some() {
        #[allow(unsafe_code)] // Sound: the build script is still single-threaded.
        unsafe {
            std::env::set_var("SLINT_LIVE_PREVIEW", "1");
        }
    }
    slint_build::compile("app.slint").expect("compile Slint UI");
}
