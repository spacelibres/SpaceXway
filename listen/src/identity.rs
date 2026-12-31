//! SpaceXway presentation, shared by native and WASM. Keep the GPL files intact.
use crate::locale;
use serde_json::{Value, json};

const ICON: &str = include_str!("../vi/icon-primary.svg");
const TOKENS: &str = include_str!("../vi/palette-tokens.json");
const THEMES: [(&str, &str); 6] = [
    ("space", "Electric blue"),
    ("mint", "Aurora mint"),
    ("violet", "Nebula violet"),
    ("orange", "Solar orange"),
    ("teal", "Deep teal"),
    ("lime", "Orbit lime"),
];

fn icon(colors: &Value) -> String {
    // Only the two paint attributes change. The luminance mask is structural.
    ICON.replace("spacelibre icon", "SpaceXway.com")
        .replace("#002044", colors["planetOnDark"].as_str().unwrap())
        .replace("#007bff", colors["primaryOnDark"].as_str().unwrap())
}

fn palettes() -> Vec<Value> {
    serde_json::from_str(TOKENS).expect("bundled VI presets")
}

pub fn default_icon() -> String {
    icon(&palettes()[0]["colors"])
}

fn themes(lang: &str) -> String {
    let entries: Vec<_> = THEMES
        .iter()
        .zip(palettes())
        .map(|((key, names), preset)| {
            let colors = &preset["colors"];
            json!({"key":key, "label":locale::label(lang,names),"colors":colors, "icon":icon(colors)})
        })
        .collect();
    serde_json::to_string(&entries).unwrap()
}

fn theme_name(lang: &str) -> &'static str {
    locale::label(lang, "Color theme")
}

pub fn page(src: &str, lang: &str) -> String {
    let title = theme_name(lang);
    let picker = locale::picker(lang);
    let button = format!(
        r#"<button type="button" id="sx-theme" class="ghost" popovertarget="sx-menu" title="{title}" aria-label="{title}"><i aria-hidden="true"></i><span>{title}</span><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4"/></svg></button>"#
    );
    let menu = format!(
        r#"<section popover="auto" id="sx-menu" aria-label="{title}"><h2>{title}</h2><div class="paints"></div></section>"#
    );
    let mark = r#"<img class="sx-icon" src="icon.svg" alt="">"#;
    let mut html = src.to_owned();
    let start = html.find("<symbol id=\"i-logo\"").unwrap();
    let end = html[start..].find("</symbol>").unwrap() + "</symbol>".len();
    html.replace_range(start..start + end, "");
    html = html
        .replace(
            "<title>ListenToSpace.com</title>",
            "<title>SpaceXway.com</title>",
        )
        .replace("ListenToSpace.com, about", "SpaceXway.com, about")
        .replace(
            "<b>ListenToSpace<span>.com</span></b>",
            "<b>Space<span>Xway</span><em>.com</em></b>",
        )
        .replace(
            r##"<svg aria-hidden="true"><use href="#i-logo"/></svg>"##,
            mark,
        )
        .replace(
            r##"<svg class="mark" aria-hidden="true"><use href="#i-logo"/></svg>"##,
            &format!(r#"<div class="sx-about">{mark}<b>SpaceXway.com</b></div>"#),
        )
        .replace("href=\"192.png\"", "href=\"icon.svg\"")
        .replace("content=\"#000000\"", "content=\"#0D1721\"")
        // Attribution and licence links are part of the localized About panel.
        .replace("id=\"b-get\"", "id=\"b-get\" aria-label=\"Get software\"")
        .replace(
            "<div class=\"acts\">",
            &format!("<div class=\"acts\">{picker}{button}"),
        )
        .replace("<body>", &format!("<body>\n{menu}"))
        .replace(
            "<script src=\"seed.js\">",
            "<script src=\"language.js\"></script>\n<script src=\"seed.js\">",
        );
    format!("<!-- SpaceXway.com VI adaptation 2026-12-31, GPL-3.0-only -->\n{html}")
}

pub fn station(mut src: String, lang: &str) -> String {
    // Replace only the original settings palette. Both pickers use choose(),
    // preserving the original persistence, reset and WebGL update sequence.
    let start = src.find("head('Accent');").unwrap();
    let end = src[start..].find("box.append(p);").unwrap() + "box.append(p);".len();
    let script = include_str!("../vi/theme.js")
        .replace("VI_PRESETS", &themes(lang))
        .replace("VI_LABEL", theme_name(lang));
    src.replace_range(start..start + end, &script);
    src
}

pub fn worker() -> String {
    include_str!("../site/sw.js")
        .replace(
            "\"/192.png\", \"/512.png\"",
            "\"/icon.svg\", \"/language.js\", \"/dr4-light.bin\", \"/gaia-dr4.jpg\"",
        )
        .replace(
            "lts-20261228-v17r3-referrer-domains",
            concat!("lts-spacexway-", env!("CARGO_PKG_VERSION")),
        )
        .replace(
            "/* Listen to Space:",
            "/* SpaceXway.com 2026-12-30, adapted from Listen to Space:",
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masters_and_roles_survive_all_variants() {
        let mut planets = std::collections::HashSet::new();
        let mut orbits = std::collections::HashSet::new();
        for preset in palettes() {
            let c = &preset["colors"];
            assert_eq!(c.as_object().unwrap().len(), 16);
            let svg = icon(c);
            let planet = c["planetOnDark"].as_str().unwrap();
            let orbit = c["primaryOnDark"].as_str().unwrap();
            assert!(svg.contains(&format!("stroke=\"{planet}\"")));
            assert!(svg.contains(&format!("fill=\"{orbit}\"")));
            assert_eq!(
                svg.replace(planet, "#002044")
                    .replace(orbit, "#007bff")
                    .replace("SpaceXway.com", "spacelibre icon"),
                ICON
            );
            planets.insert(planet.to_owned());
            orbits.insert(orbit.to_owned());
        }
        assert_eq!((planets.len(), orbits.len()), (6, 6));
    }
}
