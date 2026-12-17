//! Reads what Go printed in a terminal and finds the lines it complains about.

use language::{
    Diagnostic, DiagnosticEntry, DiagnosticMessage, DiagnosticSeverity, DiagnosticSourceKind,
    LanguageServerId, PointUtf16, RUN_OUTPUT_SOURCE, Unclipped,
};
use std::path::{Path, PathBuf};

/// Problems are kept per language server. No real one gets this id.
pub(crate) const SERVER: LanguageServerId = LanguageServerId(usize::MAX);

pub(crate) fn problems(failures: Vec<Failure>) -> Vec<DiagnosticEntry<Unclipped<PointUtf16>>> {
    let mut problems = failures
        .into_iter()
        .enumerate()
        .map(|(group_id, failure)| {
            let column = failure.column.unwrap_or(0);
            let at = |column| Unclipped(PointUtf16::new(failure.row, column));
            DiagnosticEntry::new(
                at(column)..at(column + 1),
                Diagnostic {
                    source: Some(RUN_OUTPUT_SOURCE.to_string()),
                    severity: DiagnosticSeverity::ERROR,
                    message: DiagnosticMessage::from(failure.message.as_str()),
                    source_kind: DiagnosticSourceKind::Other,
                    group_id,
                    is_primary: true,
                    is_disk_based: true,
                    underline: failure.column.is_some(),
                    ..Default::default()
                },
            )
        })
        .collect::<Vec<_>>();
    problems.sort_by_key(|problem| problem.range.start);
    problems
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    /// As Go printed it: tests give the file's name alone, the compiler a path.
    file: PathBuf,
    package: Option<String>,
    /// Counted from zero.
    pub row: u32,
    /// Counted from zero, in bytes.
    pub column: Option<u32>,
    pub message: String,
}

/// The failures of a Go run, or `None` if this is not the output of one.
pub(crate) fn read(output: &str) -> Option<Vec<Failure>> {
    let mut is_go = false;
    let mut failures: Vec<Failure> = Vec::new();
    let mut package_start = 0;
    let mut message_indent = None;
    let mut panic: Option<String> = None;

    for line in output.lines() {
        let text = line.trim_start();
        let indent = line.len() - text.len();

        if line.starts_with("FAIL\t") || line.starts_with("ok  \t") || line.starts_with("--- FAIL:")
        {
            is_go = true;
        }
        if let Some(rest) = line.strip_prefix("FAIL\t") {
            let package = rest.split([' ', '\t']).next().unwrap_or_default();
            for failure in &mut failures[package_start..] {
                failure.package = Some(package.to_string());
            }
            package_start = failures.len();
            panic = None;
        } else if let Some(message) = line.strip_prefix("panic: ") {
            let message = message.split(" [recovered").next().unwrap_or(message);
            panic = Some(format!("panic: {message}"));
        } else if let Some(message) = panic.as_ref().filter(|_| line.starts_with('\t')) {
            // The first frame outside Go itself is where it went wrong.
            let frame = text.split(" +0x").next().unwrap_or(text);
            if let Some((file, row)) = frame.rsplit_once(':')
                && let Ok(row) = row.parse::<u32>()
                && !["/src/testing/", "/src/runtime/"]
                    .iter()
                    .any(|go| file.contains(go))
            {
                failures.push(Failure {
                    file: file.into(),
                    package: None,
                    row: row.saturating_sub(1),
                    column: None,
                    message: message.clone(),
                });
                panic = None;
            }
        } else if let Some(failure) = location(text, indent > 0) {
            message_indent = (indent > 0).then_some(indent);
            failures.push(failure);
            continue;
        } else if message_indent.is_some_and(|start| indent > start)
            && !text.starts_with("--- ")
            && let Some(failure) = failures.last_mut()
        {
            failure.message.push('\n');
            failure.message.push_str(text);
            continue;
        }
        message_indent = None;
    }
    is_go.then_some(failures)
}

/// `file.go:24: message` from a test, `path/file.go:1:25: message` from the compiler.
fn location(text: &str, from_test: bool) -> Option<Failure> {
    let text = text.strip_prefix("vet: ").unwrap_or(text);
    let end = text.find(".go:")? + 3;
    let file = &text[..end];
    if file.contains(char::is_whitespace) {
        return None;
    }
    let (row, rest) = text[end + 1..].split_once(':')?;
    let row = row.parse::<u32>().ok()?.saturating_sub(1);
    let (column, message) = match rest.split_once(':') {
        Some((column, message)) if !from_test => match column.parse::<u32>() {
            Ok(column) => (Some(column.saturating_sub(1)), message),
            Err(_) => (None, rest),
        },
        _ => (None, rest),
    };
    Some(Failure {
        file: file.into(),
        package: None,
        row,
        column,
        message: message.trim().to_string(),
    })
}

