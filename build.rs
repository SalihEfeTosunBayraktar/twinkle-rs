//! Windows uygulama kaynaklarını (.ico ve sürüm bilgisi) derleme sırasında gömer.
//! Embeds Windows executable resources (.ico and version metadata) at build time.

const ICON_PATH: &str = "assets/twinkle-rs.ico";
const PRODUCT_NAME: &str = "twinkle-rs";
const FILE_DESCRIPTION: &str = "Native Windows display brightness & contrast controller";

fn main() {
    // Yalnızca Windows hedeflerinde ikon ve sürüm kaynağını göm / Embed icon and metadata only for Windows targets
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }

    println!("cargo:rerun-if-changed={ICON_PATH}");
    embed_windows_resources();
}

#[cfg(windows)]
fn embed_windows_resources() {
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(ICON_PATH);
    resource.set("ProductName", PRODUCT_NAME);
    resource.set("FileDescription", FILE_DESCRIPTION);

    if let Err(err) = resource.compile() {
        panic!("Windows kaynak derlemesi başarısız / Failed to compile Windows resources: {err}");
    }
}

#[cfg(not(windows))]
fn embed_windows_resources() {
    // Windows dışı derleme ortamında kaynak gömme atlanır / Resource embedding is skipped on non-Windows hosts
}
