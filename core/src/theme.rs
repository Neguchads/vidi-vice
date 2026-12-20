//! Local, data-only menu palettes.
//!
//! Theme files deliberately support only a bounded set of names and RGB colors.
//! Imports, media, paths, and executable behavior are not part of this parser.

use std::sync::{Mutex, OnceLock};

const MAX_INPUT_BYTES: usize = 16 * 1024;
const MAX_LINES: usize = 128;
const MAX_LINE_BYTES: usize = 256;
const MAX_NAME_CHARS: usize = 64;
const MAX_SOURCE_ID_CHARS: usize = 48;
const MAX_IGNORED_KEYS: usize = 32;
const MAX_KEY_CHARS: usize = 48;
const MAX_THEME_SOURCES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ThemePalette {
    pub(crate) accent: u32,
    pub(crate) accent2: u32,
    pub(crate) banner_top: u32,
    pub(crate) banner_bottom: u32,
    pub(crate) panel: u32,
    pub(crate) row_stripe: u32,
    pub(crate) selection_color: u32,
    pub(crate) text: u32,
    pub(crate) text_selected: u32,
    pub(crate) text_dim: u32,
    pub(crate) text_muted: u32,
    pub(crate) toggle_on: u32,
    pub(crate) toggle_off: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThemeDefinition {
    pub(crate) name: String,
    pub(crate) palette: ThemePalette,
    /// Unsupported property names only; values and paths are never retained.
    pub(crate) ignored_keys: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ThemeSource<'a> {
    pub(crate) source_id: &'a str,
    pub(crate) filename: &'a str,
    pub(crate) contents: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThemeParseError {
    TooLarge,
    TooManyLines,
    LineTooLong,
    InvalidName,
    InvalidImport,
    ImportCycle,
    ImportTooDeep,
    TooManySources,
    VariableLimit,
}

const BUILT_INS: [ThemeDefinition; 6] = [
    ThemeDefinition {
        name: String::new(),
        ignored_keys: Vec::new(),
        palette: ThemePalette {
            accent: 0xA66BFFFF,
            accent2: 0xFF3EA5FF,
            banner_top: 0x2A1450FF,
            banner_bottom: 0x0F0A1CFF,
            panel: 0x0E0A17E0,
            row_stripe: 0xFFFFFF07,
            selection_color: 0xA66BFFFF,
            text: 0xE9E4F5FF,
            text_selected: 0xFFFFFFFF,
            text_dim: 0xA59CBDFF,
            text_muted: 0x6E6585FF,
            toggle_on: 0x3CF5BEFF,
            toggle_off: 0x857C99FF,
        },
    },
    ThemeDefinition {
        name: String::new(),
        ignored_keys: Vec::new(),
        palette: ThemePalette {
            accent: 0xFF3EA5FF,
            accent2: 0x2EE6FFFF,
            banner_top: 0x2A1450FF,
            banner_bottom: 0x0F0A1CFF,
            panel: 0x0E0A17E0,
            row_stripe: 0xFFFFFF07,
            selection_color: 0xFF3EA5FF,
            text: 0xE9E4F5FF,
            text_selected: 0xFFFFFFFF,
            text_dim: 0xA59CBDFF,
            text_muted: 0x6E6585FF,
            toggle_on: 0x3CF5BEFF,
            toggle_off: 0x857C99FF,
        },
    },
    ThemeDefinition {
        name: String::new(),
        ignored_keys: Vec::new(),
        palette: ThemePalette {
            accent: 0x2EE6FFFF,
            accent2: 0xFF3EA5FF,
            banner_top: 0x2A1450FF,
            banner_bottom: 0x0F0A1CFF,
            panel: 0x0E0A17E0,
            row_stripe: 0xFFFFFF07,
            selection_color: 0x2EE6FFFF,
            text: 0xE9E4F5FF,
            text_selected: 0xFFFFFFFF,
            text_dim: 0xA59CBDFF,
            text_muted: 0x6E6585FF,
            toggle_on: 0x3CF5BEFF,
            toggle_off: 0x857C99FF,
        },
    },
    ThemeDefinition {
        name: String::new(),
        ignored_keys: Vec::new(),
        palette: ThemePalette {
            accent: 0xFF8A3DFF,
            accent2: 0xFF3EA5FF,
            banner_top: 0x2A1450FF,
            banner_bottom: 0x0F0A1CFF,
            panel: 0x0E0A17E0,
            row_stripe: 0xFFFFFF07,
            selection_color: 0xFF8A3DFF,
            text: 0xE9E4F5FF,
            text_selected: 0xFFFFFFFF,
            text_dim: 0xA59CBDFF,
            text_muted: 0x6E6585FF,
            toggle_on: 0x3CF5BEFF,
            toggle_off: 0x857C99FF,
        },
    },
    ThemeDefinition {
        name: String::new(),
        ignored_keys: Vec::new(),
        palette: ThemePalette {
            accent: 0x3CF5BEFF,
            accent2: 0x2EE6FFFF,
            banner_top: 0x2A1450FF,
            banner_bottom: 0x0F0A1CFF,
            panel: 0x0E0A17E0,
            row_stripe: 0xFFFFFF07,
            selection_color: 0x3CF5BEFF,
            text: 0xE9E4F5FF,
            text_selected: 0xFFFFFFFF,
            text_dim: 0xA59CBDFF,
            text_muted: 0x6E6585FF,
            toggle_on: 0x3CF5BEFF,
            toggle_off: 0x857C99FF,
        },
    },
    ThemeDefinition {
        name: String::new(),
        ignored_keys: Vec::new(),
        palette: ThemePalette {
            accent: 0xFF3B4EFF,
            accent2: 0x55C77AFF,
            banner_top: 0x47151FFF,
            banner_bottom: 0x160C17FF,
            panel: 0x21121FE8,
            row_stripe: 0xFFFFFF08,
            selection_color: 0xFF3B4EFF,
            text: 0xFFF8F0FF,
            text_selected: 0xFFFFFFFF,
            text_dim: 0xC6A7B1FF,
            text_muted: 0x82666FFF,
            toggle_on: 0x55C77AFF,
            toggle_off: 0x8D7A81FF,
        },
    },
];

const BUILT_IN_NAMES: [&str; 6] = [
    "Vice Violet",
    "Neon Pink",
    "Ocean Cyan",
    "Sunset Drive",
    "Miami Mint",
    "Christmas Limited",
];

#[derive(Clone, Debug)]
struct ActiveTheme {
    id: String,
    definition: ThemeDefinition,
}

fn active() -> &'static Mutex<ActiveTheme> {
    static ACTIVE: OnceLock<Mutex<ActiveTheme>> = OnceLock::new();
    ACTIVE.get_or_init(|| {
        Mutex::new(ActiveTheme {
            id: "builtin:0".to_string(),
            definition: built_in(0),
        })
    })
}

fn built_in(index: usize) -> ThemeDefinition {
    let mut definition = BUILT_INS[index.min(BUILT_INS.len() - 1)].clone();
    definition.name = BUILT_IN_NAMES[index.min(BUILT_IN_NAMES.len() - 1)].to_string();
    definition
}

pub(crate) fn current() -> ThemePalette {
    active()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .definition
        .palette
}

pub(crate) fn built_in_count() -> usize {
    BUILT_INS.len()
}

pub(crate) fn built_in_name(index: usize) -> &'static str {
    BUILT_IN_NAMES
        .get(index)
        .copied()
        .unwrap_or(BUILT_IN_NAMES[0])
}

