use super::directories::strip_windows_verbatim_prefix;
use super::errors::{CommandError, CommandErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

const YOUTUBE_URL: &str = "https://www.youtube.com";

/// Explicitly allowlisted Windows applications for D5.2.
/// No arbitrary executable paths or shell commands are permitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllowedApp {
    Chrome,
    Notepad,
    Calculator,
    VsCode,
    Youtube,
}

impl AllowedApp {
    pub fn display_name(self) -> &'static str {
        match self {
            AllowedApp::Chrome => "Google Chrome",
            AllowedApp::Notepad => "Notepad",
            AllowedApp::Calculator => "Calculator",
            AllowedApp::VsCode => "Visual Studio Code",
            AllowedApp::Youtube => "YouTube (via Chrome)",
        }
    }
}

fn candidate_paths(app: AllowedApp) -> Vec<PathBuf> {
    let mut out = Vec::new();
    match app {
        AllowedApp::Chrome | AllowedApp::Youtube => {
            if let Some(pf) = std::env::var_os("ProgramFiles") {
                out.push(PathBuf::from(pf).join(r"Google\Chrome\Application\chrome.exe"));
            }
            if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
                out.push(PathBuf::from(pf86).join(r"Google\Chrome\Application\chrome.exe"));
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                out.push(PathBuf::from(local).join(r"Google\Chrome\Application\chrome.exe"));
            }
        }
        AllowedApp::Notepad => {
            if let Some(win) = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot")) {
                out.push(PathBuf::from(win).join(r"System32\notepad.exe"));
            }
        }
        AllowedApp::Calculator => {
            if let Some(win) = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot")) {
                out.push(PathBuf::from(win).join(r"System32\calc.exe"));
            }
        }
        AllowedApp::VsCode => {
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                out.push(PathBuf::from(local).join(r"Programs\Microsoft VS Code\Code.exe"));
            }
            if let Some(pf) = std::env::var_os("ProgramFiles") {
                out.push(PathBuf::from(pf).join(r"Microsoft VS Code\Code.exe"));
            }
        }
    }
    out
}

/// Locates the first existing, validated executable file from an app's allowlist.
pub fn resolve_first_existing(candidates: &[PathBuf], app: AllowedApp, raw_input: &str) -> Result<PathBuf, CommandError> {
    for candidate in candidates {
        if candidate.exists() && candidate.is_file() {
            return Ok(candidate.clone());
        }
    }
    Err(CommandError::new(
        CommandErrorKind::CommandUnavailable,
        format!(
            "{} executable was not found in any allowlisted installation path.",
            app.display_name()
        ),
        raw_input,
        None,
    ))
}

pub fn locate_app_executable(app: AllowedApp, raw_input: &str) -> Result<PathBuf, CommandError> {
    resolve_first_existing(&candidate_paths(app), app, raw_input)
}

/// Validates optional arguments strictly per application to block flag injection,
/// unsafe URI schemes, null bytes, and nonexistent filesystem targets.
pub fn validate_app_args(
    app: AllowedApp,
    args: &[String],
    raw_input: &str,
) -> Result<Vec<String>, CommandError> {
    for arg in args {
        if arg.contains('\0') {
            return Err(CommandError::new(
                CommandErrorKind::InvalidArguments,
                "Argument contains an invalid null character.",
                raw_input,
                None,
            ));
        }
        if arg.starts_with('-') {
            return Err(CommandError::new(
                CommandErrorKind::PermissionDenied,
                format!("Command-line flags are not allowed for {}.", app.display_name()),
                raw_input,
                None,
            ));
        }
    }

    match app {
        AllowedApp::Calculator => {
            if !args.is_empty() {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    "Calculator does not accept arguments.",
                    raw_input,
                    None,
                ));
            }
            Ok(Vec::new())
        }
        AllowedApp::Youtube => {
            if !args.is_empty() {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    "YouTube launcher does not accept arguments.",
                    raw_input,
                    None,
                ));
            }
            Ok(vec![YOUTUBE_URL.to_string()])
        }
        AllowedApp::Chrome => {
            let mut validated = Vec::with_capacity(args.len());
            for arg in args {
                let lower = arg.to_ascii_lowercase();
                let is_http = lower.starts_with("https://") || lower.starts_with("http://");
                if !is_http || arg.chars().any(char::is_whitespace) {
                    return Err(CommandError::new(
                        CommandErrorKind::InvalidArguments,
                        format!(
                            "Chrome only accepts valid http:// or https:// URLs (got \"{arg}\")."
                        ),
                        raw_input,
                        None,
                    ));
                }
                validated.push(arg.clone());
            }
            Ok(validated)
        }
        AllowedApp::Notepad => {
            if args.len() > 1 {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    "Notepad accepts at most one file path argument.",
                    raw_input,
                    None,
                ));
            }
            let Some(raw_path) = args.first() else {
                return Ok(Vec::new());
            };
            let path = Path::new(raw_path);
            if !path.exists() || !path.is_file() {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    format!("File \"{raw_path}\" does not exist."),
                    raw_input,
                    None,
                ));
            }
            let canonical = std::fs::canonicalize(path).map_err(|e| {
                CommandError::new(
                    CommandErrorKind::ExecutionFailed,
                    format!("Failed to resolve file path: {e}"),
                    raw_input,
                    None,
                )
            })?;
            Ok(vec![strip_windows_verbatim_prefix(&canonical)
                .to_string_lossy()
                .to_string()])
        }
        AllowedApp::VsCode => {
            if args.len() > 1 {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    "VS Code accepts at most one file or folder path argument.",
                    raw_input,
                    None,
                ));
            }
            let Some(raw_path) = args.first() else {
                return Ok(Vec::new());
            };
            let path = Path::new(raw_path);
            if !path.exists() {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    format!("Path \"{raw_path}\" does not exist."),
                    raw_input,
                    None,
                ));
            }
            let canonical = std::fs::canonicalize(path).map_err(|e| {
                CommandError::new(
                    CommandErrorKind::ExecutionFailed,
                    format!("Failed to resolve path: {e}"),
                    raw_input,
                    None,
                )
            })?;
            Ok(vec![strip_windows_verbatim_prefix(&canonical)
                .to_string_lossy()
                .to_string()])
        }
    }
}

