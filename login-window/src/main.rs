//! Shows discord.com's login page and saves the token once you are logged in.
//! You type your password into Discord's page; this program never reads it.
//! The browser keeps nothing on disk, and closing it does not log you out.
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::unix::WindowExtUnix;
use tao::window::WindowBuilder;
use wry::{WebViewBuilder, WebViewBuilderExtUnix};

// Discord, and the captcha checks it may show.
const HOSTS: [&str; 3] = ["discord.com", "hcaptcha.com", "challenges.cloudflare.com"];

fn allowed(url: &str) -> bool {
    if url.starts_with("about:") {
        return true;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.contains('@') && HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

fn looks_like_token(t: &str) -> bool {
    (20..=200).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn save(token: &str) -> std::io::Result<()> {
    let dir = format!("{}/.config/bloodcord", std::env::var("HOME").map_err(std::io::Error::other)?);
    std::fs::create_dir_all(&dir)?;
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(format!("{dir}/user-token"))?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    writeln!(file, "{token}")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // WebKit's faster drawing path crashes or stays blank with some NVIDIA drivers.
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    let events = EventLoopBuilder::<String>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Log in to Discord (BloodCord)")
        .with_inner_size(tao::dpi::LogicalSize::new(900.0, 720.0))
        .build(&events)?;
    let got = events.create_proxy();
    let _view = WebViewBuilder::new()
        .with_url("https://discord.com/login")
        .with_incognito(true)
        .with_initialization_script(include_str!("capture.js"))
        .with_ipc_handler(move |request| {
            let from_discord = request.uri().scheme_str() == Some("https") && request.uri().host() == Some("discord.com");
            if from_discord && looks_like_token(request.body()) {
                let _ = got.send_event(request.into_body());
            }
        })
        .with_navigation_handler(|url| allowed(&url))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .build_gtk(window.default_vbox().ok_or("no window contents")?)?;

    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(token) => match save(&token) {
                Ok(()) => *flow = ControlFlow::Exit,
                Err(e) => {
                    eprintln!("login: could not save the token: {e}");
                    *flow = ControlFlow::ExitWithCode(1);
                }
            },
            // Closed without logging in.
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::ExitWithCode(1),
            _ => {}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_on_discord() {
        assert!(allowed("https://discord.com/login") && allowed("https://newassets.hcaptcha.com/x"));
        for bad in ["http://discord.com/", "https://discord.com.evil.net/", "https://evildiscord.com/", "https://discord.com@evil.net/", "file:///etc/passwd"] {
            assert!(!allowed(bad), "{bad}");
        }
        assert!(looks_like_token("MTAx.GaBc_d-efghijklmnop") && !looks_like_token("Bearer abc def ghijklmnop"));
    }
}