pub(crate) fn select_builtin(index: usize) {
    let index = index.min(BUILT_INS.len() - 1);
    let mut state = active()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.id = format!("builtin:{index}");
    state.definition = built_in(index);
}

pub(crate) fn parse_ini(input: &str) -> Result<ThemeDefinition, ThemeParseError> {
    parse_ini_with_fallback(input, "Custom Theme")
}

pub(crate) fn parse_ini_with_fallback(
    input: &str,
    filename: &str,
) -> Result<ThemeDefinition, ThemeParseError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(ThemeParseError::TooLarge);
    }
    let base_index = input
        .lines()
        .filter_map(|raw| {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once('=')?;
            (key.trim() == "base")
                .then(|| builtin_index(value.trim()))
                .flatten()
        })
        .last();
    let mut definition = built_in(base_index.unwrap_or(0));
    definition.name = fallback_name(filename);
    definition.ignored_keys.clear();
    for (line_index, raw) in input.lines().enumerate() {
        if line_index >= MAX_LINES {
            return Err(ThemeParseError::TooManyLines);
        }
        if raw.len() > MAX_LINE_BYTES {
            return Err(ThemeParseError::LineTooLong);
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            record_ignored_key(&mut definition, line);
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if key == "name" {
            if value.is_empty() {
                continue;
            }
            if value.chars().count() > MAX_NAME_CHARS
                || value.chars().any(char::is_control)
                || value.contains('/')
                || value.contains('\\')
            {
                return Err(ThemeParseError::InvalidName);
            }
            definition.name = value.to_string();
            continue;
        }
        if key == "base" {
            if builtin_index(value).is_none() {
                record_ignored_key(&mut definition, key);
            }
            continue;
        }
        let slot = match key {
            "accent" => 2,
            "accent2" => 3,
            "banner_top" => 4,
            "banner_bottom" => 5,
            "panel" => 6,
            "row_stripe" => 7,
            "selection_color" => 8,
            "text" => 9,
            "text_selected" => 10,
            "text_dim" => 11,
            "text_muted" => 12,
            "toggle_on" => 13,
            "toggle_off" => 14,
            _ => {
                record_ignored_key(&mut definition, key);
                continue;
            }
        };
        if let Some(color) = parse_color(value) {
            match slot {
                2 => definition.palette.accent = color,
                3 => definition.palette.accent2 = color,
                4 => definition.palette.banner_top = color,
                5 => definition.palette.banner_bottom = color,
                6 => definition.palette.panel = color,
                7 => definition.palette.row_stripe = color,
                8 => definition.palette.selection_color = color,
                9 => definition.palette.text = color,
                10 => definition.palette.text_selected = color,
                11 => definition.palette.text_dim = color,
                12 => definition.palette.text_muted = color,
                13 => definition.palette.toggle_on = color,
                14 => definition.palette.toggle_off = color,
                _ => unreachable!(),
            }
        }
    }
    Ok(definition)
}

