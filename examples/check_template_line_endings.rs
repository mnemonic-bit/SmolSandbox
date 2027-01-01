//! Rebuild semantic template tests with both supported source line endings.

use anyhow::{bail, ensure, Context, Result};
use std::{env, fs, path::Path, process::Command};

fn copy_source(source: &Path, destination: &Path, relative: &Path) -> Result<()> {
    for entry in fs::read_dir(source.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        if matches!(
            path.components()
                .next()
                .and_then(|part| part.as_os_str().to_str()),
            Some(".git" | "target" | "artifacts" | ".smolvm" | ".codebase-memory")
        ) {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            fs::create_dir(destination.join(&path))?;
            copy_source(source, destination, &path)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), destination.join(&path))?;
        } else {
            bail!("unsupported source entry {}", entry.path().display());
        }
    }
    Ok(())
}

fn convert_templates(root: &Path, crlf: bool) -> Result<()> {
    let mut count = 0;
    for entry in fs::read_dir(root.join("templates"))? {
        let path = entry?.path();
        if path
            .extension()
            .is_none_or(|extension| extension != "smlbx")
        {
            continue;
        }
        let lf = fs::read_to_string(&path)?.replace("\r\n", "\n");
        ensure!(
            !lf.contains('\r'),
            "bare carriage return in {}",
            path.display()
        );
        let variant = if crlf { lf.replace('\n', "\r\n") } else { lf };
        fs::write(&path, variant)?;
        count += 1;
    }
    ensure!(count > 0, "no source templates found");
    Ok(())
}

fn check(command: &mut Command, variant: &str, arguments: &[&str]) -> Result<()> {
    let description = format!("{variant}: cargo {}", arguments.join(" "));
    println!("Running {description}");
    let status = command.status().with_context(|| description.clone())?;
    ensure!(status.success(), "{description} failed: {status}");
    Ok(())
}

fn main() -> Result<()> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let copy = tempfile::tempdir().context("cannot create isolated source copy")?;
    copy_source(source, copy.path(), Path::new(""))?;
    let target = copy.path().join("target");
    let mut failures = Vec::new();
    for (variant, crlf) in [("LF", false), ("CRLF", true)] {
        convert_templates(copy.path(), crlf)?;
        for adapter in [false, true] {
            let mut arguments = vec!["test", "--locked", "--lib", "config::tests::"];
            if adapter {
                arguments.extend(["--features", "test-adapter"]);
            }
            let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
            command
                .current_dir(copy.path())
                .env("CARGO_TARGET_DIR", &target)
                .args(&arguments);
            if let Err(error) = check(&mut command, variant, &arguments) {
                failures.push(format!("{error:#}"));
            }
        }
    }
    ensure!(
        failures.is_empty(),
        "template replay failed:\n{}",
        failures.join("\n")
    );
    println!("passed: LF and CRLF compiled template tests with default and test-adapter features");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failing_subprocess_is_reported() {
        let mut command = Command::new(env::current_exe().unwrap());
        command.arg("--invalid-test-harness-option");
        let error = check(&mut command, "CRLF", &["test"]).unwrap_err();
        assert!(error.to_string().contains("CRLF: cargo test failed"));
    }
}
