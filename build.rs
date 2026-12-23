fn main() {
    println!("cargo:rerun-if-changed=assets/nzn-trim.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/nzn-trim.ico")
            .set("ProductName", "NZN-TRIM")
            .set("FileDescription", "NZN-TRIM")
            .compile()
            .expect("compile Windows icon resource");
    }
}