/// Resolves a local import chain from already enumerated theme sources.
/// Import values are names only. This function never opens or joins a path.
pub(crate) fn resolve_ini(
    input: &str,
    source_id: &str,
    filename: &str,
    sources: &[ThemeSource<'_>],
) -> Result<ThemeDefinition, ThemeParseError> {
    resolve_ini_with_dependencies(input, source_id, filename, sources)
        .map(|(definition, _)| definition)
}

pub(crate) fn resolve_ini_with_dependencies(
    input: &str,
    source_id: &str,
    filename: &str,
    sources: &[ThemeSource<'_>],
) -> Result<(ThemeDefinition, Vec<String>), ThemeParseError> {
    if sources.len() > MAX_THEME_SOURCES {
        return Err(ThemeParseError::TooManySources);
    }
    fn resolve_document(
        input: &str,
        source_id: &str,
        filename: &str,
        sources: &[ThemeSource<'_>],
        visited: &mut Vec<String>,
        depth: usize,
        variables: &mut std::collections::BTreeMap<String, String>,
        dependencies: &mut Vec<String>,
        output: &mut String,
    ) -> Result<(), ThemeParseError> {
        if input.len() > MAX_INPUT_BYTES
            || output.len().saturating_add(input.len()) > MAX_INPUT_BYTES
        {
            return Err(ThemeParseError::TooLarge);
        }
        if output.lines().count().saturating_add(input.lines().count()) > MAX_LINES {
            return Err(ThemeParseError::TooManyLines);
        }
        if depth > 4 {
            return Err(ThemeParseError::ImportTooDeep);
        }
        let normalized_id = normalize_import_name(source_id).ok_or(ThemeParseError::InvalidName)?;
        if visited.contains(&normalized_id) {
            return Err(ThemeParseError::ImportCycle);
        }
        visited.push(normalized_id);
        let mut lines = Vec::new();
        let mut import = None;
        let mut local_variables = std::collections::BTreeMap::new();
        for (index, raw) in input.lines().enumerate() {
            if index >= MAX_LINES {
                visited.pop();
                return Err(ThemeParseError::TooManyLines);
            }
            if raw.len() > MAX_LINE_BYTES {
                visited.pop();
                return Err(ThemeParseError::LineTooLong);
            }
            let line = raw.trim();
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                let value = value.trim();
                if key == "import" {
                    import = normalize_import_name(value);
                    if import.is_none() {
                        visited.pop();
                        return Err(ThemeParseError::InvalidImport);
                    }
                    continue;
                }
                if let Some(var) = key.strip_prefix('$') {
                    if valid_variable_name(var) {
                        local_variables.insert(var.to_string(), value.to_string());
                        continue;
                    }
                }
            }
            lines.push(raw.to_string());
        }
        if let Some(import_name) = import {
            let source = sources
                .iter()
                .find(|source| source_matches(source, &import_name));
            if let Some(source) = source {
                if !dependencies.iter().any(|id| id == source.source_id) {
                    dependencies.push(source.source_id.to_string());
                }
                resolve_document(
                    source.contents,
                    source.source_id,
                    source.filename,
                    sources,
                    visited,
                    depth + 1,
                    variables,
                    dependencies,
                    output,
                )?;
            } else {
                if !dependencies.iter().any(|id| id == &import_name) {
                    dependencies.push(import_name.clone());
                }
                output.push_str("import=");
                output.push_str(&import_name);
                output.push('\n');
            }
        }
        variables.extend(local_variables);
        for line in lines {
            let Some((key, value)) = line.split_once('=') else {
                output.push_str(&line);
                output.push('\n');
                continue;
            };
            let resolved = resolve_variables(value.trim(), variables)?;
            output.push_str(key.trim());
            output.push('=');
            output.push_str(&resolved);
            output.push('\n');
            if output.len() > MAX_INPUT_BYTES {
                visited.pop();
                return Err(ThemeParseError::TooLarge);
            }
        }
        visited.pop();
        let _ = filename;
        Ok(())
    }

    let mut flattened = String::new();
    let mut vars = std::collections::BTreeMap::new();
    let mut dependencies = Vec::new();
    resolve_document(
        input,
        source_id,
        filename,
        sources,
        &mut Vec::new(),
        0,
        &mut vars,
        &mut dependencies,
        &mut flattened,
    )?;
    if !input.lines().any(|line| {
        line.trim()
            .split_once('=')
            .is_some_and(|(key, value)| key.trim() == "name" && !value.trim().is_empty())
    }) {
        flattened.push_str("name=");
        flattened.push_str(&fallback_name(filename));
        flattened.push('\n');
    }
    parse_ini_with_fallback(&flattened, filename).map(|definition| (definition, dependencies))
}

fn normalize_import_name(name: &str) -> Option<String> {
    let name = name.trim();
    let stem = if name.len() >= 4
        && name
            .get(name.len() - 4..)
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".ini"))
    {
        name.get(..name.len() - 4).unwrap_or_default()
    } else {
        name
    }
    .trim();
    if stem.is_empty()
        || stem.len() > MAX_NAME_CHARS
        || stem.contains("..")
        || stem.contains('/')
        || stem.contains('\\')
        || stem.contains(':')
        || stem.chars().any(char::is_control)
        || !stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.'))
    {
        return None;
    }
    Some(stem.to_ascii_lowercase())
}

