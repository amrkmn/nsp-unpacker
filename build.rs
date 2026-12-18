fn main() {
    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        println!("cargo:rerun-if-changed=assets/windows/nsp-unpacker.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/windows/nsp-unpacker.ico");
        res.compile()
            .expect("failed to compile Windows icon resource");
    }
}
