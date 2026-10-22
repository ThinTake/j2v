use std::env;
use std::path::Path;

/// Loads `KEY=value` pairs from `<dir>/.env`.
///
/// Variables already present in the process environment are left untouched, so
/// explicit shell exports always win. Missing or unreadable files are ignored;
/// TTS will still work when the key comes from the environment.
pub fn load_dotenv_dir(dir: &Path) {
    let path = dir.join(".env");
    let Ok(contents) = std::fs::read_to_string(path) else {
        return;
    };
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        if env::var_os(key).is_some() {
            continue;
        }
        let mut value = value.trim();
        if value.len() >= 2 {
            let bytes = value.as_bytes();
            let quoted = (bytes[0] == b'"' && bytes[value.len() - 1] == b'"')
                || (bytes[0] == b'\'' && bytes[value.len() - 1] == b'\'');
            if quoted {
                value = &value[1..value.len() - 1];
            }
        }
        env::set_var(key, value);
    }
}

/// Loads `.env` from the current working directory. This is the fallback for
/// commands that do not have a project directory (for example `j2v voices`).
pub fn load_dotenv_cwd() {
    if let Ok(cwd) = env::current_dir() {
        load_dotenv_dir(&cwd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quotes_and_ignores_comments() {
        let dir = env::temp_dir().join(format!("j2v-dotenv-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let plain = format!("J2V_DOTENV_PLAIN_{}", std::process::id());
        let quoted = format!("J2V_DOTENV_QUOTED_{}", std::process::id());
        let single = format!("J2V_DOTENV_SINGLE_{}", std::process::id());
        let preserved = format!("J2V_DOTENV_PRESERVED_{}", std::process::id());
        std::fs::write(
            dir.join(".env"),
            format!(
                "# comment\n{}={}\nexport {}=\"a b\"\n{}='c'\n{}=from-file\n",
                plain, "value", quoted, single, preserved
            ),
        )
        .unwrap();

        env::remove_var(&plain);
        env::remove_var(&quoted);
        env::remove_var(&single);
        env::set_var(&preserved, "from-process");
        load_dotenv_dir(&dir);
        assert_eq!(env::var(&plain).unwrap(), "value");
        assert_eq!(env::var(&quoted).unwrap(), "a b");
        assert_eq!(env::var(&single).unwrap(), "c");
        // Process environment wins over the file.
        assert_eq!(env::var(&preserved).unwrap(), "from-process");

        env::remove_var(&plain);
        env::remove_var(&quoted);
        env::remove_var(&single);
        env::remove_var(&preserved);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
