//! M24: no text reaches a log. The library crates (core, methods, session, config, ffi) do not
//! log, do not open the network and do not start processes in production code, and depend on no
//! crate outside the workspace, so a typed word cannot leave through them.
//!
//! The scan is textual. It skips comment lines and the `#[cfg(test)]` module of each file, and it
//! is a regression guard, not a proof. The command-line tool is not scanned: printing is its job,
//! and its output is the text the user asked for.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const LIBRARY_CRATES: &[&str] = &["core", "methods", "session", "config", "ffi"];

/// Calls and modules that would write or send text.
const FORBIDDEN: &[&str] = &[
    "println!",
    "eprintln!",
    "print!",
    "eprint!",
    "dbg!",
    "log::",
    "tracing::",
    "std::io::stdout",
    "std::io::stderr",
    "std::net",
    "TcpStream",
    "UdpSocket",
    "std::process",
    "Command::new",
];

fn workspace_crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            rust_files(&path, out)?;
        } else if path.extension() == Some(OsStr::new("rs")) {
            out.push(path);
        }
    }
    Ok(())
}

/// The lines of a file before its test module.
fn production_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .take_while(|line| line.trim() != "#[cfg(test)]")
}

#[test]
fn the_library_crates_neither_log_nor_reach_the_network() {
    let mut hits = Vec::new();
    let mut files_checked = 0usize;
    for name in LIBRARY_CRATES {
        let crate_dir = workspace_crates().join(format!("drakey-{name}"));
        let src = crate_dir.join("src");
        let mut files = Vec::new();
        let read = rust_files(&src, &mut files);
        assert!(read.is_ok(), "cannot read the sources of {}", src.display());
        assert!(!files.is_empty(), "no sources under {}", src.display());
        for file in files {
            files_checked += 1;
            let text = fs::read_to_string(&file).expect("read a source file");
            for (index, line) in production_lines(&text).enumerate() {
                let code = line.trim_start();
                if code.starts_with("//") {
                    continue;
                }
                if let Some(word) = FORBIDDEN.iter().find(|word| code.contains(**word)) {
                    hits.push(format!("{}:{}: {word}", file.display(), index + 1));
                }
            }
        }
    }
    assert!(files_checked > 0, "no source file was scanned");
    assert!(
        hits.is_empty(),
        "production code logs or reaches the network:\n{}",
        hits.join("\n")
    );
}

#[test]
fn the_library_crates_depend_only_on_the_workspace() {
    for name in LIBRARY_CRATES {
        let crate_dir = workspace_crates().join(format!("drakey-{name}"));
        let manifest = crate_dir.join("Cargo.toml");
        let text = fs::read_to_string(&manifest).expect("read a manifest");
        let mut in_dependencies = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_dependencies = line == "[dependencies]";
                continue;
            }
            if in_dependencies && !line.is_empty() && !line.starts_with('#') {
                assert!(
                    line.contains("path ="),
                    "drakey-{name} depends on a crate outside the workspace: {line}"
                );
            }
        }
    }
}