fn source_matches(source: &ThemeSource<'_>, name: &str) -> bool {
    normalize_import_name(source.source_id).as_deref() == Some(name)
        || normalize_import_name(&fallback_name(source.filename)).as_deref() == Some(name)
}

fn valid_variable_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_CHARS
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn resolve_variables(
    value: &str,
    variables: &std::collections::BTreeMap<String, String>,
) -> Result<String, ThemeParseError> {
    fn expand(
        value: &str,
        variables: &std::collections::BTreeMap<String, String>,
        stack: &mut Vec<String>,
        budget: &mut usize,
    ) -> Result<String, ThemeParseError> {
        let mut result = String::with_capacity(value.len().min(MAX_LINE_BYTES));
        let mut chars = value.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch != '$' {
                result.push(ch);
                continue;
            }
            let mut key = String::new();
            while chars
                .peek()
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
            {
                key.push(chars.next().unwrap());
                if key.len() > MAX_NAME_CHARS {
                    break;
                }
            }
            if key.is_empty() || key.len() > MAX_NAME_CHARS {
                result.push('$');
                result.push_str(&key);
                continue;
            }
            *budget += 1;
            if *budget > 32 || stack.len() >= 8 {
                return Err(ThemeParseError::VariableLimit);
            }
            if let Some(replacement) = variables.get(&key) {
                if stack.contains(&key) {
                    return Err(ThemeParseError::VariableLimit);
                }
                stack.push(key);
                result.push_str(&expand(replacement, variables, stack, budget)?);
                stack.pop();
            } else {
                result.push('$');
                result.push_str(&key);
            }
            if result.len() > MAX_LINE_BYTES {
                return Err(ThemeParseError::LineTooLong);
            }
        }
        Ok(result)
    }
    expand(value, variables, &mut Vec::new(), &mut 0)
}

