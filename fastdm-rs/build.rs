fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_media();
    }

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


fn embed_media() {
    use std::fmt::Write as _;
    use std::path::PathBuf;

    let mut generated = String::new();
    for (variable, constant) in [
        ("ADDM_BUNDLED_YTDLP", "YTDLP"),
        ("ADDM_BUNDLED_FFMPEG", "FFMPEG"),
        ("ADDM_BUNDLED_QJS", "QJS"),
        ("ADDM_BUNDLED_NOTICES", "NOTICES"),
    ] {
        println!("cargo:rerun-if-env-changed={variable}");
        let expression = if let Some(input) = std::env::var_os(variable) {
            let path = PathBuf::from(input).canonicalize().expect("Locate embedded runtime file");
            println!("cargo:rerun-if-changed={}", path.display());
            format!("Some(include_bytes!({:?}))", path.to_str().expect("UTF-8 runtime path"))
        } else {
            "None".into()
        };
        writeln!(generated, "pub const {constant}: Option<&[u8]> = {expression};").unwrap();
    }

    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .join("../extension");
    writeln!(generated, "pub const EXTENSION: &[(&str, &[u8])] = &[").unwrap();
    let mut dirs = vec![root.clone()];
    while let Some(dir) = dirs.pop() {
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut entries: Vec<_> = std::fs::read_dir(&dir).unwrap().map(Result::unwrap).collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file() {
                println!("cargo:rerun-if-changed={}", path.display());
                let relative = path.strip_prefix(&root).unwrap().to_str().unwrap().replace('\\', "/");
                writeln!(generated, "    ({relative:?}, include_bytes!({:?})),", path.to_str().unwrap()).unwrap();
            }
        }
    }
    generated.push_str("];\n");
    std::fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("embedded_media.rs"),
        generated,
    ).expect("Write embedded runtime manifest");
}