/// Spawns an allowlisted application directly with validated arguments (no shell).
pub fn launch_allowed_app(
    app: AllowedApp,
    args: &[String],
    raw_input: &str,
) -> Result<String, CommandError> {
    let exe = locate_app_executable(app, raw_input)?;
    let validated_args = validate_app_args(app, args, raw_input)?;

    Command::new(&exe)
        .args(&validated_args)
        .spawn()
        .map_err(|e| {
            CommandError::new(
                CommandErrorKind::ExecutionFailed,
                format!("Failed to launch {}: {e}", app.display_name()),
                raw_input,
                None,
            )
        })?;

    Ok(format!("Launched {}.", app.display_name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pivot_launch_test_{label}_{nanos}"));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn resolves_first_existing_allowlisted_candidate() {
        let dir = unique_temp_dir("candidates");
        let missing = dir.join("missing.exe");
        let present = dir.join("chrome.exe");
        std::fs::write(&present, b"stub").unwrap();

        let found = resolve_first_existing(&[missing, present.clone()], AllowedApp::Chrome, ">chrome")
            .expect("finds present candidate");
        assert_eq!(found, present);

        let err = resolve_first_existing(&[dir.join("none.exe")], AllowedApp::Chrome, ">chrome")
            .unwrap_err();
        assert_eq!(err.kind, CommandErrorKind::CommandUnavailable);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn blocks_flags_and_null_bytes_for_all_apps() {
        for app in [
            AllowedApp::Chrome,
            AllowedApp::Notepad,
            AllowedApp::Calculator,
            AllowedApp::VsCode,
            AllowedApp::Youtube,
        ] {
            assert_eq!(
                validate_app_args(app, &["--remote-debugging-port=9222".into()], "test")
                    .unwrap_err()
                    .kind,
                CommandErrorKind::PermissionDenied
            );
            assert_eq!(
                validate_app_args(app, &["bad\0arg".into()], "test")
                    .unwrap_err()
                    .kind,
                CommandErrorKind::InvalidArguments
            );
        }
    }

    #[test]
    fn validates_chrome_urls_and_youtube_target() {
        assert_eq!(
            validate_app_args(AllowedApp::Chrome, &["https://example.com".into()], ">chrome")
                .unwrap(),
            vec!["https://example.com"]
        );
        assert_eq!(
            validate_app_args(AllowedApp::Chrome, &["file:///C:/Windows".into()], ">chrome")
                .unwrap_err()
                .kind,
            CommandErrorKind::InvalidArguments
        );
        assert_eq!(
            validate_app_args(AllowedApp::Chrome, &["javascript:alert(1)".into()], ">chrome")
                .unwrap_err()
                .kind,
            CommandErrorKind::InvalidArguments
        );
        assert_eq!(
            validate_app_args(AllowedApp::Youtube, &[], ">youtube").unwrap(),
            vec![YOUTUBE_URL]
        );
        assert_eq!(
            validate_app_args(AllowedApp::Calculator, &["extra".into()], ">calc")
                .unwrap_err()
                .kind,
            CommandErrorKind::InvalidArguments
        );
    }

    #[test]
    fn validates_existing_paths_for_notepad_and_vscode() {
        let dir = unique_temp_dir("paths");
        let file = dir.join("notes.txt");
        std::fs::write(&file, b"hello").unwrap();

        let note_args =
            validate_app_args(AllowedApp::Notepad, &[file.to_string_lossy().into()], ">notepad")
                .unwrap();
        assert_eq!(note_args.len(), 1);
        assert_eq!(
            validate_app_args(AllowedApp::Notepad, &[dir.to_string_lossy().into()], ">notepad")
                .unwrap_err()
                .kind,
            CommandErrorKind::InvalidArguments
        );

        let code_args =
            validate_app_args(AllowedApp::VsCode, &[dir.to_string_lossy().into()], ">vscode")
                .unwrap();
        assert_eq!(code_args.len(), 1);
        assert_eq!(
            validate_app_args(
                AllowedApp::VsCode,
                &[dir.join("missing").to_string_lossy().into()],
                ">vscode"
            )
            .unwrap_err()
            .kind,
            CommandErrorKind::InvalidArguments
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
