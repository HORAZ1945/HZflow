fn main() {
    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/hzflow.ico").exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/hzflow.ico");
            let _ = res.compile();
        }
    }
}
