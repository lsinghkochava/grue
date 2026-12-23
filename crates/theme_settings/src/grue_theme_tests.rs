use crate::{deserialize_user_theme, refine_theme_family};
use gpui::{Rgba, WindowBackgroundAppearance};
use serde_json::Value;
use theme::Appearance;

const THEME_JSON: &str = include_str!("../../../assets/themes/grue/grue.json");

fn style(name: &str) -> Value {
    let family: Value = serde_json::from_str(THEME_JSON).unwrap();
    family["themes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|theme| theme["name"] == name)
        .unwrap_or_else(|| panic!("no theme named {name}"))["style"]
        .clone()
}

fn color(style: &Value, key: &str) -> Rgba {
    let value = style[key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} is not set"));
    Rgba::try_from(value).unwrap()
}

fn syntax_color(style: &Value, key: &str) -> Rgba {
    color(&style["syntax"][key], "color")
}

const SYNTAX: &[(&str, &[&str], &str, &str)] = &[
    (
        "keywords",
        &[
            "keyword",
            "operator",
            "preproc",
            "tag",
            "punctuation.special",
        ],
        "#ff5f75",
        "#cb1f3f",
    ),
    (
        "functions",
        &["function", "constructor", "attribute"],
        "#a5eb5c",
        "#377a00",
    ),
    ("types", &["type", "enum", "variant"], "#52d9ea", "#007a92"),
    (
        "strings",
        &["string", "string.special", "string.regex", "text.literal"],
        "#ffd75e",
        "#856200",
    ),
    (
        "constants",
        &["number", "boolean", "constant", "string.escape"],
        "#e88bd6",
        "#a3329a",
    ),
    (
        "objects",
        &["namespace", "variable.object", "link_text", "label"],
        "#8ab4f8",
        "#0b57d0",
    ),
    ("parameters", &["variable.parameter"], "#ffb055", "#a95500"),
    (
        "comments",
        &["comment", "comment.doc"],
        "#9aa0a8",
        "#5f6771",
    ),
    (
        "punctuation",
        &[
            "punctuation",
            "punctuation.bracket",
            "punctuation.delimiter",
        ],
        "#9a9ea5",
        "#69717b",
    ),
    ("fields", &["property"], "#e3e3e3", "#1f1f1f"),
    (
        "plain",
        &["variable", "embedded", "primary"],
        "#e3e3e3",
        "#1f1f1f",
    ),
];

/// Lit from the left.
const LIT: [&str; 10] = [
    "Grue Dark",
    "Grue Light",
    "Grue Ember",
    "Grue Tide",
    "Grue Dusk",
    "Grue Midnight",
    "Grue Cobalt",
    "Grue Glacier",
    "Grue Steel",
    "Grue Sky",
];

/// With a picture behind the cards.
const SCENES: [&str; 14] = [
    "Grue Moonlight",
    "Grue Surf",
    "Grue Bonfire",
    "Grue Sunset",
    "Grue Blueprint",
    "Grue Iceberg",
    "Grue Foundry",
    "Grue Clouds",
    "Grue Lantern",
    "Grue Phosphor",
    "Grue Arcade",
    "Grue Bleen",
    "Grue Bubblegum",
    "Grue Matcha",
];

fn names() -> impl Iterator<Item = &'static str> {
    LIT.into_iter().chain(SCENES)
}

#[test]
fn every_theme_brings_its_own_light() {
    let mut lights = Vec::new();
    for name in LIT {
        let style = style(name);
        let light = color(&style, "window.light");
        assert!(
            light.a > 0. && light.a < 0.36,
            "{name}: the light must stay soft"
        );
        assert!(
            color(&style, "card.background").a < 1.,
            "{name}: the card hides the light"
        );
        assert!(
            !lights.contains(&light),
            "{name} repeats another theme's light"
        );
        lights.push(light);
    }
}

#[test]
fn scenes_have_no_light_and_solid_cards() {
    for name in SCENES {
        let style = style(name);
        assert_eq!(color(&style, "window.light").a, 0., "{name}");
        let card = color(&style, "card.background").a;
        assert!((0.8..1.).contains(&card), "{name}: {card}");
    }
}

