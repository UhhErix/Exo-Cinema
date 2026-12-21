use std::path::PathBuf;

struct ExeResourceSpec<'a> {
    bin: &'a str,
    file_description: &'a str,
    internal_name: &'a str,
    original_filename: &'a str,
    manifest_name: &'a str,
    dpi_aware: bool,
}

fn embed_exe_resources(specs: &[ExeResourceSpec<'_>]) {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    let Ok(out_dir) = std::env::var("OUT_DIR") else {
        return;
    };
    let helper_path = PathBuf::from(&manifest_dir)
        .join("..")
        .join("..")
        .join("build_res.rs");
    println!("cargo:rerun-if-changed={}", helper_path.display());

    let repo_root = PathBuf::from(&manifest_dir)
        .join("..")
        .join("..")
        .join("..");
    let ico_path = repo_root
        .join("src")
        .join("ExoCinema")
        .join("Assets")
        .join("ExoCinema.ico");
    let version_path = repo_root.join("VERSION");
    println!("cargo:rerun-if-changed={}", ico_path.display());
    println!("cargo:rerun-if-changed={}", version_path.display());

    let Ok(ico_bytes) = std::fs::read(&ico_path) else {
        println!(
            "cargo:warning=missing icon at {}, skipping Win32 resource embedding",
            ico_path.display()
        );
        return;
    };
    let version_raw = std::fs::read_to_string(&version_path).unwrap_or_else(|_| "0.0.0".into());
    let version_text = version_raw.trim();
    let version_parts = parse_version_parts(version_text);
    let file_version = format!(
        "{}.{}.{}.{}",
        version_parts[0], version_parts[1], version_parts[2], version_parts[3]
    );

    let out_dir_path = PathBuf::from(out_dir);
    for spec in specs {
        let Some(res_bytes) =
            build_exe_res(&ico_bytes, spec, version_parts, &file_version, version_text)
        else {
            continue;
        };
        let res_path = out_dir_path.join(format!("{}-win32.res", spec.bin));
        std::fs::write(&res_path, res_bytes)
            .unwrap_or_else(|e| panic!("failed to write {}: {e}", res_path.display()));
        println!(
            "cargo:rustc-link-arg-bin={}={}",
            spec.bin,
            res_path.display()
        );
        println!("cargo:rustc-link-arg-bin={}=/MANIFEST:NO", spec.bin);
    }
}

fn parse_version_parts(version: &str) -> [u16; 4] {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut parts = [0u16; 4];
    for (idx, seg) in core.split('.').take(4).enumerate() {
        parts[idx] = seg.parse::<u16>().unwrap_or(0);
    }
    parts
}

fn build_exe_res(
    ico: &[u8],
    spec: &ExeResourceSpec<'_>,
    version_parts: [u16; 4],
    file_version: &str,
    product_version: &str,
) -> Option<Vec<u8>> {
    if ico.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    if reserved != 0 || ico_type != 1 || count == 0 || ico.len() < 6 + count * 16 {
        return None;
    }

    let mut res = Vec::with_capacity(ico.len() + 2048);
    push_res_record(&mut res, 0, 0, 0, 0, &[]);

    let mut group = Vec::with_capacity(6 + count * 14);
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(count as u16).to_le_bytes());

    for i in 0..count {
        let entry_off = 6 + i * 16;
        let entry = &ico[entry_off..entry_off + 16];
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let end = offset.checked_add(size)?;
        if size == 0 || end > ico.len() {
            return None;
        }
        let icon_id = u16::try_from(i + 1).ok()?;
        push_res_record(&mut res, 3, icon_id, 0x1030, 0x0409, &ico[offset..end]);

        group.extend_from_slice(&entry[0..12]);
        group.extend_from_slice(&icon_id.to_le_bytes());
    }

    push_res_record(&mut res, 14, 1, 0x1030, 0x0409, &group);

    let version_info = build_version_info(spec, version_parts, file_version, product_version);
    push_res_record(&mut res, 16, 1, 0x0030, 0x0409, &version_info);

    let manifest_xml = build_manifest_xml(spec.manifest_name, spec.dpi_aware);
    push_res_record(&mut res, 24, 1, 0x0030, 0x0409, manifest_xml.as_bytes());

    Some(res)
}

