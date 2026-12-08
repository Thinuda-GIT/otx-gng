//! Version information on otx-core.exe (Step 17): the same product name and version as the app,
//! so Windows, SignPath and antivirus scanners see one product ("OTX.GNG").
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = tauri_winres::WindowsResource::new();
    res.set("ProductName", "OTX.GNG")
        .set("FileDescription", "OTX.GNG Core service")
        .set("CompanyName", "Thinuda")
        .set("LegalCopyright", "OTX.GNG — Built and performed by Thinuda. GPL-3.0-or-later.")
        .set("OriginalFilename", "otx-core.exe");
    if let Err(e) = res.compile() {
        panic!("could not embed the version resource: {e}");
    }
}
