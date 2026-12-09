//! 建置腳本：cargo 編譯 app **之前**先執行這支程式（不會進到 amo.exe 裡）。
//!
//! 目前只做一件事：編給 Windows 時，把圖標和「檔案描述」嵌進 amo.exe，
//! 檔案總管、工作管理員看到的就是我們的圖標和中文名稱。
//! macOS 的圖標由 cargo-bundle 處理（見 Cargo.toml 的 `[package.metadata.bundle]`）。

const ICON: &str = "../../assets/icon/amo.ico";

fn main() {
    // 只有這些檔案改了才重跑；沒寫的話，crate 裡任何檔案改了都會重跑
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");

    // build.rs 跑在「編譯的那台電腦」上，所以不能用 #[cfg(windows)] 判斷；
    // 要看 cargo 告訴我們的「編出來的程式要給哪個系統」。
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon(ICON)
            .set("FileDescription", "資產管理總覽")
            .set("ProductName", "資產管理總覽");
        // 失敗代表少了 Windows 的資源編譯器（rc.exe），讓建置直接失敗並說明原因
        resource
            .compile()
            .expect("嵌入 Windows 圖標失敗：需要 Visual Studio Build Tools 附的 rc.exe");
    }
}
