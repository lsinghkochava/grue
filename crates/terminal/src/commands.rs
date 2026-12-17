//! Finds the commands in a terminal from the marks our zsh hook leaves on each prompt.
//!
//! A mark is an OSC 8 link around the prompt's text. The grid moves links along with their text,
//! so marks stay right through scrolling, resizing and clearing. See `shell/zsh/.zshenv`.

use anyhow::Result;
use collections::HashMap;
use std::{ops::RangeInclusive, time::Duration};

const PROMPT_SCHEME: &str = "zed-next-prompt:";

/// How a command ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandResult {
    /// The exit status, 0 for success.
    pub status: i32,
    /// From Return to the next prompt.
    pub took: Duration,
}

/// A prompt, what was typed at it and what came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    /// Grid lines from the prompt to the last line of output. Scrollback is negative.
    pub lines: RangeInclusive<i32>,
    /// `None` for the last one, which is waiting for input or still running.
    pub result: Option<CommandResult>,
    /// Whether the line above is empty, so that a card may reach into it.
    pub room_above: bool,
    pub room_below: bool,
}

/// Makes zsh load our hook. It puts the user's own `ZDOTDIR` back before anything else runs.
pub(crate) fn mark_prompts(env: &mut HashMap<String, String>) -> Result<()> {
    const HOOK: &str = include_str!("../shell/zsh/.zshenv");
    let directory = paths::data_dir().join("shell").join("zsh");
    let file = directory.join(".zshenv");
    if std::fs::read_to_string(&file).ok().as_deref() != Some(HOOK) {
        std::fs::create_dir_all(&directory)?;
        std::fs::write(&file, HOOK)?;
    }
    let own = env
        .get("ZDOTDIR")
        .cloned()
        .or_else(|| std::env::var("ZDOTDIR").ok());
    if let Some(own) = own {
        env.insert("ZED_NEXT_ZDOTDIR".to_string(), own);
    }
    env.insert(
        "ZDOTDIR".to_string(),
        directory.to_string_lossy().into_owned(),
    );
    Ok(())
}

/// Whether a link is one of our marks and not for the user to open.
pub(crate) fn is_mark(uri: &str) -> bool {
    uri.starts_with(PROMPT_SCHEME)
}

/// Builds the commands from the marked lines, top to bottom. `is_blank` tells whether a line is
/// empty; `first_line` is the oldest line there is and `last_line` the last with anything on it.
pub(crate) fn commands<'a>(
    marks: impl IntoIterator<Item = (i32, &'a str)>,
    first_line: i32,
    last_line: i32,
    is_blank: impl Fn(i32) -> bool,
) -> Vec<Command> {
    let mut prompts: Vec<(i32, &str)> = Vec::new();
    for (line, uri) in marks {
        // A prompt of several lines has the same mark on each.
        if is_mark(uri) && prompts.last().is_none_or(|(_, last)| *last != uri) {
            prompts.push((line, uri));
        }
    }
    let mut commands = Vec::with_capacity(prompts.len());
    // The output can be so long that its own prompt is gone from the scrollback.
    if let Some((first, uri)) = prompts.first()
        && let Some(result) = result(uri)
        && let Some(end) = (first_line..*first).rev().find(|line| !is_blank(*line))
    {
        commands.push(Command {
            lines: first_line..=end,
            result: Some(result),
            room_above: true,
            room_below: is_blank(end + 1),
        });
    }
    for (index, (start, _)) in prompts.iter().enumerate() {
        match prompts.get(index + 1) {
            Some((next, uri)) => {
                // Nothing was run at this prompt, so there is nothing to show.
                let Some(result) = result(uri) else { continue };
                let mut end = next - 1;
                while end > *start && is_blank(end) {
                    end -= 1;
                }
                commands.push(Command {
                    lines: *start..=end,
                    result: Some(result),
                    room_above: is_blank(start - 1),
                    room_below: is_blank(end + 1),
                });
            }
            None => commands.push(Command {
                lines: *start..=last_line.max(*start),
                result: None,
                room_above: is_blank(start - 1),
                room_below: true,
            }),
        }
    }
    commands
}

/// Whether this prompt came up after a command, not after an empty Return.
pub(crate) fn follows_a_command(uri: &str) -> bool {
    result(uri).is_some()
}

