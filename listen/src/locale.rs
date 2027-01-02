//! Local UI catalogues. Translate display strings only, never protocol identifiers.
use std::fmt::Write;

macro_rules! languages {
    ($($tag:literal),+ $(,)?) => {
        pub const LANGUAGES: &[(&str,&str)] = &[$(($tag, include_str!(concat!("../i18n/", $tag, ".txt")))),+];
    };
}
languages!(
    "en", "zh-CN", "ja", "ko", "es", "fr", "de", "it", "pt-BR", "nl", "ru", "pl", "uk", "tr", "ar",
    "hi", "id", "vi", "th", "sv", "cs", "ro", "el"
);

pub fn supported(lang: &str) -> bool {
    LANGUAGES.iter().any(|(tag, _)| *tag == lang)
}

fn entries(lang: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    LANGUAGES
        .iter()
        .find(|(tag, _)| *tag == lang)
        .unwrap_or(&LANGUAGES[0])
        .1
        .lines()
        .map(|line| line.split_once('=').expect("catalogue key=value"))
}

pub fn label(lang: &str, key: &'static str) -> &'static str {
    entries(lang)
        .find(|&(k, _)| k == key)
        .map(|(_, v)| v)
        .unwrap_or(key)
}

pub fn picker(lang: &str) -> String {
    let name = label(lang, "Language");
    let short = lang.split('-').next().unwrap().to_ascii_uppercase();
    let mut html = format!(
        r#"<label class="sx-language ghost" title="{name}"><svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="8"/><ellipse cx="10" cy="10" rx="3.5" ry="8"/><path d="M2 10h16M4 5.5h12M4 14.5h12"/></svg><b dir="ltr">{short}</b><select id="sx-language" aria-label="{name}">"#
    );
    for &(tag, _) in LANGUAGES {
        let selected = if tag == lang { " selected" } else { "" };
        let text = label(tag, "Autonym");
        write!(
            html,
            r#"<option value="{tag}" lang="{tag}" dir="auto"{selected}>{text}</option>"#
        )
        .unwrap();
    }
    html.push_str("</select></label>");
    html
}

// Adapt the pinned upstream snapshot before interpolation. The left column
// contains literal source fragments, the right column presentation templates.
// Fail on drift rather than silently serving mixed-language screens.
fn overlay(mut src: String, patches: &str) -> String {
    for line in patches.lines() {
        let (before, after) = line.split_once('\t').unwrap();
        assert!(src.contains(before), "upstream fragment changed: {before}");
        src = src.replace(before, after);
    }
    src
}

pub(super) fn globe(src: &str) -> String {
    let mut page = src.to_owned();
    for (start, end, template) in [
        (
            "<dialog id=\"get\"",
            "<dialog id=\"find\"",
            include_str!("../vi/panels.html"),
        ),
        (
            "<dialog id=\"about\"",
            "<p id=\"nogl\"",
            include_str!("../vi/about.html"),
        ),
    ] {
        let first = page.find(start).unwrap();
        let last = page.find(end).unwrap();
        page.replace_range(first..last, template);
    }
    overlay(page, include_str!("../vi/globe.tsv"))
}

// Row identity comes from the pinned seed, since city names can repeat.
// Empty translations keep the original spelling. The last row is Virginia.
fn place_names(lang: &str) -> String {
    let mut rows = include_str!("../vi/places.tsv").lines();
    let col = rows
        .next()
        .unwrap()
        .split('\t')
        .position(|tag| tag == lang)
        .unwrap_or(0);
    let names: Vec<_> = rows
        .map(|row| row.split('\t').nth(col).unwrap_or(""))
        .collect();
    serde_json::to_string(&names).unwrap()
}

fn render(src: &str, lang: &str) -> String {
    let words: std::collections::HashMap<_, _> = entries(lang)
        .map(|(key, value)| (key.strip_prefix("sx_").unwrap_or(key), value))
        .collect();
    let mut segments = src.split('«');
    let mut out = String::from(segments.next().unwrap());
    for segment in segments {
        let (key, rest) = segment.split_once('»').expect("unclosed template field");
        if key == "@version" {
            out.push_str(env!("CARGO_PKG_VERSION"));
        } else if key == "@demo" {
            out.push_str(match lang {
                "zh-CN" | "ja" => lang,
                _ => "en",
            });
        } else if key == "@lang" {
            out.push_str(lang);
        } else if key == "@places" {
            out.push_str(&place_names(lang));
        } else {
            out.push_str(words[key]);
        }
        out.push_str(rest);
    }
    out
}

pub(super) fn translate(src: &str, lang: &str, js: bool) -> String {
    let lang = if supported(lang) { lang } else { "en" };
    let t = |key| label(lang, key);
    let mut s = src.to_owned();
    if js {
        s = overlay(s, include_str!("../vi/station.tsv"));
        let network = t("Network");
        s = s
            .replace(
                "`Network (${n} ${n > 1 ? 'cells' : 'cell'})`",
                &format!("`{network} (${{n}})`"),
            )
            .replace("'Network (none)'", &format!("'{network} (0)'"))
            .replace(
                "`decoded by ${credit(s)?.who}`",
                &format!("`{} · ${{credit(s)?.who}}`", t("Decoded by")),
            );
    } else {
        let dir = if lang == "ar" { "rtl" } else { "ltr" };
        s=s.replace("No sign-up or receiver needed. See predicted satellite passes from a place you choose.",t("sky_help"))
            .replace(" Precise coordinates are never saved or sent to a server.","")
            .replace("Kept in this browser only. A grid that you choose stays with this tab until you clear it or close the tab. An exact place is never stored.",t("settings_note"))
            .replace("Grid, e.g. FM18","Maidenhead · FM18")
            .replace("Four character Maidenhead grid","Maidenhead · FM18");
        s = s
            .replace(
                "lang=\"en\" data-paint",
                &format!("lang=\"{lang}\" dir=\"{dir}\" data-paint"),
            )
            .replace(
                ">Connect to 127.0.0.1:8080<",
                &format!(">{} <bdi>127.0.0.1:8080</bdi><", t("Connect")),
            )
            .replace(">Hide interface <", &format!(">{} <", t("Hide interface")))
            .replace(
                ">What’s above your roof? <",
                &format!(">{} <", t("What’s above your roof?")),
            )
            .replace(
                "SpaceXway.com, about",
                &format!("SpaceXway.com · {}", t("About")),
            )
            .replace("Close settings", t("Close"))
            .replace("Close my sky", t("Close"))
            .replace("Open or close the spectrum", t("Spectrum"))
            .replace("Share your station", t("Join"))
            .replace("What public stations report", t("Public station readings"));
    }
    for (en, text) in entries(lang).skip(1) {
        if en == text || en.starts_with("sx_") {
            continue;
        }
        if js {
            s = s.replace(&format!("'{en}'"), &format!("'{text}'"));
        } else {
            s = s
                .replace(&format!(">{en}<"), &format!(">{text}<"))
                .replace(&format!("=\"{en}\""), &format!("=\"{text}\""));
        }
    }
    render(&s, lang)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_catalogues_and_safe_interpolation() {
        let keys: Vec<_> = entries("en").map(|(k, _)| k).collect();
        assert_eq!(
            keys.iter().collect::<std::collections::HashSet<_>>().len(),
            keys.len()
        );
        assert_eq!(LANGUAGES.len(), 23);
        let places = include_str!("../vi/places.tsv");
        assert_eq!(places.lines().count(), 1130);
        assert!(
            places
                .lines()
                .next()
                .unwrap()
                .split('\t')
                .eq(LANGUAGES.iter().map(|(tag, _)| *tag))
        );
        for line in places.lines().skip(1) {
            let fields: Vec<_> = line.split('\t').collect();
            assert!(fields.len() <= LANGUAGES.len() && !fields[1].is_empty());
        }
        assert_eq!(keys.len(), 205);
        let mut names = std::collections::HashSet::new();
        for &(tag, _) in LANGUAGES {
            assert!(names.insert(label(tag, "Autonym")));
            assert_eq!(
                entries(tag).map(|(k, _)| k).collect::<Vec<_>>(),
                keys,
                "{tag}"
            );
            for (key, text) in entries(tag) {
                assert!(
                    !text.trim().is_empty()
                        && !text.contains(['<', '>', '"', '\'', '`', '\\', '$']),
                    "{tag} {key}"
                );
            }
            let html = crate::page(tag);
            assert!(html.contains(&format!("<html lang=\"{tag}\"")));
            assert_eq!(html.matches("<option value=").count(), 23);
            assert!(html.contains(&format!("dir=\"auto\" selected>{}<", label(tag, "Autonym"))));
            assert_eq!(html.contains("dir=\"rtl\""), tag == "ar");
            {
                for note in ["sky_help", "pair_note", "settings_note"] {
                    assert!(html.contains(label(tag, note)), "{tag} {note}");
                }
            }
            assert!(html.contains(&format!(">{}<", label(tag, "Connect"))));
            let js = crate::station(tag, false);
            let get = html
                .split_once("<dialog id=\"get\"")
                .unwrap()
                .1
                .split_once("</dialog>")
                .unwrap()
                .0;
            assert!(
                get.contains("SpaceXway/archive/refs/heads/main.zip")
                    && get.contains(&format!(
                        "cargo run --release --locked -p obs-listen -- --lang {tag}<"
                    ))
            );
            assert!(
                get.contains(env!("CARGO_PKG_VERSION")) && get.contains(label(tag, "sx_source"))
            );
            for leak in ["Keven-Crick", "Python", "ESP32", "US$", "server.py"] {
                assert!(!get.contains(leak));
            }
            assert!(!js.contains("observatory/server.py") && js.contains(label(tag, "sx_move")));
            assert!(html.contains(label(tag, "sx_mine")) && html.contains(label(tag, "sx_adapt")));
            assert!(
                html.contains("© 2026 Keven Crick")
                    && html.contains("github.com/spacelibres/SpaceXway")
            );
            assert!(js.contains("sum('detections')") && js.contains("q.detections"));
            assert!(js.contains(label(tag, "sx_explain")) && js.contains(label(tag, "sx_incl")));
            for leak in [
                "Founding Receiver decoded this craft",
                "What it costs",
                "server.py",
                "member_sender",
                "--share-listentospace",
                "--withdraw-listentospace",
                "ESP.ESPLoader",
                "Only aggregated cells",
                "© · Built by",
                "«",
                "»",
            ] {
                assert!(!html.contains(leak) && !js.contains(leak), "{tag}: {leak}");
            }
            assert!(
                js.contains(label(tag, "Solar orange")) && js.contains(label(tag, "Orbit trails"))
            );
        }
        assert_eq!(crate::page("bogus"), crate::page("en"));
    }
}
