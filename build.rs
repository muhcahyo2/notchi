use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn write_ico(path: &Path) {
    // Generate a crisp 32x32 32-bit BGRA ICO (dark rounded pill + cyan dot)
    let w = 32usize;
    let h = 32usize;
    let mut pixels = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let fy = (h - 1 - y) as f32 + 0.5; // BMP bottom-up
            let fx = x as f32 + 0.5;
            // Pill SDF: centered at (16,16), half-size (14,8), radius 8
            let dx = (fx - 16.0).abs() - 6.0;
            let dy = (fy - 16.0).abs();
            let dist_pill = (dx.max(0.0).powi(2) + dy.powi(2)).sqrt() + dx.max(dy).min(0.0) - 8.0;
            //Wait: simple rounded rect SDF with hx=6, hy=0, r=8 -> exact pill!
            let idx = (y * w + x) * 4;
            if dist_pill <= 0.5 {
                let cov = (0.5 - dist_pill).clamp(0.0, 1.0);
                // Cyan dot at (9.5, 16) radius 3.2
                let d_dot = ((fx - 9.5).powi(2) + (fy - 16.0).powi(2)).sqrt() - 3.2;
                let (r, g, b) = if d_dot <= 0.0 {
                    (56u8, 189u8, 248u8)
                } else if dist_pill > -1.2 {
                    (48u8, 56u8, 72u8)
                } else {
                    (16u8, 19u8, 27u8)
                };
                pixels[idx] = b;
                pixels[idx + 1] = g;
                pixels[idx + 2] = r;
                pixels[idx + 3] = (cov * 255.0) as u8;
            }
        }
    }

    let and_mask_size = (w / 8) * h; // 4 * 32 = 128
    let bmp_size = 40 + pixels.len() + and_mask_size;
    let mut ico = Vec::with_capacity(22 + bmp_size);
    // ICONDIR
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    // ICONDIRENTRY
    ico.push(w as u8);
    ico.push(h as u8);
    ico.push(0);
    ico.push(0);
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&(bmp_size as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    // BITMAPINFOHEADER
    ico.extend_from_slice(&40u32.to_le_bytes());
    ico.extend_from_slice(&(w as i32).to_le_bytes());
    ico.extend_from_slice(&((h * 2) as i32).to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&0u32.to_le_bytes());
    ico.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    ico.extend_from_slice(&[0u8; 16]);
    ico.extend_from_slice(&pixels);
    ico.extend_from_slice(&vec![0u8; and_mask_size]);
    let _ = fs::write(path, ico);
}

fn find_rc() -> Option<PathBuf> {
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            let cand = dir.join("x64").join("rc.exe");
            if cand.exists() {
                return Some(cand);
            }
        }
    }
    None
}

fn generate_builtin_langs(out_dir: &Path) {
    println!("cargo:rerun-if-changed=langs");
    let langs_dir = Path::new("langs");
    let mut items: Vec<(String, String)> = Vec::new();
    if let Ok(rd) = fs::read_dir(langs_dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|e| e.to_str()) == Some("ini") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    let code = stem.to_ascii_lowercase();
                    if code.starts_with('_') || code == "template" || code.is_empty() {
                        continue;
                    }
                    println!("cargo:rerun-if-changed={}", p.display());
                    if let Ok(raw) = fs::read_to_string(&p) {
                        let clean = raw.trim_start_matches('\u{FEFF}').to_string();
                        items.push((code, clean));
                    }
                }
            }
        }
    }
    items.sort_by(|a, b| {
        fn rank(c: &str) -> (u8, &str) {
            match c {
                "en" => (0, c),
                "id" => (1, c),
                "es" => (2, c),
                _ => (3, c),
            }
        }
        rank(&a.0).cmp(&rank(&b.0))
    });

    let mut code = String::from("pub const BUILTIN_LANGS: &[(&str, &str)] = &[\n");
    for (lang_code, raw) in &items {
        code.push_str(&format!("    ({:?}, {:?}),\n", lang_code, raw));
    }
    code.push_str("];\n");
    let _ = fs::write(out_dir.join("langs_builtin.rs"), code);
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    generate_builtin_langs(&out_dir);
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico_path = out_dir.join("notchi.ico");
    let rc_path = out_dir.join("notchi.rc");
    let res_path = out_dir.join("notchi.res");

    let ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let ver_major = env::var("CARGO_PKG_VERSION_MAJOR").unwrap_or_else(|_| "0".to_string());
    let ver_minor = env::var("CARGO_PKG_VERSION_MINOR").unwrap_or_else(|_| "0".to_string());
    let ver_patch = env::var("CARGO_PKG_VERSION_PATCH").unwrap_or_else(|_| "0".to_string());
    let ver_comma = format!("{},{},{},0", ver_major, ver_minor, ver_patch);
    let ver_dot = format!("{}.0", ver);

    write_ico(&ico_path);
    let rc_content = format!(
        "1 ICON \"{}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {ver_comma}\n\
         PRODUCTVERSION {ver_comma}\n\
         BEGIN\n\
           BLOCK \"StringFileInfo\"\n\
           BEGIN\n\
             BLOCK \"040904B0\"\n\
             BEGIN\n\
               VALUE \"CompanyName\", \"Notchi\"\n\
               VALUE \"FileDescription\", \"Notchi Living Notch\"\n\
               VALUE \"FileVersion\", \"{ver_dot}\"\n\
               VALUE \"InternalName\", \"notchi.exe\"\n\
               VALUE \"OriginalFilename\", \"notchi.exe\"\n\
               VALUE \"ProductName\", \"Notchi\"\n\
               VALUE \"ProductVersion\", \"{ver_dot}\"\n\
             END\n\
           END\n\
           BLOCK \"VarFileInfo\"\n\
           BEGIN\n\
             VALUE \"Translation\", 0x0409, 1200\n\
           END\n\
         END\n",
        ico_path.display().to_string().replace('\\', "\\\\")
    );
    let _ = fs::write(&rc_path, rc_content);

    if let Some(rc) = find_rc() {
        if let Ok(st) = Command::new(rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_path)
            .arg(&rc_path)
            .status()
        {
            if st.success() && res_path.exists() {
                println!("cargo:rustc-link-arg={}", res_path.display());
            }
        }
    }
}