fn fallback_name(filename: &str) -> String {
    let basename = filename.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = basename.strip_suffix(".ini").unwrap_or(basename).trim();
    if name.is_empty() {
        return "Custom Theme".to_string();
    }
    name.chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect()
}

fn builtin_index(name: &str) -> Option<usize> {
    let requested = name.trim().to_ascii_lowercase();
    if requested.is_empty() {
        return None;
    }
    BUILT_IN_NAMES
        .iter()
        .position(|candidate| candidate.to_ascii_lowercase().starts_with(&requested))
}

fn record_ignored_key(definition: &mut ThemeDefinition, key: &str) {
    if definition.ignored_keys.len() < MAX_IGNORED_KEYS {
        let safe: String = key
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .take(MAX_KEY_CHARS)
            .collect();
        if !safe.is_empty() && !definition.ignored_keys.contains(&safe) {
            definition.ignored_keys.push(safe);
        }
    }
}

fn parse_color(value: &str) -> Option<u32> {
    let Some(hex) = value.strip_prefix('#') else {
        return None;
    };
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    if hex.len() == 6 {
        u32::from_str_radix(hex, 16).map(|rgb| (rgb << 8) | 0xff)
    } else {
        u32::from_str_radix(hex, 16)
    }
    .ok()
}

pub(crate) fn select_custom(definition: ThemeDefinition, source_id: &str) {
    let id: String = source_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(MAX_SOURCE_ID_CHARS)
        .collect();
    let id = if id.is_empty() {
        "custom".to_string()
    } else {
        id
    };
    let mut state = active()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.id = format!("custom:{id}");
    state.definition = definition;
}

pub(crate) fn active_id() -> String {
    active()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .id
        .clone()
}

