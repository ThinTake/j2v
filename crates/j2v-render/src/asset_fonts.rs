use std::path::{Path, PathBuf};
use skia_safe::textlayout::TypefaceFontProvider;
use skia_safe::{Data, FontMgr};

pub const DEFAULT_SANS: &str = "Google Sans";
pub const DEFAULT_MONO: &str = "Noto Sans Mono";

/// Resolves the bundled fonts asset directory using priority order:
/// 1. `J2V_FONTS_DIR` or `J2V_ASSETS_DIR` env var
/// 2. Adjacent to running executable (<exe>/assets/fonts or <exe>/fonts)
/// 3. Workspace dev directory (<manifest_dir>/../../assets/fonts)
/// 4. User data directory (~/.local/share/j2v/fonts)
pub fn resolve_bundled_fonts_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("J2V_FONTS_DIR") {
        let p = PathBuf::from(dir.trim());
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(dir) = std::env::var("J2V_ASSETS_DIR") {
        let p = PathBuf::from(dir.trim()).join("fonts");
        if p.is_dir() {
            return Some(p);
        }
    }

    // Relative to executable (standalone distributions / target builds)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate1 = parent.join("assets").join("fonts");
            if candidate1.is_dir() {
                return Some(candidate1);
            }
            let candidate2 = parent.join("fonts");
            if candidate2.is_dir() {
                return Some(candidate2);
            }
            let candidate3 = parent.join("..").join("assets").join("fonts");
            if candidate3.is_dir() {
                return Some(candidate3);
            }
            let candidate4 = parent.join("..").join("..").join("assets").join("fonts");
            if candidate4.is_dir() {
                return Some(candidate4);
            }
        }
    }

    // Relative to CARGO_MANIFEST_DIR (for dev runs & cargo test)
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dev_candidate = manifest_dir.join("../../assets/fonts");
    if dev_candidate.is_dir() {
        return Some(dev_candidate);
    }

    // Standard user data dirs
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        let p = PathBuf::from(xdg.trim()).join("j2v").join("fonts");
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home.trim()).join(".local").join("share").join("j2v").join("fonts");
        if p.is_dir() {
            return Some(p);
        }
    }

    None
}

/// Memory-maps and registers bundled font assets into Skia's `TypefaceFontProvider`.
/// Skia's `Data::from_filename` memory-maps the files, paging only requested glyph
/// sub-tables into RAM on demand.
pub fn load_bundled_font_assets(provider: &mut TypefaceFontProvider) -> Vec<String> {
    let mut loaded = Vec::new();
    let Some(base_dir) = resolve_bundled_fonts_dir() else {
        return loaded;
    };

    let font_mgr = FontMgr::default();

    let mut register_file = |subpath: &str, family_name: &str, aliases: &[&str]| {
        let file_path = base_dir.join(subpath);
        if !file_path.exists() {
            return;
        }

        // Memory-map font file via OS mmap: zero heap allocation for unaccessed glyphs
        if let Some(data) = Data::from_filename(&file_path) {
            if let Some(typeface) = font_mgr.new_from_data(data, None) {
                let mut names = Vec::with_capacity(1 + aliases.len());
                names.push(family_name);
                names.extend_from_slice(aliases);
                crate::fonts::register_typeface_with_variable_weights(
                    provider,
                    &typeface,
                    &names,
                    &[],
                );
                loaded.push(family_name.to_string());
            }
        }
    };

    // 1. Text: Google Sans (Regular variable + Italic variable)
    register_file(
        "Google_Sans/GoogleSans-VariableFont_GRAD,opsz,wght.ttf",
        "Google Sans",
        &["sans-serif", "system-ui", "ui-sans-serif"],
    );
    register_file(
        "Google_Sans/GoogleSans-Italic-VariableFont_GRAD,opsz,wght.ttf",
        "Google Sans",
        &["sans-serif"],
    );

    // 2. Code: Noto Sans Mono (Variable)
    register_file(
        "Noto_Sans_Mono/NotoSansMono-VariableFont_wdth,wght.ttf",
        "Noto Sans Mono",
        &["monospace", "ui-monospace"],
    );

    // 3. Fallbacks: CJK
    register_file("Noto_Sans_JP/NotoSansJP-VariableFont_wght.ttf", "Noto Sans JP", &[]);
    register_file("Noto_Sans_KR/NotoSansKR-VariableFont_wght.ttf", "Noto Sans KR", &[]);
    register_file("Noto_Sans_SC/NotoSansSC-VariableFont_wght.ttf", "Noto Sans SC", &[]);
    register_file("Noto_Sans_TC/NotoSansTC-VariableFont_wght.ttf", "Noto Sans TC", &[]);

    // 4. Fallbacks: Symbols
    register_file("Noto_Sans_Symbols/NotoSansSymbols-VariableFont_wght.ttf", "Noto Sans Symbols", &[]);
    register_file("Noto_Sans_Symbols_2/NotoSansSymbols2-Regular.ttf", "Noto Sans Symbols 2", &[]);

    // 5. Fallback: Color Emoji
    register_file(
        "Noto_Color_Emoji/NotoColorEmoji-Regular.ttf",
        "Noto Color Emoji",
        &[],
    );

    loaded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_bundled_fonts_dir_exists() {
        let dir = resolve_bundled_fonts_dir();
        assert!(dir.is_some(), "Bundled fonts directory must be resolved in workspace");
        let dir = dir.unwrap();
        assert!(dir.exists(), "Resolved fonts directory '{:?}' must exist", dir);
        assert!(dir.join("Google_Sans/GoogleSans-VariableFont_GRAD,opsz,wght.ttf").exists());
        assert!(dir.join("Noto_Sans_Mono/NotoSansMono-VariableFont_wdth,wght.ttf").exists());
    }

    #[test]
    fn test_load_bundled_font_assets_registers_families() {
        let mut provider = TypefaceFontProvider::new();
        let loaded = load_bundled_font_assets(&mut provider);
        assert!(loaded.contains(&"Google Sans".to_string()));
        assert!(loaded.contains(&"Noto Sans Mono".to_string()));
        assert!(loaded.contains(&"Noto Sans JP".to_string()));
        assert!(loaded.contains(&"Noto Sans KR".to_string()));
        assert!(loaded.contains(&"Noto Sans SC".to_string()));
        assert!(loaded.contains(&"Noto Sans TC".to_string()));
        assert!(loaded.contains(&"Noto Color Emoji".to_string()));
    }
}
