fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");

    let ico = std::path::Path::new("assets/app.ico");
    if !ico.exists() {
        return;
    }

    let out_dir = std::env::var("OUT_DIR").unwrap();
    let out = std::path::Path::new(&out_dir);
    let rc_path = out.join("app.rc");
    let res_path = out.join("app.res");
    let ico_abs = std::fs::canonicalize(ico).unwrap_or_else(|_| ico.to_path_buf());
    let ico_escaped = ico_abs
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/");

    let version = concat!(env!("CARGO_PKG_VERSION"), ".0");
    let version_parts = version.replace('.', ",");
    let rc_content = format!(
        r#"1 ICON "{ico_escaped}"
1 VERSIONINFO
FILEVERSION {version_parts}
PRODUCTVERSION {version_parts}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "DR.AD (AD Studio) - AboElsid\0"
            VALUE "FileDescription", "AD-DM - Native Windows Download Manager\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "InternalName", "AD-DM\0"
            VALUE "LegalCopyright", "Copyright (C) 2026 DR.AD (AD Studio) - AboElsid | discord.gg/QJC8KWZ6F6\0"
            VALUE "OriginalFilename", "AD-DM.exe\0"
            VALUE "ProductName", "AD-DM\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    if std::fs::write(&rc_path, rc_content).is_ok() {
        let status = std::process::Command::new("windres")
            .args([rc_path.to_str().unwrap(), "-O", "coff", "-o", res_path.to_str().unwrap()])
            .status();
        if matches!(status, Ok(s) if s.success()) {
            println!("cargo:rustc-link-arg={}", res_path.display());
        }
    }
}