pub(crate) fn reset() {
    select_builtin(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn six_builtin_palettes_have_expected_names_and_default() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(built_in_count(), 6);
        assert_eq!(built_in_name(0), "Vice Violet");
        assert_eq!(built_in_name(5), "Christmas Limited");
        assert_eq!(built_in_name(6), "Vice Violet");
        reset();
        let palette = current();
        assert_eq!(palette.accent, 0xA66BFFFF);
        assert_eq!(palette.accent2, 0xFF3EA5FF);
        assert_eq!(palette.banner_top, 0x2A1450FF);
        assert_eq!(active_id(), "builtin:0");
        assert_eq!(BUILT_INS[0].palette.accent, 0xA66BFFFF);
        assert_eq!(BUILT_INS[1].palette.accent, 0xFF3EA5FF);
        assert_eq!(BUILT_INS[2].palette.accent, 0x2EE6FFFF);
        assert_eq!(BUILT_INS[3].palette.accent, 0xFF8A3DFF);
        assert_eq!(BUILT_INS[4].palette.accent, 0x3CF5BEFF);
        assert_eq!(BUILT_INS[5].palette.accent, 0xFF3B4EFF);
    }

    #[test]
    fn non_holiday_builtins_share_vice_violet_defaults_except_accents() {
        let base = BUILT_INS[0].palette;
        for index in 1..=4 {
            let palette = BUILT_INS[index].palette;
            assert_eq!(palette.banner_top, base.banner_top, "built-in {index}");
            assert_eq!(
                palette.banner_bottom, base.banner_bottom,
                "built-in {index}"
            );
            assert_eq!(palette.panel, base.panel, "built-in {index}");
            assert_eq!(palette.row_stripe, base.row_stripe, "built-in {index}");
            assert_eq!(palette.text, base.text, "built-in {index}");
            assert_eq!(
                palette.text_selected, base.text_selected,
                "built-in {index}"
            );
            assert_eq!(palette.text_dim, base.text_dim, "built-in {index}");
            assert_eq!(palette.text_muted, base.text_muted, "built-in {index}");
            assert_eq!(palette.toggle_on, base.toggle_on, "built-in {index}");
            assert_eq!(palette.toggle_off, base.toggle_off, "built-in {index}");
            assert_eq!(palette.selection_color, palette.accent, "built-in {index}");
        }
    }

    #[test]
    fn valid_ini_overlays_only_supported_colors_on_default_palette() {
        let theme = parse_ini("name = My Theme\naccent = #123abc\ntext=#FFFFFF80\n").unwrap();
        assert_eq!(theme.name, "My Theme");
        assert_eq!(theme.palette.accent, 0x123ABCFF);
        assert_eq!(theme.palette.text, 0xFFFFFF80);
        assert_eq!(theme.palette.panel, BUILT_INS[0].palette.panel);
        assert_eq!(
            theme.palette.selection_color,
            BUILT_INS[0].palette.selection_color
        );
    }

    #[test]
    fn invalid_values_fallback_and_duplicate_keys_use_last_value() {
        let theme =
            parse_ini("# comment\n; comment\nimport=../theme\nlogo_image=oops.png").unwrap();
        assert_eq!(theme.name, "Custom Theme");
        assert_eq!(theme.ignored_keys, ["import", "logo_image"]);
        let duplicate = parse_ini("name=first\nname=last\naccent=#123456\naccent=#654321").unwrap();
        assert_eq!(duplicate.name, "last");
        assert_eq!(duplicate.palette.accent, 0x654321FF);
        let bad = parse_ini("name=x\naccent=#12345\naccent2=0x123456").unwrap();
        assert_eq!(bad.palette.accent, BUILT_INS[0].palette.accent);
        assert_eq!(bad.palette.accent2, BUILT_INS[0].palette.accent2);
        assert!(bad.ignored_keys.is_empty());
    }

    #[test]
    fn filename_fallback_and_builtin_base_are_applied() {
        let theme =
            parse_ini_with_fallback("accent=#010203\nbase = Ocean", "themes/my_ocean.ini").unwrap();
        assert_eq!(theme.name, "my_ocean");
        assert_eq!(theme.palette.banner_top, BUILT_INS[2].palette.banner_top);
        assert_eq!(theme.palette.accent, 0x010203FF);
        assert_eq!(builtin_index("christmas"), Some(5));
    }

    #[test]
    fn unknown_and_path_keys_are_inert_and_values_are_not_retained() {
        let theme =
            parse_ini("name=x\nimport=../../secret.ini\nlogo_image=C:/secret.png\nunknown=value")
                .unwrap();
        assert_eq!(theme.ignored_keys, ["import", "logo_image", "unknown"]);
        assert_eq!(theme.name, "x");
        assert!(!format!("{theme:?}").contains("secret"));
    }

    #[test]
    fn parser_rejects_oversized_line_count_and_truncated_assignments() {
        assert_eq!(
            parse_ini(&"x".repeat(MAX_INPUT_BYTES + 1)),
            Err(ThemeParseError::TooLarge)
        );
        let lines = format!("name=x\n{}", "; ok\n".repeat(MAX_LINES));
        assert_eq!(parse_ini(&lines), Err(ThemeParseError::TooManyLines));
        assert!(parse_ini("name=x\naccent").is_ok());
        assert_eq!(
            parse_ini(&format!("name=x\n{}=x", "k".repeat(MAX_LINE_BYTES))),
            Err(ThemeParseError::LineTooLong)
        );
    }

    #[test]
    fn color_parser_accepts_rgb_and_rgba_hex_digits() {
        assert_eq!(parse_color("#000000"), Some(0x000000FF));
        assert_eq!(parse_color("#ffffff"), Some(0xFFFFFFFF));
        assert_eq!(parse_color("#ffffff80"), Some(0xFFFFFF80));
        assert_eq!(parse_color("#fffffff"), None);
        assert_eq!(parse_color("#gggggg"), None);
    }

    #[test]
    fn custom_ids_are_bounded_and_selection_can_reset() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let definition = parse_ini("name=Custom").unwrap();
        select_custom(definition, "theme/../id");
        assert_eq!(active_id(), "custom:theme..id");
        reset();
        assert_eq!(active_id(), "builtin:0");
    }

    #[test]
    fn import_chain_inherits_then_child_overrides_and_vars_can_chain() {
        let sources = [
            ThemeSource {
                source_id: "base.ini",
                filename: "base.ini",
                contents: "name=Base\n$ink=#112233\npanel=$ink\naccent=#010203",
            },
            ThemeSource {
                source_id: "middle.ini",
                filename: "middle.ini",
                contents: "name=Middle\nimport=base\n$highlight=#AABBCC\naccent=$highlight",
            },
        ];
        let theme = resolve_ini(
            "name=Child\nimport=middle\n$final=$highlight\ntext=$final\naccent=#445566",
            "child.ini",
            "child.ini",
            &sources,
        )
        .unwrap();
        assert_eq!(theme.name, "Child");
        assert_eq!(theme.palette.panel, 0x112233FF);
        assert_eq!(theme.palette.text, 0xAABBCCFF);
        assert_eq!(theme.palette.accent, 0x445566FF);
        let (_, dependencies) = resolve_ini_with_dependencies(
            "name=Child\nimport=middle",
            "child.ini",
            "child.ini",
            &sources,
        )
        .unwrap();
        assert_eq!(dependencies, ["middle.ini", "base.ini"]);
    }

    #[test]
    fn import_cycles_depth_and_path_traversal_fail_closed() {
        let cycle = [
            ThemeSource {
                source_id: "a.ini",
                filename: "a.ini",
                contents: "import=b",
            },
            ThemeSource {
                source_id: "b.ini",
                filename: "b.ini",
                contents: "import=a",
            },
        ];
        assert_eq!(
            resolve_ini("import=a", "root", "root.ini", &cycle),
            Err(ThemeParseError::ImportCycle)
        );
        assert_eq!(
            resolve_ini("import=../outside", "root", "root.ini", &[]),
            Err(ThemeParseError::InvalidImport)
        );
        let deep = [
            ThemeSource {
                source_id: "a",
                filename: "a.ini",
                contents: "import=b",
            },
            ThemeSource {
                source_id: "b",
                filename: "b.ini",
                contents: "import=c",
            },
            ThemeSource {
                source_id: "c",
                filename: "c.ini",
                contents: "import=d",
            },
            ThemeSource {
                source_id: "d",
                filename: "d.ini",
                contents: "import=e",
            },
            ThemeSource {
                source_id: "e",
                filename: "e.ini",
                contents: "accent=#010203",
            },
        ];
        assert_eq!(
            resolve_ini("import=a", "root", "root.ini", &deep),
            Err(ThemeParseError::ImportTooDeep)
        );
    }

    #[test]
    fn missing_import_is_ignored_and_its_value_is_not_retained() {
        let theme = resolve_ini(
            "name=Local\nimport=missing.ini\naccent=#010203",
            "local",
            "local.ini",
            &[],
        )
        .unwrap();
        assert_eq!(theme.palette.accent, 0x010203FF);
        assert_eq!(theme.ignored_keys, ["import"]);
        assert!(!format!("{theme:?}").contains("missing"));
    }

    #[test]
    fn variable_cycles_fail_closed_and_unresolved_variables_keep_color_default() {
        assert_eq!(
            resolve_ini("name=x\n$a=$b\n$b=$a\naccent=$a", "x", "x.ini", &[]),
            Err(ThemeParseError::VariableLimit)
        );
        let unresolved = resolve_ini("name=x\naccent=$missing", "x", "x.ini", &[]).unwrap();
        assert_eq!(unresolved.palette.accent, BUILT_INS[0].palette.accent);
    }

    #[test]
    fn resolver_caps_total_line_count_and_source_catalog() {
        let source = ThemeSource {
            source_id: "large",
            filename: "large.ini",
            contents: &"; line\n".repeat(70),
        };
        let root = format!("import=large\n{}", "; root\n".repeat(70));
        assert_eq!(
            resolve_ini(&root, "root", "root.ini", &[source]),
            Err(ThemeParseError::TooManyLines)
        );
        let too_many: Vec<_> = (0..=MAX_THEME_SOURCES)
            .map(|_| ThemeSource {
                source_id: "same",
                filename: "same.ini",
                contents: "",
            })
            .collect();
        assert_eq!(
            resolve_ini("", "root", "root.ini", &too_many),
            Err(ThemeParseError::TooManySources)
        );
    }
}
