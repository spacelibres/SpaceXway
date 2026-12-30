//! Loopback-only GitHub receiver. Never execute a command or path from a payload.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    hook::serve()
}

#[cfg(not(target_arch = "wasm32"))]
mod hook {
    use ring::hmac::{self, Key};
    use serde_json::Value;
    use std::{fs, io::Read};
    use tiny_http::{Request, Response, Server};

    const MAX: u64 = 2 * 1024 * 1024;
    fn verify(key: &Key, body: &[u8], signature: &str) -> bool {
        let Some(hex) = signature.strip_prefix("sha256=") else {
            return false;
        };
        if hex.len() != 64 || !hex.is_ascii() {
            return false;
        }
        let mut tag = [0u8; 32];
        for (i, b) in tag.iter_mut().enumerate() {
            let Ok(n) = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16) else {
                return false;
            };
            *b = n;
        }
        hmac::verify(key, body, &tag).is_ok()
    }

    fn dispatch(key: &Key, event: &str, signature: &str, body: &[u8]) -> u16 {
        if !verify(key, body, signature) {
            return 403;
        }
        let Ok(data) = serde_json::from_slice::<Value>(body) else {
            return 400;
        };
        if data["repository"]["full_name"] != "spacelibres/SpaceXway"
            || data["repository"]["id"] != 1518274964_u64
        {
            return 403;
        }
        match event {
            "ping" => 200,
            "push" if data["ref"] == "refs/heads/main" && data["deleted"] == false => 202,
            _ => 204,
        }
    }

    fn accept(req: &mut Request, key: &Key) -> u16 {
        if req.url() != "/hooks/github" || req.method().as_str() != "POST" {
            return 404;
        }
        let mut body = Vec::new();
        if req
            .as_reader()
            .take(MAX + 1)
            .read_to_end(&mut body)
            .is_err()
        {
            return 400;
        }
        if body.len() as u64 > MAX {
            return 413;
        }
        let header = |name: &'static str| {
            req.headers()
                .iter()
                .find(|h| h.field.equiv(name))
                .map_or("", |h| h.value.as_str())
        };
        let status = dispatch(
            key,
            header("X-GitHub-Event"),
            header("X-Hub-Signature-256"),
            &body,
        );
        // Coalesce pushes. systemd launches a separate unprivileged worker that
        // independently fetches the current tip of the fixed repository.
        if status == 202 && fs::write("/var/lib/sxhook/queue/main", b"main\n").is_err() {
            return 503;
        }
        status
    }

    pub fn serve() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let dir = std::env::var_os("CREDENTIALS_DIRECTORY").ok_or("systemd credentials missing")?;
        let secret = fs::read_to_string(std::path::Path::new(&dir).join("hook"))?;
        if secret.trim().len() < 32 {
            return Err("short secret".into());
        }
        let key = Key::new(hmac::HMAC_SHA256, secret.trim().as_bytes());
        for mut req in Server::http("127.0.0.1:18091")?.incoming_requests() {
            let status = accept(&mut req, &key);
            eprintln!("GitHub delivery HTTP {status}");
            let _ = req.respond(Response::empty(status));
        }
        Ok(())
    }
    #[test]
    fn rejects_forgery_and_ignores_other_refs() {
        use std::fmt::Write;
        let key = Key::new(hmac::HMAC_SHA256, b"test-only");
        for (repo, branch, deleted, expected) in [
            ("spacelibres/SpaceXway", "main", false, 202),
            ("spacelibres/SpaceXway", "test", false, 204),
            ("spacelibres/SpaceXway", "main", true, 204),
            ("another/SpaceXway", "main", false, 403),
        ] {
            let payload=serde_json::json!({"repository":{"full_name":repo,"id":1518274964},"ref":format!("refs/heads/{branch}"),"deleted":deleted}).to_string();
            let mut sig = String::from("sha256=");
            for b in hmac::sign(&key, payload.as_bytes()).as_ref() {
                write!(&mut sig, "{b:02x}").unwrap()
            }
            assert_eq!(dispatch(&key, "push", &sig, payload.as_bytes()), expected);
            assert_eq!(dispatch(&key, "push", &sig, b"{}"), 403);
            assert_eq!(
                dispatch(&key, "push", "sha256=xyz", payload.as_bytes()),
                403
            );
        }
    }
}