fn build_version_info(
    spec: &ExeResourceSpec<'_>,
    version_parts: [u16; 4],
    file_version: &str,
    product_version: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(1024);
    let ver_ms = (u32::from(version_parts[0]) << 16) | u32::from(version_parts[1]);
    let ver_ls = (u32::from(version_parts[2]) << 16) | u32::from(version_parts[3]);

    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&52u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    push_wide_z(&mut out, "VS_VERSION_INFO");
    pad4(&mut out);

    for word in [
        0xFEEF_04BDu32,
        0x0001_0000u32,
        ver_ms,
        ver_ls,
        ver_ms,
        ver_ls,
        0x0000_003Fu32,
        0u32,
        0x0004_0004u32,
        0x0000_0001u32,
        0u32,
        0u32,
        0u32,
    ] {
        out.extend_from_slice(&word.to_le_bytes());
    }

    pad4(&mut out);
    let sfi_start = out.len();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    push_wide_z(&mut out, "StringFileInfo");
    pad4(&mut out);

    let st_start = out.len();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    push_wide_z(&mut out, "040904B0");
    pad4(&mut out);

    let entries = [
        ("CompanyName", "Exo"),
        ("FileDescription", spec.file_description),
        ("FileVersion", file_version),
        ("InternalName", spec.internal_name),
        ("LegalCopyright", "Copyright (c) 2026 Erix (UhhErix)"),
        ("OriginalFilename", spec.original_filename),
        ("ProductName", "Exo Cinema"),
        ("ProductVersion", product_version),
    ];
    for (k, v) in entries {
        push_version_string(&mut out, k, v);
    }

    let st_len = (out.len() - st_start) as u16;
    write_u16_at(&mut out, st_start, st_len);
    let sfi_len = (out.len() - sfi_start) as u16;
    write_u16_at(&mut out, sfi_start, sfi_len);

    pad4(&mut out);
    let vfi_start = out.len();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    push_wide_z(&mut out, "VarFileInfo");
    pad4(&mut out);

    let var_start = out.len();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    push_wide_z(&mut out, "Translation");
    pad4(&mut out);
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0x04B0u16.to_le_bytes());

    let var_len = (out.len() - var_start) as u16;
    write_u16_at(&mut out, var_start, var_len);
    let vfi_len = (out.len() - vfi_start) as u16;
    write_u16_at(&mut out, vfi_start, vfi_len);

    let total_len = out.len() as u16;
    write_u16_at(&mut out, 0, total_len);
    out
}

fn push_version_string(out: &mut Vec<u8>, key: &str, value: &str) {
    pad4(out);
    let start = out.len();
    let value_units: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(value_units.len() as u16).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    push_wide_z(out, key);
    pad4(out);
    for unit in value_units {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    let len = (out.len() - start) as u16;
    write_u16_at(out, start, len);
}

fn build_manifest_xml(name: &str, dpi_aware: bool) -> String {
    let dpi_block = if dpi_aware {
        concat!(
            "      <dpiAware xmlns=\"http://schemas.microsoft.com/SMI/2005/WindowsSettings\">true/pm</dpiAware>\r\n",
            "      <dpiAwareness xmlns=\"http://schemas.microsoft.com/SMI/2016/WindowsSettings\">PerMonitorV2</dpiAwareness>\r\n",
        )
    } else {
        ""
    };
    format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n",
            "<assembly manifestVersion=\"1.0\" xmlns=\"urn:schemas-microsoft-com:asm.v1\">\r\n",
            "  <assemblyIdentity version=\"1.0.0.0\" processorArchitecture=\"amd64\" name=\"{name}\" type=\"win32\"/>\r\n",
            "  <trustInfo xmlns=\"urn:schemas-microsoft-com:asm.v2\">\r\n",
            "    <security>\r\n",
            "      <requestedPrivileges xmlns=\"urn:schemas-microsoft-com:asm.v3\">\r\n",
            "        <requestedExecutionLevel level=\"asInvoker\" uiAccess=\"false\"/>\r\n",
            "      </requestedPrivileges>\r\n",
            "    </security>\r\n",
            "  </trustInfo>\r\n",
            "  <compatibility xmlns=\"urn:schemas-microsoft-com:compatibility.v1\">\r\n",
            "    <application>\r\n",
            "      <supportedOS Id=\"{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}\"/>\r\n",
            "    </application>\r\n",
            "  </compatibility>\r\n",
            "  <application xmlns=\"urn:schemas-microsoft-com:asm.v3\">\r\n",
            "    <windowsSettings>\r\n",
            "{dpi_block}",
            "      <longPathAware xmlns=\"http://schemas.microsoft.com/SMI/2016/WindowsSettings\">true</longPathAware>\r\n",
            "    </windowsSettings>\r\n",
            "  </application>\r\n",
            "</assembly>\r\n",
        ),
        name = name,
        dpi_block = dpi_block
    )
}

fn push_wide_z(out: &mut Vec<u8>, s: &str) {
    for unit in s.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out.extend_from_slice(&0u16.to_le_bytes());
}

fn pad4(out: &mut Vec<u8>) {
    let rem = out.len() % 4;
    if rem != 0 {
        out.resize(out.len() + (4 - rem), 0);
    }
}

fn write_u16_at(out: &mut [u8], pos: usize, val: u16) {
    let bytes = val.to_le_bytes();
    out[pos] = bytes[0];
    out[pos + 1] = bytes[1];
}

fn push_res_record(
    out: &mut Vec<u8>,
    type_id: u16,
    name_id: u16,
    memory_flags: u16,
    lang_id: u16,
    data: &[u8],
) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&type_id.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&name_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&memory_flags.to_le_bytes());
    out.extend_from_slice(&lang_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    let pad = (4 - (data.len() % 4)) % 4;
    out.resize(out.len() + pad, 0);
}
