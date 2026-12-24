use super::errors::{CommandError, CommandErrorKind};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// Supported known Windows user directories for D5.1 directory navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnownDirectory {
    Downloads,
    Desktop,
    Documents,
}

impl KnownDirectory {
    pub fn folder_name(self) -> &'static str {
        match self {
            KnownDirectory::Downloads => "Downloads",
            KnownDirectory::Desktop => "Desktop",
            KnownDirectory::Documents => "Documents",
        }
    }

    pub fn display_name(self) -> &'static str {
        self.folder_name()
    }
}

/// Resolves the base path for a known user directory using `USERPROFILE`.
pub fn resolve_known_directory(dir: KnownDirectory) -> Result<PathBuf, CommandError> {
    let profile = std::env::var_os("USERPROFILE").ok_or_else(|| {
        CommandError::new(
            CommandErrorKind::ExecutionFailed,
            "Could not resolve Windows USERPROFILE directory.",
            dir.folder_name(),
            None,
        )
    })?;
    Ok(PathBuf::from(profile).join(dir.folder_name()))
}

/// Strips the Windows verbatim extended-length prefix (`\\?\`) produced by
/// `std::fs::canonicalize` so `explorer.exe` receives a standard path.
pub fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{stripped}"))
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

/// Validates that an optional relative subfolder stays strictly within `base_dir`,
/// blocking `..` traversal, absolute paths, drive prefixes, and null bytes.
pub fn validate_target_directory(
    base_dir: &Path,
    relative_sub: Option<&str>,
    raw_input: &str,
) -> Result<PathBuf, CommandError> {
    if !base_dir.exists() || !base_dir.is_dir() {
        return Err(CommandError::new(
            CommandErrorKind::ExecutionFailed,
            format!(
                "Directory \"{}\" does not exist or is not accessible.",
                base_dir.display()
            ),
            raw_input,
            None,
        ));
    }

    let canonical_base = std::fs::canonicalize(base_dir).map_err(|e| {
        CommandError::new(
            CommandErrorKind::ExecutionFailed,
            format!("Failed to access base directory: {e}"),
            raw_input,
            None,
        )
    })?;

    let candidate = match relative_sub.map(str::trim).filter(|s| !s.is_empty()) {
        None => canonical_base.clone(),
        Some(sub) => {
            if sub.contains('\0') {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    "Directory argument contains invalid null character.",
                    raw_input,
                    None,
                ));
            }

            let rel = Path::new(sub);
            if rel.is_absolute() {
                return Err(CommandError::new(
                    CommandErrorKind::PermissionDenied,
                    "Absolute paths are not allowed inside known directory commands.",
                    raw_input,
                    None,
                ));
            }

            for component in rel.components() {
                match component {
                    Component::Normal(_) | Component::CurDir => {}
                    Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                        return Err(CommandError::new(
                            CommandErrorKind::PermissionDenied,
                            "Path traversal or root prefixes are not allowed.",
                            raw_input,
                            None,
                        ));
                    }
                }
            }

            let joined = canonical_base.join(rel);
            if !joined.exists() || !joined.is_dir() {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    format!("Subfolder \"{sub}\" does not exist."),
                    raw_input,
                    None,
                ));
            }

            let canonical_joined = std::fs::canonicalize(&joined).map_err(|e| {
                CommandError::new(
                    CommandErrorKind::ExecutionFailed,
                    format!("Failed to resolve subfolder: {e}"),
                    raw_input,
                    None,
                )
            })?;

            if !canonical_joined.starts_with(&canonical_base) {
                return Err(CommandError::new(
                    CommandErrorKind::PermissionDenied,
                    "Resolved path escapes the allowed directory.",
                    raw_input,
                    None,
                ));
            }

            canonical_joined
        }
    };

    Ok(strip_windows_verbatim_prefix(&candidate))
}

/// Resolves and validates Windows `explorer.exe` strictly from `%WINDIR%`.
pub fn locate_explorer_executable() -> Result<PathBuf, CommandError> {
    let windir = std::env::var_os("WINDIR")
        .or_else(|| std::env::var_os("SystemRoot"))
        .ok_or_else(|| {
            CommandError::new(
                CommandErrorKind::ExecutionFailed,
                "Could not locate Windows directory (WINDIR).",
                "explorer.exe",
                None,
            )
        })?;
    let explorer = PathBuf::from(windir).join("explorer.exe");
    if !explorer.exists() || !explorer.is_file() {
        return Err(CommandError::new(
            CommandErrorKind::ExecutionFailed,
            format!("Validated explorer executable not found at \"{}\".", explorer.display()),
            "explorer.exe",
            None,
        ));
    }
    Ok(explorer)
}

/// Opens a validated directory path in Windows Explorer without invoking any shell.
pub fn open_directory_in_explorer(target_dir: &Path, raw_input: &str) -> Result<(), CommandError> {
    let explorer = locate_explorer_executable()?;
    Command::new(explorer)
        .arg(target_dir)
        .spawn()
        .map_err(|e| {
            CommandError::new(
                CommandErrorKind::ExecutionFailed,
                format!("Failed to open directory in File Explorer: {e}"),
                raw_input,
                None,
            )
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pivot_dir_test_{label}_{nanos}"));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn strips_windows_verbatim_prefixes() {
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\C:\Users\Test\Downloads")),
            PathBuf::from(r"C:\Users\Test\Downloads")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\UNC\server\share\dir")),
            PathBuf::from(r"\\server\share\dir")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"C:\Users\Test")),
            PathBuf::from(r"C:\Users\Test")
        );
    }

    #[test]
    fn allows_base_dir_and_valid_relative_subfolder() {
        let base = unique_temp_dir("valid");
        let sub = base.join("Projects");
        std::fs::create_dir_all(&sub).unwrap();

        let resolved_base = validate_target_directory(&base, None, "/downloads").unwrap();
        let resolved_sub =
            validate_target_directory(&base, Some("Projects"), "/downloads Projects").unwrap();
        assert!(resolved_sub.starts_with(&resolved_base));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn blocks_parent_traversal_absolute_paths_and_null_bytes() {
        let base = unique_temp_dir("traversal");

        for bad in [
            "..",
            r"..\Windows",
            r"sub\..\..\Windows",
            r"C:\Windows",
            r"\Windows",
            "bad\0name",
        ] {
            let err = validate_target_directory(&base, Some(bad), bad).unwrap_err();
            assert!(
                matches!(
                    err.kind,
                    CommandErrorKind::PermissionDenied | CommandErrorKind::InvalidArguments
                ),
                "unexpected error for {bad}: {err:?}"
            );
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_nonexistent_base_and_missing_subfolder() {
        let base = unique_temp_dir("missing");
        let missing_base = base.join("does-not-exist");

        assert_eq!(
            validate_target_directory(&missing_base, None, "/downloads")
                .unwrap_err()
                .kind,
            CommandErrorKind::ExecutionFailed
        );
        assert_eq!(
            validate_target_directory(&base, Some("nope"), "/downloads nope")
                .unwrap_err()
                .kind,
            CommandErrorKind::InvalidArguments
        );

        let _ = std::fs::remove_dir_all(&base);
    }
}
