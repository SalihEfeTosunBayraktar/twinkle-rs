// Çalışan bir uygulama: pencere başlığı, küçük harfli dosya adı ve tam yol
// A running app: window title, lowercase file name and full path
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunningApp {
    pub title: String,
    pub exe: String,
    pub path: String,
}
