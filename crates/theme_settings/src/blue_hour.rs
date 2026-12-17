//! One theme that drifts through the blues with the time of day.

use crate::{deserialize_user_theme, refine_theme_family, reload_theme};
use anyhow::{Context as _, Result};
use chrono::Timelike as _;
use gpui::{App, Rgba};
use serde_json::{Value, json};
use std::time::Duration;
use theme::{ActiveTheme as _, ThemeRegistry};

/// The name to select it by.
pub const BLUE_HOUR: &str = "Zed Next Blue Hour";
const FAMILY: &str = "themes/zed_next/zed_next.json";
const STEP: Duration = Duration::from_secs(120);
const DAY: u32 = 24 * 60;

/// What it looks like at which minute of the day. All of them are dark: between a light and a
/// dark theme lies one where text can't be read.
const HOURS: [(u32, &str); 5] = [
    (5 * 60, "Zed Next Midnight"),
    (7 * 60 + 30, "Zed Next Glacier"),
    (13 * 60, "Zed Next Cobalt"),
    (18 * 60 + 30, "Zed Next Dark"),
    (21 * 60 + 30, "Zed Next Midnight"),
];

/// Adds the theme and keeps it in step with the clock.
pub fn start(cx: &mut App) {
    if let Err(error) = show(now(), cx) {
        log::error!("no Blue Hour theme: {error:#}");
        return;
    }
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(STEP).await;
            cx.update(|cx| {
                if cx.theme().name == BLUE_HOUR {
                    show(now(), cx).ok();
                }
            });
        }
    })
    .detach();
}

/// Sets the theme to how it looks at `minute` of the day.
pub fn show(minute: u32, cx: &mut App) -> Result<()> {
    let registry = ThemeRegistry::global(cx);
    let family = registry
        .assets()
        .load(FAMILY)?
        .context("the Zed Next themes are missing")?;
    let content = deserialize_user_theme(&serde_json::to_vec(&family_at(
        minute,
        &serde_json::from_slice(&family)?,
    )?)?)?;
    registry.insert_theme_families([refine_theme_family(content)]);
    if cx.theme().name == BLUE_HOUR {
        reload_theme(cx);
    }
    Ok(())
}

fn now() -> u32 {
    let time = chrono::Local::now();
    time.hour() * 60 + time.minute()
}

fn family_at(minute: u32, family: &Value) -> Result<Value> {
    let style = |name: &str| {
        family["themes"]
            .as_array()
            .and_then(|themes| themes.iter().find(|theme| theme["name"] == name))
            .map(|theme| &theme["style"])
            .with_context(|| format!("no theme named {name}"))
    };
    let (from, to, progress) = between(minute);
    Ok(json!({
        "name": BLUE_HOUR,
        "author": family["author"],
        "themes": [{
            "name": BLUE_HOUR,
            "appearance": "dark",
            "style": mix(style(from)?, style(to)?, progress),
        }],
    }))
}

/// The looks before and after `minute`, and how far it is from one to the other.
fn between(minute: u32) -> (&'static str, &'static str, f32) {
    let minute = minute % DAY;
    let next = HOURS
        .iter()
        .position(|(start, _)| *start > minute)
        .unwrap_or(0);
    let previous = (next + HOURS.len() - 1) % HOURS.len();
    let since = (minute + DAY - HOURS[previous].0) % DAY;
    let length = (HOURS[next].0 + DAY - HOURS[previous].0) % DAY;
    (
        HOURS[previous].1,
        HOURS[next].1,
        since as f32 / length as f32,
    )
}

/// Mixes every color in two styles. The themes share their structure, so anything that is not a
/// color is the same in both.
fn mix(from: &Value, to: &Value, progress: f32) -> Value {
    match (from, to) {
        (Value::Object(from), Value::Object(to)) => from
            .iter()
            .map(|(key, value)| {
                let other = to.get(key).unwrap_or(value);
                (key.clone(), mix(value, other, progress))
            })
            .collect::<serde_json::Map<_, _>>()
            .into(),
        (Value::Array(from), Value::Array(to)) => from
            .iter()
            .zip(to)
            .map(|(from, to)| mix(from, to, progress))
            .collect(),
        (Value::String(a), Value::String(b)) if a.starts_with('#') && b.starts_with('#') => {
            match (Rgba::try_from(a.as_str()), Rgba::try_from(b.as_str())) {
                (Ok(a), Ok(b)) => {
                    let part = |a: f32, b: f32| {
                        ((a + (b - a) * progress) * 255.).round().clamp(0., 255.) as u8
                    };
                    format!(
                        "#{:02x}{:02x}{:02x}{:02x}",
                        part(a.r, b.r),
                        part(a.g, b.g),
                        part(a.b, b.b),
                        part(a.a, b.a)
                    )
                    .into()
                }
                _ => from.clone(),
            }
        }
        _ => from.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family() -> Value {
        serde_json::from_str(include_str!(
            "../../../assets/themes/zed_next/zed_next.json"
        ))
        .unwrap()
    }

    fn color(style: &Value, key: &str) -> Rgba {
        Rgba::try_from(style[key].as_str().unwrap()).unwrap()
    }

    #[test]
    fn follows_the_clock_around_midnight() {
        assert_eq!(between(13 * 60), ("Zed Next Cobalt", "Zed Next Dark", 0.));
        let (from, to, progress) = between(10);
        assert_eq!((from, to), ("Zed Next Midnight", "Zed Next Midnight"));
        assert!(progress > 0. && progress < 1.);
        let (from, to, progress) = between(6 * 60 + 15);
        assert_eq!((from, to), ("Zed Next Midnight", "Zed Next Glacier"));
        assert_eq!(progress, 0.5);
    }

    #[test]
    fn never_jumps_and_stays_readable() {
        let luminance = |color: Rgba| {
            let part = |value: f32| {
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
        };
        let family = family();
        let mut last: Option<Rgba> = None;
        for minute in (0..=DAY).step_by(2) {
            let family = family_at(minute, &family).unwrap();
            let style = &family["themes"][0]["style"];
            let background = color(style, "editor.background");
            for (text, least) in [("text", 7.), ("text.muted", 4.5)] {
                let contrast =
                    (luminance(color(style, text)) + 0.05) / (luminance(background) + 0.05);
                assert!(contrast >= least, "{text} at {minute}: {contrast}");
            }
            let accent = color(style, "text.accent");
            if let Some(last) = last {
                let change = [accent.r - last.r, accent.g - last.g, accent.b - last.b]
                    .into_iter()
                    .map(f32::abs)
                    .fold(0., f32::max);
                assert!(change <= 3. / 255., "{change} at {minute}");
            }
            last = Some(accent);
        }
    }

    #[test]
    fn is_a_complete_theme() {
        let bytes = serde_json::to_vec(&family_at(600, &family()).unwrap()).unwrap();
        let theme = refine_theme_family(deserialize_user_theme(&bytes).unwrap());
        assert_eq!(theme.themes[0].name, BLUE_HOUR);
        assert!(!theme.themes[0].colors().window_light.is_transparent());
    }
}