impl Failure {
    /// Finds the file on disk. A test's package says which folder under the module it is in, and
    /// the command may have run anywhere inside that module.
    pub(crate) fn locate(
        &self,
        directory: &Path,
        exists: impl Fn(&Path) -> bool,
    ) -> Option<PathBuf> {
        let plain = directory.join(&self.file);
        let Some(package) = self
            .package
            .as_deref()
            .filter(|_| self.file.components().count() == 1)
        else {
            return exists(&plain).then_some(plain);
        };
        let parts = package.split('/').collect::<Vec<_>>();
        (0..=parts.len()).find_map(|skipped| {
            let inside = parts[skipped..].iter().collect::<PathBuf>();
            directory
                .ancestors()
                .take(if skipped == parts.len() { 1 } else { 8 })
                .map(|ancestor| ancestor.join(&inside).join(&self.file))
                .find(|path| exists(path))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(output: &str) -> Vec<(String, u32, Option<u32>, String)> {
        read(output)
            .unwrap()
            .into_iter()
            .map(|failure| {
                (
                    failure.file.to_string_lossy().into_owned(),
                    failure.row + 1,
                    failure.column,
                    failure.message,
                )
            })
            .collect()
    }

    #[test]
    fn reads_failed_tests_with_their_whole_message() {
        let output = "$ go test ./...\n\
            --- FAIL: TestA (0.00s)\n    \
                --- FAIL: TestA/inner_case (0.00s)\n        \
                    a_test.go:4: got 1\n            \
                        want 2\n    \
                a_test.go:6: second\n\
            FAIL\n\
            FAIL\texample.com/shop/sub\t0.420s\n\
            FAIL\n";
        assert_eq!(
            summary(output),
            [
                ("a_test.go".into(), 4, None, "got 1\nwant 2".into()),
                ("a_test.go".into(), 6, None, "second".into()),
            ]
        );
        assert_eq!(
            read(output).unwrap()[0].package.as_deref(),
            Some("example.com/shop/sub")
        );
    }

    #[test]
    fn reads_the_line_that_panicked() {
        let output = "--- FAIL: TestBoom (0.00s)\n\
            panic: runtime error: invalid memory address [recovered, repanicked]\n\
            [signal SIGSEGV: segmentation violation code=0x2 addr=0x0]\n\n\
            goroutine 8 [running]:\n\
            testing.tRunner.func1()\n\
            \t/usr/local/go/src/testing/testing.go:1875 +0x31c\n\
            panic({0x104ad9720?, 0x104be89d0?})\n\
            \t/usr/local/go/src/runtime/panic.go:783 +0x120\n\
            example.com/shop/sub.TestBoom(0x14000003dc0?)\n\
            \t/work/shop/sub/a_test.go:8 +0x4\n\
            testing.tRunner(0x14000003dc0, 0x104b00c08)\n\
            \t/usr/local/go/src/testing/testing.go:1934 +0xc8\n\
            FAIL\texample.com/shop/sub\t0.420s\n";
        assert_eq!(
            summary(output),
            [(
                "/work/shop/sub/a_test.go".into(),
                8,
                None,
                "panic: runtime error: invalid memory address".into()
            )]
        );
    }

    #[test]
    fn reads_build_errors() {
        let output = "# example.com/shop/sub [example.com/shop/sub.test]\n\
            sub/b.go:1:25: undefined: undefinedThing\n\
            FAIL\texample.com/shop/sub [build failed]\n";
        assert_eq!(
            summary(output),
            [(
                "sub/b.go".into(),
                1,
                Some(24),
                "undefined: undefinedThing".into()
            )]
        );
    }

    #[test]
    fn passing_runs_clear_and_other_output_is_ignored() {
        assert_eq!(read("ok  \texample.com/shop\t0.1s\n"), Some(Vec::new()));
        assert_eq!(read("see main.go:12: for details\n"), None);
    }

    #[test]
    fn finds_the_file_from_anywhere_in_the_module() {
        let output = "    a_test.go:6: second\nFAIL\texample.com/shop/sub\t0.4s\n";
        let failure = read(output).unwrap().remove(0);
        let exists = |path: &Path| path == Path::new("/work/shop/sub/a_test.go");
        for directory in ["/work/shop", "/work/shop/sub", "/work/shop/other"] {
            assert_eq!(
                failure.locate(Path::new(directory), exists).as_deref(),
                Some(Path::new("/work/shop/sub/a_test.go")),
                "{directory}"
            );
        }
        assert_eq!(failure.locate(Path::new("/elsewhere"), exists), None);
    }
}
