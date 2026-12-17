//! `gitgroove-scan`: lee el historial de un repo con `git2` y emite
//! `Vec<CommitEvent>`. Solo lectura: nunca modifica el repo.

use git2::{DiffOptions, Repository, Sort};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("no es un repo git: {0}")]
    NotARepo(String),
    #[error("error de git: {0}")]
    Git(#[from] git2::Error),
}

/// Un commit como evento musical potencial.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitEvent {
    /// Hash corto (8 caracteres).
    pub hash: String,
    pub author: String,
    pub email: String,
    /// Timestamp Unix.
    pub ts: i64,
    /// Mensaje (primera línea).
    pub message: String,
    /// Líneas añadidas.
    pub added: usize,
    /// Líneas eliminadas.
    pub deleted: usize,
    /// nº de archivos tocados.
    pub files: usize,
    /// ¿Es un merge commit?
    pub is_merge: bool,
    /// Tags apuntando a este commit (ej: "v1.0.0").
    pub tags: Vec<String>,
}

/// Opciones de escaneo.
#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    /// nº máximo de commits (None = todos).
    pub max_commits: Option<usize>,
    /// excluir merges.
    pub no_merges: bool,
    /// solo commits desde esta fecha (Unix ts).
    pub since: Option<i64>,
    /// solo commits hasta esta fecha.
    pub until: Option<i64>,
    /// solo commits que toquen este path.
    pub path: Option<String>,
}

/// Escanea el repo en `path`.
pub fn scan(path: &Path, opts: &ScanOptions) -> Result<Vec<CommitEvent>, ScanError> {
    let repo =
        Repository::open(path).map_err(|_| ScanError::NotARepo(path.display().to_string()))?;
    scan_repo(&repo, opts)
}

/// Escanea un `Repository` ya abierto.
pub fn scan_repo(repo: &Repository, opts: &ScanOptions) -> Result<Vec<CommitEvent>, ScanError> {
    // Mapa commit → tags
    let mut tags_by_commit: std::collections::HashMap<git2::Oid, Vec<String>> =
        std::collections::HashMap::new();
    for name in repo.tag_names(None)?.iter().flatten() {
        if let Ok(reference) = repo.revparse_single(name) {
            if let Ok(commit) = reference.peel_to_commit() {
                tags_by_commit
                    .entry(commit.id())
                    .or_default()
                    .push(name.to_string());
            }
        }
    }

    let mut revwalk = repo.revwalk()?;
    revwalk.set_sorting(Sort::TIME)?;
    revwalk.push_head()?;

    let mut events = Vec::new();
    for oid in revwalk {
        let oid = oid?;
        let commit = repo.find_commit(oid)?;

        if let Some(since) = opts.since {
            if commit.time().seconds() < since {
                continue;
            }
        }
        if let Some(until) = opts.until {
            if commit.time().seconds() > until {
                continue;
            }
        }

        let is_merge = commit.parent_count() > 1;
        if opts.no_merges && is_merge {
            continue;
        }

        // Diff stats respecto al primer padre
        let mut added = 0;
        let mut deleted = 0;
        let mut files = 0;
        if let Some(parent) = commit.parents().next() {
            let mut diff_opts = DiffOptions::new();
            if let Some(p) = &opts.path {
                diff_opts.pathspec(p);
            }
            if let Ok(diff) = repo.diff_tree_to_tree(
                Some(&parent.tree()?),
                Some(&commit.tree()?),
                Some(&mut diff_opts),
            ) {
                if let Ok(stats) = diff.stats() {
                    added = stats.insertions();
                    deleted = stats.deletions();
                    files = stats.files_changed();
                }
            }
        } else {
            // commit inicial: contar todo el árbol
            if let Ok(tree) = commit.tree() {
                files = tree.len();
                if let Ok(diff) = repo.diff_tree_to_tree(None, Some(&tree), None) {
                    if let Ok(stats) = diff.stats() {
                        added = stats.insertions();
                    }
                }
            }
        }

        let author = commit.author().name().unwrap_or("unknown").to_string();
        let email = commit.author().email().unwrap_or("").to_string();
        let message = commit
            .message()
            .unwrap_or("")
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        let hash = oid.to_string()[..8].to_string();

        events.push(CommitEvent {
            hash,
            author,
            email,
            ts: commit.time().seconds(),
            message,
            added,
            deleted,
            files,
            is_merge,
            tags: tags_by_commit.get(&oid).cloned().unwrap_or_default(),
        });

        if let Some(max) = opts.max_commits {
            if events.len() >= max {
                break;
            }
        }
    }

    // revwalk con Sort::TIME da newest-first; invertimos a cronológico ascendente.
    events.reverse();
    Ok(events)
}

/// Hash estable de un autor → índice de instrumento.
pub fn author_instrument_index(email: &str, n_instruments: usize) -> usize {
    let h = blake3::hash(email.as_bytes());
    (h.as_bytes()[0] as usize) % n_instruments.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_repo(dir: &Path) {
        let repo = Repository::init(dir).unwrap();
        let sig = git2::Signature::now("Alice", "alice@test.co").unwrap();
        std::fs::write(dir.join("a.txt"), "hello").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("a.txt")).unwrap();
        index.write().unwrap();
        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "feat: initial", &tree, &[])
            .unwrap();
        drop(tree);
        // segundo commit
        std::fs::write(dir.join("a.txt"), "hello world\nmore").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("a.txt")).unwrap();
        index.write().unwrap();
        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        let parent = repo.head().unwrap().peel_to_commit().unwrap();
        repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            "fix: more lines",
            &tree,
            &[&parent],
        )
        .unwrap();
        drop(tree);
        // tag
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        repo.tag("v0.1.0", &head.as_object(), &sig, "release", false)
            .unwrap();
    }

    #[test]
    fn scan_finds_commits() {
        let dir = tempfile::tempdir().unwrap();
        make_repo(dir.path());
        let repo = Repository::open(dir.path()).unwrap();
        let events = scan_repo(&repo, &ScanOptions::default()).unwrap();
        assert_eq!(events.len(), 2);
        // orden cronológico ascendente: el inicial primero
        let msgs: Vec<&str> = events.iter().map(|e| e.message.as_str()).collect();
        assert!(msgs.contains(&"feat: initial"));
        assert!(msgs.contains(&"fix: more lines"));
        assert_eq!(events[0].message, "feat: initial"); // mismo segundo, pero estable
        assert!(events[1].added > 0);
        assert_eq!(events[1].tags, vec!["v0.1.0".to_string()]);
    }

    #[test]
    fn max_commits_works() {
        let dir = tempfile::tempdir().unwrap();
        make_repo(dir.path());
        let repo = Repository::open(dir.path()).unwrap();
        let events = scan_repo(
            &repo,
            &ScanOptions {
                max_commits: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn author_index_stable() {
        let a = author_instrument_index("a@b.co", 4);
        let b = author_instrument_index("a@b.co", 4);
        assert_eq!(a, b);
        assert!(a < 4);
    }
}
