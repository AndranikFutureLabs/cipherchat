// Windows: встраиваем иконку приложения (icon.ico) в exe.
fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../desktop/icon.ico");
        res.compile().expect("embed icon");
    }
}
