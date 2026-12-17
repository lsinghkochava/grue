//! Reads what Go printed in a terminal and finds the lines it complains about.

use collections::{BTreeSet, HashMap};
use gpui::EntityId;
use language::{
    Diagnostic, DiagnosticEntry, DiagnosticMessage, DiagnosticSeverity, DiagnosticSourceKind,
    LanguageServerId, PointUtf16, RUN_OUTPUT_SOURCE, Unclipped,
};
use std::path::{Path, PathBuf};

const GO_COMMANDS: [&str; 5] = ["go test", "go build", "go vet", "go run", "go install"];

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

/// One run of the Go tool.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Run {
    pub failures: Vec<Failure>,
    /// The packages that were tested, whether they passed or not.
    pub packages: Vec<String>,
}

#[derive(PartialEq)]
enum Verdict {
    Failed,
    Fine,
}

/// Reads a Go run, or returns `None` if this is not the output of one.
pub(crate) fn read(output: &str) -> Option<Run> {
    let mut run = Run::default();
    let mut is_go = output
        .lines()
        .next()
        .is_some_and(|line| GO_COMMANDS.iter().any(|command| line.contains(command)));
    // Failures of the package being read, with the test that printed each.
    let mut pending: Vec<(Option<String>, Failure)> = Vec::new();
    let mut verdicts: HashMap<String, Verdict> = HashMap::default();
    let mut test: Option<String> = None;
    let mut message_indent = None;
    let mut panic: Option<String> = None;

    for line in output.lines() {
        let text = line.trim_start();
        let indent = line.len() - text.len();

        if let Some(name) = test_name(text, &["=== RUN", "=== CONT", "=== NAME", "=== PAUSE"]) {
            test = Some(name);
        } else if let Some(name) = test_name(text, &["--- FAIL:"]) {
            is_go = true;
            verdicts.insert(name.clone(), Verdict::Failed);
            test = Some(name);
        } else if let Some(name) = test_name(text, &["--- PASS:", "--- SKIP:"]) {
            verdicts.insert(name.clone(), Verdict::Fine);
            test = Some(name);
        } else if let Some(rest) = line
            .strip_prefix("FAIL\t")
            .or_else(|| line.strip_prefix("ok  \t"))
        {
            is_go = true;
            let package = rest.split([' ', '\t']).next().unwrap_or_default();
            settle(
                &mut run,
                &mut pending,
                &verdicts,
                Some(package),
                line.starts_with("ok"),
            );
            run.packages.push(package.to_string());
            verdicts.clear();
            test = None;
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
                let failure = Failure {
                    file: file.into(),
                    package: None,
                    row: row.saturating_sub(1),
                    column: None,
                    message: message.clone(),
                };
                pending.push((None, failure));
                panic = None;
            }
        } else if let Some(failure) = location(text, indent > 0) {
            message_indent = (indent > 0).then_some(indent);
            pending.push((test.clone().filter(|_| indent > 0), failure));
            continue;
        } else if message_indent.is_some_and(|start| indent > start)
            && let Some((_, failure)) = pending.last_mut()
        {
            failure.message.push('\n');
            failure.message.push_str(text);
            continue;
        }
        message_indent = None;
    }
    settle(&mut run, &mut pending, &verdicts, None, false);
    is_go.then_some(run)
}

/// Keeps what belongs to failed tests. Go prints notes of passing tests in the same form.
fn settle(
    run: &mut Run,
    pending: &mut Vec<(Option<String>, Failure)>,
    verdicts: &HashMap<String, Verdict>,
    package: Option<&str>,
    passed: bool,
) {
    for (test, mut failure) in pending.drain(..) {
        let is_note = test.is_some_and(|test| {
            passed || verdicts.get(&test).is_some_and(|it| *it == Verdict::Fine)
        });
        if !is_note {
            failure.package = package.map(str::to_string);
            run.failures.push(failure);
        }
    }
}

fn test_name(text: &str, markers: &[&str]) -> Option<String> {
    let rest = markers
        .iter()
        .find_map(|marker| text.strip_prefix(marker))?;
    rest.split_whitespace().next().map(str::to_string)
}

/// The problems of one project, from all of its terminals.
#[derive(Default)]
pub(crate) struct GoProblems(Vec<Problem>);

struct Problem {
    path: PathBuf,
    terminal: EntityId,
    failure: Failure,
}

