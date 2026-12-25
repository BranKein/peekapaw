//! The name of the project an agent works in, from the directory it runs in.

use serde::{Deserialize, Serialize};
use std::{
    fmt,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

/// More than any bubble shows. The rest never leaves the hook.
pub(crate) const MAX_CHARACTERS: usize = 64;
/// A `.git` file is one line with one path.
const MAX_GIT_FILE_BYTES: u64 = 8 * 1024;

/// A folder name made safe to draw as one line: short, and without characters
/// that break the line, reorder it or hide in it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProjectName(Arc<str>);

impl ProjectName {
    pub fn new(name: &str) -> Option<Self> {
        let name: String = name
            .chars()
            .filter(|character| !is_unsafe(*character))
            .take(MAX_CHARACTERS)
            .collect();
        let name = name.trim();
        (!name.is_empty()).then(|| Self(name.into()))
    }

    /// For drawing only: it is the user's, so it must not reach a log.
    pub fn text(&self) -> Arc<str> {
        Arc::clone(&self.0)
    }
}

impl fmt::Debug for ProjectName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ProjectName(..)")
    }
}

impl TryFrom<String> for ProjectName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(&name).ok_or("the project name is empty")
    }
}

impl From<ProjectName> for String {
    fn from(name: ProjectName) -> Self {
        name.0.as_ref().to_owned()
    }
}

/// Control characters, line separators, bidirectional controls and what has no
/// width. The zero width joiner stays: it holds emoji and some scripts together.
fn is_unsafe(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'
                ..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        )
}

/// Reads a few directory entries and at most one small file; never starts git.
pub(crate) fn project_name(cwd: &Path, home: Option<&Path>) -> Option<ProjectName> {
    let is_place = |directory: &Path| directory.parent().is_none() || Some(directory) == home;
    if !cwd.is_absolute() || is_place(cwd) {
        return None;
    }
    // A repository in the home folder holds dotfiles, not the project below it.
    for directory in cwd.ancestors().take_while(|directory| !is_place(directory)) {
        let git = directory.join(".git");
        let Ok(metadata) = fs::metadata(&git) else {
            continue;
        };
        if metadata.is_file() {
            let main = main_repository(directory, &git)?;
            return folder_name(main.as_deref().unwrap_or(directory));
        }
        if metadata.is_dir() {
            return folder_name(directory);
        }
    }
    folder_name(cwd)
}

fn folder_name(directory: &Path) -> Option<ProjectName> {
    ProjectName::new(&directory.file_name()?.to_string_lossy())
}

/// The main repository's folder if `git` belongs to a worktree, `Some(None)` if it
/// belongs to a submodule, and `None` if it cannot be read.
fn main_repository(directory: &Path, git: &Path) -> Option<Option<PathBuf>> {
    let mut text = String::new();
    let file = File::open(git).ok()?;
    file.take(MAX_GIT_FILE_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    let target = text.strip_prefix("gitdir:")?.lines().next()?.trim();
    // `<main repository>/.git/worktrees/<name>`, sometimes relative.
    let target = without_dots(&directory.join(target));
    let Some(worktrees) = target
        .parent()
        .filter(|parent| parent.file_name().is_some_and(|name| name == "worktrees"))
    else {
        return Some(None);
    };
    let repository = worktrees.parent()?;
    let name = repository.file_name()?.to_string_lossy();
    Some(Some(if name.starts_with('.') {
        repository.parent()?.to_path_buf()
    } else {
        // A bare repository, often called `<name>.git`.
        repository.with_file_name(name.trim_end_matches(".git"))
    }))
}

fn without_dots(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for component in path.components() {
        if component == Component::ParentDir {
            clean.pop();
        } else {
            clean.push(component);
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn text(name: Option<ProjectName>) -> Option<String> {
        name.map(Into::into)
    }

    #[test]
    fn a_repository_names_every_folder_in_it() {
        let root = tempdir().expect("tempdir");
        let project = root.path().join("한글 project");
        let deep = project.join("crates/app/src");
        fs::create_dir_all(&deep).expect("folders");
        fs::create_dir(project.join(".git")).expect("git");
        for cwd in [&project, &deep] {
            assert_eq!(
                text(project_name(cwd, None)).as_deref(),
                Some("한글 project")
            );
        }
    }

    #[test]
    fn a_worktree_is_named_after_the_main_repository() {
        let root = tempdir().expect("tempdir");
        let at = |path: &str| root.path().join(path);
        // Where T3 Code puts them.
        let worktree = at(".t3/worktrees/main-app/t3code-1a2b");
        fs::create_dir_all(worktree.join("src")).expect("folders");
        let absolute = at("Code/main-app/.git/worktrees/t3code-1a2b");
        for (target, name) in [
            (absolute.display().to_string(), "main-app"),
            (
                "../../../../Code/other/.git/worktrees/x".to_owned(),
                "other",
            ),
            ("/srv/tool.git/worktrees/x".to_owned(), "tool"),
            ("/srv/tool/.bare/worktrees/x".to_owned(), "tool"),
            // A submodule is a project of its own.
            ("../.git/modules/x".to_owned(), "t3code-1a2b"),
        ] {
            fs::write(worktree.join(".git"), format!("gitdir: {target}\n")).expect("write");
            let found = text(project_name(&worktree.join("src"), None));
            assert_eq!(found.as_deref(), Some(name), "{target}");
        }
        for broken in [&b""[..], b"gitdir", b"\xff\xfe", b"gitdir: /worktrees/x"] {
            fs::write(worktree.join(".git"), broken).expect("write");
            assert_eq!(project_name(&worktree, None), None);
        }
    }

    #[test]
    fn without_git_the_folder_names_itself_unless_it_is_no_project() {
        let root = tempdir().expect("tempdir");
        let home = root.path().join("someone");
        let notes = home.join("notes");
        fs::create_dir_all(&notes).expect("folders");
        let name = |cwd: &Path| text(project_name(cwd, Some(&home)));
        assert_eq!(name(&notes).as_deref(), Some("notes"));
        // Dotfiles kept in the home folder do not make it a project.
        fs::create_dir(home.join(".git")).expect("git");
        assert_eq!(name(&notes).as_deref(), Some("notes"));
        assert_eq!(name(&home), None);
        assert_eq!(name(&home.join("")), None);
        for nowhere in ["", "/", "relative/path"] {
            assert_eq!(name(Path::new(nowhere)), None);
        }
    }

    #[test]
    fn hostile_text_becomes_one_short_plain_line() {
        let name = |raw: &str| text(ProjectName::new(raw));
        assert_eq!(
            name("a\u{202e}b\r\nc\u{2028}\u{0}\u{1b}[31md\u{2066}").as_deref(),
            Some("abc[31md")
        );
        assert_eq!(name(" \u{200b}\n\t\u{feff} "), None);
        let long = name(&"가".repeat(5_000)).expect("name");
        assert_eq!(long.chars().count(), MAX_CHARACTERS);
        assert_eq!(name("日本語-中文 👩‍💻").as_deref(), Some("日本語-中文 👩‍💻"));
        let debug = format!("{:?}", ProjectName::new("private"));
        assert!(!debug.contains("private"));
    }
}