/// Reads how the command before this prompt ended.
fn result(uri: &str) -> Option<CommandResult> {
    let (_, query) = uri.split_once('?')?;
    let value = |name: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
    };
    Some(CommandResult {
        status: value("status")?.parse().ok()?,
        took: Duration::from_millis(value("ms")?.parse().ok()?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(marks: &[(i32, &str)], last_line: i32, blank: &[i32]) -> Vec<(i32, i32, Option<i32>)> {
        commands(marks.iter().copied(), -100, last_line, |line| {
            blank.contains(&line)
        })
        .into_iter()
        .map(|command| {
            (
                *command.lines.start(),
                *command.lines.end(),
                command.result.map(|result| result.status),
            )
        })
        .collect()
    }

    #[test]
    fn each_prompt_says_how_the_command_before_it_ended() {
        let marks = [
            (-4, "zed-next-prompt:1?"),
            (0, "zed-next-prompt:2?status=0&ms=12"),
            (3, "zed-next-prompt:3?status=42&ms=1208"),
        ];
        assert_eq!(
            found(&marks, 5, &[-1, 2]),
            [(-4, -2, Some(0)), (0, 1, Some(42)), (3, 5, None)]
        );
        assert_eq!(
            result(marks[2].1).unwrap().took,
            Duration::from_millis(1208)
        );
    }

    /// Runs `commands` in a real zsh that loads our hook, and returns the marks it printed.
    #[cfg(unix)]
    fn marks_from_zsh(zshenv: &str, zshrc: &str, commands: &str) -> Option<(Vec<String>, String)> {
        use std::{
            io::Write as _,
            process::{Command, Stdio},
        };
        if !std::path::Path::new("/bin/zsh").exists() {
            return None;
        }
        let home = tempfile::tempdir().unwrap();
        std::fs::write(home.path().join(".zshenv"), zshenv).unwrap();
        std::fs::write(home.path().join(".zshrc"), zshrc).unwrap();
        let mut shell = Command::new("/bin/zsh")
            .args(["-i", "+Z"])
            .env_clear()
            .env("HOME", home.path())
            .env("TERM", "xterm-256color")
            .env("TERM_PROGRAM", "zed")
            .env("PATH", "/usr/bin:/bin")
            .env("ZDOTDIR", concat!(env!("CARGO_MANIFEST_DIR"), "/shell/zsh"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        shell
            .stdin
            .take()
            .unwrap()
            .write_all(commands.as_bytes())
            .unwrap();
        let output = shell.wait_with_output().unwrap();
        let prompts = String::from_utf8_lossy(&output.stderr).into_owned();
        let marks = prompts
            .split(PROMPT_SCHEME)
            .skip(1)
            .filter_map(|rest| Some(rest.split_once('\u{7}')?.0.to_string()))
            .collect();
        let printed = String::from_utf8_lossy(&output.stdout).into_owned();
        Some((marks, printed + &prompts))
    }

    #[cfg(unix)]
    #[test]
    fn the_hook_reports_how_each_command_ended() {
        let Some((marks, output)) =
            marks_from_zsh("", "PS1='> '\n", "false\n(exit 42)\necho dir=$ZDOTDIR.\n")
        else {
            return;
        };
        let status = |mark: &String| {
            let (_, rest) = mark.split_once('?').unwrap();
            rest.split('&').next().unwrap().to_string()
        };
        assert_eq!(
            marks.iter().map(status).collect::<Vec<_>>(),
            ["", "status=1", "status=42", "status=0"],
            "{output}"
        );
        assert!(output.contains("dir=."), "the user's ZDOTDIR is not back");
    }

    #[cfg(unix)]
    #[test]
    fn the_hook_survives_what_a_venv_does_to_the_prompt() {
        let commands = "old=$PS1; PS1=\"(venv) $PS1\"\ntrue\nPS1=$old\ntrue\ntrue\n";
        let Some((marks, output)) = marks_from_zsh("", "PS1='> '\n", commands) else {
            return;
        };
        let numbers = marks
            .iter()
            .map(|mark| mark.split_once('?').unwrap().0.parse::<u32>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6], "{output}");
    }

    #[cfg(unix)]
    #[test]
    fn the_hook_works_with_nounset() {
        let Some((marks, output)) = marks_from_zsh("setopt nounset\n", "PS1='> '\n", "true\n")
        else {
            return;
        };
        assert!(!output.contains("parameter not set"), "{output}");
        assert_eq!(marks.len(), 2, "{output}");
    }

    #[test]
    fn a_command_whose_prompt_scrolled_away_is_still_there() {
        let marks = [(3, "zed-next-prompt:9?status=1&ms=5")];
        let found = commands(marks, -50, 3, |_| false);
        assert_eq!(found[0].result.unwrap().status, 1);
        assert_eq!(*found[0].lines.end(), 2);
    }

    #[test]
    fn cards_only_reach_into_empty_lines() {
        let marks = [
            (1, "zed-next-prompt:1?"),
            (4, "zed-next-prompt:2?status=0&ms=1"),
        ];
        let room = commands(marks, 1, 4, |line| line == 3)
            .iter()
            .map(|command| (command.room_above, command.room_below))
            .collect::<Vec<_>>();
        assert_eq!(room, [(false, true), (true, true)]);
    }

    #[test]
    fn an_empty_return_is_not_a_command() {
        let marks = [(0, "zed-next-prompt:1?"), (1, "zed-next-prompt:2?")];
        assert_eq!(found(&marks, 1, &[]), [(1, 1, None)]);
    }

    #[test]
    fn a_prompt_of_two_lines_is_one_prompt() {
        let marks = [
            (0, "zed-next-prompt:1?"),
            (1, "zed-next-prompt:1?"),
            (4, "zed-next-prompt:2?status=0&ms=1"),
        ];
        assert_eq!(found(&marks, 4, &[]), [(0, 3, Some(0)), (4, 4, None)]);
    }

    #[test]
    fn other_links_and_broken_marks_are_left_alone() {
        let marks = [
            (0, "https://zed.dev"),
            (1, "zed-next-prompt:1?"),
            (3, "zed-next-prompt:2?status=oops"),
        ];
        assert_eq!(found(&marks, 3, &[]), [(3, 3, None)]);
        assert!(!is_mark("https://zed.dev"));
    }
}
