fn main() {
    println!("cargo:rerun-if-env-changed=APP_VERSION");
    let version =
        std::env::var("APP_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
    println!("cargo:rustc-env=APP_VERSION={version}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("favicon.ico");
        res.set("FileDescription", "MulderConfig");
        res.set("FileVersion", &format!("{version}.0"));
        res.set("ProductName", "MulderConfig");
        res.set("ProductVersion", &version);

        // Pack version into 4×u16 quad for VS_FIXEDFILEINFO binary fields
        let quad = version
            .splitn(4, '.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .zip([48u64, 32, 16, 0])
            .fold(0, |acc, (v, shift)| acc | (v << shift));
        res.set_version_info(winres::VersionInfo::FILEVERSION, quad);
        res.set_version_info(winres::VersionInfo::PRODUCTVERSION, quad);

        res.compile().expect("Failed to compile Windows resources");
    }
}
