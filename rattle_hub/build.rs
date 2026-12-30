fn main() {
    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/icon.ico").is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            let _ = res.compile();
        }
    }
}
