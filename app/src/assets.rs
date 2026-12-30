pub const FILES: &[(&str, &str)] = &[
    ("/", include_str!("../../assets/ui/index.html")),
    ("/kiosk", include_str!("../../assets/ui/kiosk.html")),
    ("/app.js", include_str!("../../assets/ui/app.js")),
    ("/sky3d.js", include_str!("../../assets/ui/sky3d.js")),
    (
        "/three.min.js",
        include_str!("../../assets/ui/three.min.js"),
    ),
    ("/styles.css", include_str!("../../assets/ui/styles.css")),
    ("/kiosk.js", include_str!("../../assets/ui/kiosk.js")),
    ("/icon.svg", include_str!("../../assets/ui/icon.svg")),
    (
        "/manifest.webmanifest",
        include_str!("../../assets/ui/manifest.webmanifest"),
    ),
];
pub fn localized(path: &str, lang: &str, wasm: bool) -> Option<String> {
    let mut s = FILES.iter().find(|x| x.0 == path)?.1.to_owned();
    if path == "/manifest.webmanifest" {
        let mut v: serde_json::Value = serde_json::from_str(&s).ok()?;
        v["icons"]
            .as_array_mut()?
            .retain(|icon| icon["src"] != "/icon.png");
        if wasm {
            v["shortcuts"][0]["url"] = serde_json::json!("kiosk.html");
        }
        return Some(v.to_string());
    }
    let html = matches!(path, "/" | "/kiosk");
    if html {
        s = s
            .replace("lang=\"en\"", &format!("lang=\"{lang}\""))
            .replace("icon.png", "icon.svg");
        if wasm {
            for file in ["app", "kiosk"] {
                s = s.replace(
                    &format!("<script src=\"{file}.js\" defer></script>"),
                    "<script type=\"module\" src=\"boot.js\"></script>",
                );
            }
            s = s.replace("href=\"kiosk\"", "href=\"kiosk.html\"");
        }
    }
    if wasm && path == "/app.js" {
        s = s
            .replace(
                "i.src = `api/frame.png?at=${Date.now()}`",
                "i.src = globalThis.observatory.frame()",
            )
            .replace("['kiosk',", "['kiosk.html',");
    }
    if lang != "en" && (html || matches!(path, "/app.js" | "/kiosk.js")) {
        for row in include_str!("locales.txt").lines() {
            let mut t = row.split('|');
            let key = t.next()?;
            let tr = t.nth(usize::from(lang == "ja"))?;
            if html {
                s = s
                    .replace(&format!(">{key}<"), &format!(">{tr}<"))
                    .replace(&format!(">{key} <"), &format!(">{tr} <"))
                    .replace(&format!("alt=\"{key}\""), &format!("alt=\"{tr}\""))
                    .replace(
                        &format!("aria-label=\"{key}\""),
                        &format!("aria-label=\"{tr}\""),
                    )
            } else if !matches!(key, "decoded" | "overhead" | "tower cells" | "connecting") {
                s = s.replace(&format!("'{key}'"), &format!("'{tr}'"))
            }
        }
    }
    Some(s)
}
