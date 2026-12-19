// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

/// Strings for features that are not in the public build. They stay in the
/// translation files so the full configuration still checks out, and they are
/// left out of the binary unless that configuration is turned on.
fn held_back(key: &str, experiments: bool, skills: bool) -> bool {
    if !experiments
        && matches!(
            key,
            "Dive (test)"
                | "gets up"
                | "prone state set and held at landing"
                | "prone state set at landing"
                | "prone, asked at landing"
                | "Test: Enter dives straight ahead with the game's get-out-of-the-way move; Left / Right: how it ends (he gets up, or stays down in prone, in one of three ways); what the game does goes to the log"
        )
    {
        return true;
    }
    if !skills
        && (key == "Skills & gym"
            || key.starts_with("Apply gym")
            || key.starts_with("Apply skill")
            || key.starts_with("Every skill rank")
            || key.starts_with("Gym ")
            || key.starts_with("Left / Right: 0 to 100")
            || key.starts_with("Left / Right: 1 to 5")
            || key.starts_with("Loads the character's skill")
            || key.starts_with("Max everything")
            || key.starts_with("Max focus rank")
            || key.starts_with("Max health rank")
            || key.starts_with("Max melee")
            || key.starts_with("Max stamina rank")
            || key.starts_with("Read current levels")
            || key.starts_with("Skill ranks and gym")
            || key.starts_with("Writes the four skill")
            || key.starts_with("Writes the gym"))
    {
        return true;
    }
    false
}

fn main() {
    println!("cargo:rerun-if-env-changed=WORLDSMITH_TRANSLATIONS");
    let dir = std::env::var_os("WORLDSMITH_TRANSLATIONS")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let core = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
            [
                core.join("../translations"),
                core.join("../../worldsmith-public/translations"),
            ]
            .into_iter()
            .find(|d| d.is_dir())
            .unwrap_or_else(|| core.join("../translations"))
        });
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut files: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect(),
        Err(e) => {
            println!(
                "cargo:warning=no translations ({}: {e}): English only",
                dir.display()
            );
            Vec::new()
        }
    };
    files.sort();

    let mut out = String::from("pub static LANGS: &[Lang] = &[\n");
    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        let code = path.file_stem().unwrap().to_string_lossy().into_owned();
        if code.eq_ignore_ascii_case("en") {
            continue;
        }
        let fail = |why: String| -> ! { panic!("translations/{code}.toml: {why}") };
        if !code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            fail("the file name must be a language code such as de or zh-CN".into());
        }
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| fail(e.to_string()));
        let doc: toml::Table = text
            .parse()
            .unwrap_or_else(|e: toml::de::Error| fail(e.to_string()));
        let field = |k: &str| {
            doc.get(k)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let name = field("language");
        if name.is_empty() {
            fail("needs language = \"<the language's own name>\"".into());
        }
        let Some(table) = doc.get("strings").and_then(|v| v.as_table()) else {
            fail("needs a [strings] table".into())
        };
        let mut strings = BTreeMap::new();
        let experiments = std::env::var_os("CARGO_FEATURE_EXPERIMENTS").is_some();
        let skills = std::env::var_os("CARGO_FEATURE_SKILLS").is_some();
        for (k, v) in table {
            let Some(v) = v.as_str() else {
                fail(format!("{k:?}: the translation must be text in quotes"))
            };
            if !v.trim().is_empty() && !held_back(k, experiments, skills) {
                strings.insert(k.as_str(), v);
            }
        }
        writeln!(
            out,
            "    Lang {{ code: {code:?}, name: {name:?}, font: {:?}, strings: &[",
            field("font")
        )
        .unwrap();
        for (k, v) in strings {
            writeln!(out, "        ({k:?}, {v:?}),").unwrap();
        }
        out.push_str("    ] },\n");
    }
    out.push_str("];\n");
    let dest = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("lang_data.rs");
    std::fs::write(dest, out).unwrap();
}
