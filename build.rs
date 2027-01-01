fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        let windows = std::env::var("SystemRoot").unwrap();
        println!("cargo:rustc-link-arg={windows}\\System32\\winsqlite3.dll");
    }
}
