/*
 * This file is part of discord-presence. Extension for Zed that adds support for Discord Rich Presence using LSP.
 *
 * Copyright (c) 2024 Steinhübl
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>
 */

use regex::{Regex, RegexBuilder};
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::Document;

static LANGUAGE_MAP: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../assets/languages.json")).unwrap());

// Activity rendering and placeholder expansion can both ask for the same
// language. Build each expression only once, outside the update path.
static PATTERNS: LazyLock<Vec<(Regex, &'static str)>> =
    LazyLock::new(|| compile_patterns(&LANGUAGE_MAP));

fn compile_patterns(map: &HashMap<String, String>) -> Vec<(Regex, &str)> {
    map.iter()
        .filter_map(|(key, language)| {
            let pattern = key.strip_prefix("regex:")?;
            let regex = RegexBuilder::new(pattern)
                .case_insensitive(true)
                .build()
                .ok()?;
            Some((regex, language.as_str()))
        })
        .collect()
}

pub fn get_language(document: &Document) -> String {
    let filename = document
        .get_filename()
        .unwrap_or_else(|_| "unknown".to_string());
    if let Some(language) = LANGUAGE_MAP.get(&filename) {
        return language.clone();
    }

    let extension = format!(".{}", document.get_extension());
    for (regex, language) in PATTERNS.iter() {
        if regex.is_match(&filename) || regex.is_match(&extension) {
            return (*language).to_owned();
        }
    }

    LANGUAGE_MAP
        .get(&extension)
        .cloned()
        .unwrap_or_else(|| "text".to_owned())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tower_lsp::lsp_types::Url;

    use super::*;

    #[test]
    fn test_unicode_perl() {
        let url = Url::parse("file:///home/user/project/file.php").unwrap();
        let workspace_root = Path::new("/home/user/project");

        let document = Document::new(&url, workspace_root, None);
        let lang = get_language(&document);
        assert_eq!(lang, "php");
    }

    #[test]
    fn repeated_lookups_preserve_config_rules_and_extension_fallbacks() {
        for _ in 0..2 {
            for (file, expected) in [
                ("main.rs", "rust"),
                ("vite.config.ts", "viteconfig"),
                ("Dockerfile", "docker"),
                ("file.PY", "python"),
                ("file.unknownextension", "text"),
            ] {
                let url = Url::parse(&format!("file:///home/user/project/{file}")).unwrap();
                let doc = Document::new(&url, Path::new("/home/user/project"), None);
                assert_eq!(get_language(&doc), expected, "{file}");
            }
        }
    }

    #[test]
    fn unsupported_patterns_do_not_disable_other_rules() {
        let map = HashMap::from([
            ("regex:(?!unsupported)".to_owned(), "ignored".to_owned()),
            ("regex:^dockerfile$".to_owned(), "docker".to_owned()),
            (".rs".to_owned(), "rust".to_owned()),
        ]);
        let patterns = compile_patterns(&map);
        assert_eq!(patterns.len(), 1);
        assert!(patterns[0].0.is_match("Dockerfile"));
        assert_eq!(patterns[0].1, "docker");
    }
}