impl GoProblems {
    /// Puts a run in place of what it makes out of date: what this terminal said before, and what
    /// any terminal said about the packages it tested. Returns the files that changed.
    pub(crate) fn replace(
        &mut self,
        terminal: EntityId,
        packages: &[String],
        located: Vec<(PathBuf, Failure)>,
    ) -> BTreeSet<PathBuf> {
        let only_compiled = packages.is_empty();
        let mut changed = BTreeSet::new();
        self.0.retain(|problem| {
            let same_package = problem
                .failure
                .package
                .as_ref()
                .is_some_and(|package| packages.contains(package));
            let same_terminal =
                problem.terminal == terminal && (!only_compiled || problem.failure.from_compiler());
            let stale = same_package || same_terminal;
            if stale {
                changed.insert(problem.path.clone());
            }
            !stale
        });
        for (path, failure) in located {
            changed.insert(path.clone());
            self.0.push(Problem {
                path,
                terminal,
                failure,
            });
        }
        changed
    }

    /// Forgets what a closed terminal said. Returns the files that changed.
    pub(crate) fn forget(&mut self, terminal: EntityId) -> BTreeSet<PathBuf> {
        let mut changed = BTreeSet::new();
        self.0.retain(|problem| {
            if problem.terminal == terminal {
                changed.insert(problem.path.clone());
            }
            problem.terminal != terminal
        });
        changed
    }

    pub(crate) fn in_file(&self, path: &Path) -> Vec<Failure> {
        self.0
            .iter()
            .filter(|problem| problem.path == path)
            .map(|problem| problem.failure.clone())
            .collect()
    }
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
    /// The compiler says which column, tests never do.
    fn from_compiler(&self) -> bool {
        self.column.is_some()
    }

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
            .failures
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
            read(output).unwrap().failures[0].package.as_deref(),
            Some("example.com/shop/sub")
        );
    }

    #[test]
    fn notes_from_passing_tests_are_not_failures() {
        let output = "=== RUN   TestNotes\n    a_test.go:5: just a note\n\
            --- PASS: TestNotes (0.00s)\n\
            === RUN   TestSkipped\n    a_test.go:9: not today\n\
            --- SKIP: TestSkipped (0.00s)\n\
            === RUN   TestBad\n    a_test.go:12: wrong\n\
            --- FAIL: TestBad (0.00s)\n\
            FAIL\n\
            FAIL\texample.com/shop/sub\t0.4s\n";
        assert_eq!(
            summary(output),
            [("a_test.go".into(), 12, None, "wrong".into())]
        );
        let passing = "=== RUN   TestNotes\n    a_test.go:5: just a note\n\
            --- PASS: TestNotes (0.00s)\nPASS\nok  \texample.com/shop/sub\t0.4s\n";
        assert_eq!(summary(passing), []);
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
    fn a_run_replaces_what_it_makes_out_of_date() {
        let (first, second) = (EntityId::from(1), EntityId::from(2));
        let path = PathBuf::from("/work/shop/sub/a_test.go");
        let failed = read("    a_test.go:6: bad\nFAIL\texample.com/shop/sub\t0.4s\n").unwrap();
        let located = |run: &Run| {
            run.failures
                .iter()
                .map(|failure| (path.clone(), failure.clone()))
                .collect::<Vec<_>>()
        };
        let mut problems = GoProblems::default();
        problems.replace(first, &failed.packages, located(&failed));
        assert_eq!(problems.in_file(&path).len(), 1);

        problems.replace(second, &["example.com/shop/other".into()], Vec::new());
        assert_eq!(problems.in_file(&path).len(), 1, "another package passed");
        problems.replace(first, &[], Vec::new());
        assert_eq!(
            problems.in_file(&path).len(),
            1,
            "a clean build proves no test"
        );

        let changed = problems.replace(second, &failed.packages, Vec::new());
        assert!(changed.contains(&path));
        assert_eq!(problems.in_file(&path), [], "it passed in another terminal");

        problems.replace(first, &failed.packages, located(&failed));
        assert!(problems.forget(first).contains(&path));
        assert_eq!(problems.in_file(&path), []);
    }

    #[test]
    fn passing_runs_clear_and_other_output_is_ignored() {
        let passing = read("ok  \texample.com/shop\t0.1s\n").unwrap();
        assert_eq!(passing.failures, []);
        assert_eq!(passing.packages, ["example.com/shop"]);
        assert_eq!(read("see main.go:12: for details\n"), None);
    }

    #[test]
    fn finds_the_file_from_anywhere_in_the_module() {
        let output = "    a_test.go:6: second\nFAIL\texample.com/shop/sub\t0.4s\n";
        let failure = read(output).unwrap().failures.remove(0);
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
