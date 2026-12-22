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

use crate::error::{PresenceError, Result};
use std::path::{Component, Path, Prefix};

#[derive(Debug)]
pub struct WorkspaceService {
    name: String,
    path: Option<String>,
}

impl WorkspaceService {
    pub fn new() -> Self {
        Self {
            name: String::new(),
            path: None,
        }
    }

    pub fn set_workspace(&mut self, workspace_path: &Path) -> Result<()> {
        let name = workspace_path
            .file_name()
            .or_else(|| {
                // On a UNC root the share belongs to the prefix. Only use it
                // for the root itself, never for a path that ends in "..".
                let mut parts = workspace_path.components();
                let Component::Prefix(prefix) = parts.next()? else {
                    return None;
                };
                if !matches!(parts.next(), None | Some(Component::RootDir))
                    || parts.next().is_some()
                {
                    return None;
                }
                match prefix.kind() {
                    Prefix::UNC(_, share) | Prefix::VerbatimUNC(_, share) if !share.is_empty() => {
                        Some(share)
                    }
                    _ => None,
                }
            })
            .ok_or_else(|| PresenceError::Config("Invalid workspace path".to_string()))?
            .to_str()
            .ok_or_else(|| PresenceError::Config("Invalid workspace path encoding".to_string()))?;

        let path = workspace_path
            .to_str()
            .ok_or_else(|| PresenceError::Config("Invalid workspace path encoding".to_string()))?;

        self.name = name.to_string();
        self.path = Some(path.to_string());

        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_workspace_does_not_replace_the_previous_one() {
        let mut workspace = WorkspaceService::new();
        workspace.set_workspace(Path::new("project")).unwrap();
        assert!(workspace.set_workspace(Path::new("")).is_err());
        assert_eq!(workspace.name(), "project");
        assert_eq!(workspace.path(), Some("project"));
    }

    #[cfg(windows)]
    #[test]
    fn unc_roots_display_the_share_without_the_host() {
        let mut workspace = WorkspaceService::new();
        for path in [
            r"\\server\repo",
            r"\\192.0.2.1\repo\",
            r"\\?\UNC\server\repo",
        ] {
            workspace.set_workspace(Path::new(path)).unwrap();
            assert_eq!(workspace.name(), "repo");
            assert_eq!(workspace.path(), Some(path));
        }
    }

    #[cfg(windows)]
    #[test]
    fn unc_children_use_the_directory_name_and_reject_parent_paths() {
        let mut workspace = WorkspaceService::new();
        workspace
            .set_workspace(Path::new(r"\\server\repo\src"))
            .unwrap();
        assert_eq!(workspace.name(), "src");
        for path in [r"\\server\repo\..", r"\\server\repo\src\..", r"C:\"] {
            assert!(workspace.set_workspace(Path::new(path)).is_err());
        }
    }
}