#[test]
fn grue_theme_matches_design() {
    let family = refine_theme_family(deserialize_user_theme(THEME_JSON.as_bytes()).unwrap());
    let themes: Vec<_> = family
        .themes
        .iter()
        .map(|theme| (theme.name.as_ref(), theme.appearance))
        .collect();
    assert_eq!(
        themes,
        [
            ("Grue Dark", Appearance::Dark),
            ("Grue Light", Appearance::Light),
            ("Grue Ember", Appearance::Dark),
            ("Grue Tide", Appearance::Dark),
            ("Grue Dusk", Appearance::Dark),
            ("Grue Midnight", Appearance::Dark),
            ("Grue Cobalt", Appearance::Dark),
            ("Grue Glacier", Appearance::Dark),
            ("Grue Steel", Appearance::Dark),
            ("Grue Sky", Appearance::Light),
            ("Grue Moonlight", Appearance::Dark),
            ("Grue Surf", Appearance::Dark),
            ("Grue Bonfire", Appearance::Dark),
            ("Grue Sunset", Appearance::Dark),
            ("Grue Blueprint", Appearance::Dark),
            ("Grue Iceberg", Appearance::Dark),
            ("Grue Foundry", Appearance::Dark),
            ("Grue Clouds", Appearance::Light),
            ("Grue Lantern", Appearance::Dark),
            ("Grue Phosphor", Appearance::Dark),
            ("Grue Arcade", Appearance::Dark),
            ("Grue Bleen", Appearance::Dark),
            ("Grue Bubblegum", Appearance::Light),
            ("Grue Matcha", Appearance::Light),
        ]
    );
    for theme in &family.themes {
        assert_eq!(
            theme.window_background_appearance(),
            WindowBackgroundAppearance::Blurred
        );
    }

    for (name, background, light) in [
        ("Grue Dark", "#0b0c0feb", false),
        ("Grue Light", "#f8fafdeb", true),
    ] {
        let style = style(name);
        assert_eq!(style["background"], background);
        for key in [
            "panel.background",
            "title_bar.background",
            "title_bar.inactive_background",
            "status_bar.background",
            "tab_bar.background",
            "toolbar.background",
            "terminal.background",
            "editor.gutter.background",
        ] {
            assert_eq!(
                color(&style, key).a,
                0.,
                "{name}: {key} hides the window light"
            );
        }
        for key in [
            "editor.background",
            "surface.background",
            "elevated_surface.background",
        ] {
            assert_eq!(color(&style, key).a, 1., "{name}: {key} lets text through");
        }
        for (role, keys, dark_color, light_color) in SYNTAX {
            for key in *keys {
                let expected = if light { light_color } else { dark_color };
                assert_eq!(
                    style["syntax"][key]["color"], *expected,
                    "{name}: {role}: {key}"
                );
            }
        }
        for key in ["variable.parameter", "comment", "comment.doc"] {
            assert_eq!(
                style["syntax"][key]["font_style"], "italic",
                "{name}: {key}"
            );
        }
    }
}

#[test]
fn grue_sets_every_key_one_sets() {
    let one: Value =
        serde_json::from_str(include_str!("../../../assets/themes/one/one.json")).unwrap();
    let one = &one["themes"][0]["style"];
    for name in names() {
        let style = style(name);
        for (key, value) in one.as_object().unwrap() {
            assert!(
                value.is_null() || !style[key].is_null(),
                "{name} falls back for {key}"
            );
        }
        for key in one["syntax"].as_object().unwrap().keys() {
            assert!(
                !style["syntax"][key].is_null(),
                "{name} falls back for syntax {key}"
            );
        }
    }
}

#[test]
fn grue_text_is_readable() {
    for name in names() {
        let style = style(name);
        let mut foregrounds = vec![
            ("text", color(&style, "text")),
            ("text.muted", color(&style, "text.muted")),
        ];
        for (_, keys, _, _) in SYNTAX {
            foregrounds.push((keys[0], syntax_color(&style, keys[0])));
        }
        for desktop in [gpui::black(), gpui::white()] {
            let window = over(color(&style, "background"), desktop.into());
            let editor = over(color(&style, "card.background"), window);
            for (key, foreground) in &foregrounds {
                let ratio = contrast(*foreground, editor);
                assert!(
                    ratio >= 4.5,
                    "{name}: {key} has a contrast of only {ratio:.2}"
                );
            }
        }
    }
}

fn over(top: Rgba, bottom: Rgba) -> Rgba {
    let mix =
        |top_channel: f32, bottom_channel: f32| top_channel * top.a + bottom_channel * (1. - top.a);
    Rgba {
        r: mix(top.r, bottom.r),
        g: mix(top.g, bottom.g),
        b: mix(top.b, bottom.b),
        a: 1.,
    }
}

fn contrast(a: Rgba, b: Rgba) -> f32 {
    let luminance = |color: Rgba| {
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
