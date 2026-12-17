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
/// empty; `last_line` is the last line that has anything on it.
pub(crate) fn commands<'a>(
    marks: impl IntoIterator<Item = (i32, &'a str)>,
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
        commands(marks.iter().copied(), last_line, |line| {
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

    #[test]
    fn cards_only_reach_into_empty_lines() {
        let marks = [
            (1, "zed-next-prompt:1?"),
            (4, "zed-next-prompt:2?status=0&ms=1"),
        ];
        let room = commands(marks, 4, |line| line == 3)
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
