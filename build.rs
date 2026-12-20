fn main() {
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/traffic_limit.ico")
            .set("ProductName", "Traffic Limit")
            .set("FileDescription", "Traffic Limit")
            .set("CompanyName", "Traffic Limit");
        if std::env::var("TARGET").unwrap().ends_with("-gnu") {
            resource
                .set_windres_path("x86_64-w64-mingw32-windres")
                .set_ar_path("x86_64-w64-mingw32-ar");
        }
        resource.compile().unwrap();
    }
}
