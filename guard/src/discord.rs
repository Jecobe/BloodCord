//! A real connection to Discord. The token stays in this process.
//!
//! A bot follows Discord's rules. A user account does not: Discord bans unofficial
//! clients. This one does not pretend to be Discord's own app, answers no captchas
//! and sends only what was typed.
use crate::shape::{self, Ask};
use futures_util::{SinkExt, StreamExt};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{Receiver, Sender};
use tokio_tungstenite::tungstenite::{protocol::WebSocketConfig, Message};

// Fixed addresses: the token is never sent anywhere else.
const API: &str = "https://discord.com/api/v10";
const GATEWAY: &str = "wss://gateway.discord.gg/?v=10&encoding=json";
// Guilds, guild messages, message content.
const INTENTS: u64 = 1 | 1 << 9 | 1 << 15;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Bot,
    User,
}

pub struct Token(Kind, HeaderValue, String);

fn user_token_path() -> Result<String, std::env::VarError> {
    std::env::var("HOME").map(|home| format!("{home}/.config/bloodcord/user-token"))
}

pub fn logged_in() -> bool {
    user_token_path().is_ok_and(|p| std::path::Path::new(&p).exists())
}

fn forget() -> std::io::Result<()> {
    std::fs::remove_file(user_token_path().map_err(std::io::Error::other)?)
}

/// Reads the token file, refusing one other users could read.
pub fn token(kind: Kind) -> Result<Token, String> {
    use std::os::unix::fs::PermissionsExt;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let (file, how) = match kind {
        Kind::Bot => ("token", "put your bot token there (chmod 600)"),
        Kind::User => ("user-token", "run ./bloodcord-guard --browser"),
    };
    let path = format!("{home}/.config/bloodcord/{file}");
    let meta = std::fs::metadata(&path).map_err(|_| format!("no {path}: {how}"))?;
    if meta.permissions().mode() & 0o077 != 0 {
        return Err(format!("{path} is readable by others; run: chmod 600 {path}"));
    }
    let token = std::fs::read_to_string(&path).map_err(|e| e.to_string())?.trim().to_string();
    let value = match kind {
        Kind::Bot => format!("Bot {token}"),
        Kind::User => token.clone(),
    };
    let mut header = HeaderValue::from_str(&value).map_err(|_| "the token has odd characters")?;
    header.set_sensitive(true);
    Ok(Token(kind, header, token))
}

struct Rest(reqwest::Client);

impl Rest {
    fn new(token: &Token) -> Rest {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, token.1.clone());
        Rest(reqwest::Client::builder()
            .default_headers(headers)
            .user_agent(if token.0 == Kind::Bot { "DiscordBot (bloodcord, 0.1)" } else { "BloodCord/0.1" })
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .build()
            .expect("HTTP client"))
    }

    // Is the token good at all? Says only yes or why not.
    async fn check(&self) -> Result<(), String> {
        let r = self.0.get(format!("{API}/users/@me")).send().await.map_err(|e| e.to_string())?;
        let status = r.status().as_u16();
        if status == 200 { Ok(()) } else { Err(format!("{status}: {}", why(r).await)) }
    }

    async fn history(&self, channel: &str) -> Result<Vec<Value>, String> {
        let r = self.0.get(format!("{API}/channels/{channel}/messages?limit=30")).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(why(r).await);
        }
        let mut all: Vec<Value> = r.json().await.map_err(|e| e.to_string())?;
        all.reverse();
        Ok(all.iter().map(shape::message).collect())
    }

    async fn send(&self, channel: &str, content: &str) -> Result<Value, String> {
        // Never ping @everyone or a role by accident.
        let body = json!({"content": content, "allowed_mentions": {"parse": ["users"]}});
        let r = self.0.post(format!("{API}/channels/{channel}/messages")).json(&body).send().await.map_err(|e| e.to_string())?;
        if !r.status().is_success() {
            return Err(why(r).await);
        }
        Ok(shape::message(&r.json().await.map_err(|e| e.to_string())?))
    }
}

async fn why(r: reqwest::Response) -> String {
    let status = r.status();
    let body: Value = r.json().await.unwrap_or(Value::Null);
    if !body["captcha_key"].is_null() {
        return "Discord asked for a captcha, which BloodCord does not answer".into();
    }
    match status.as_u16() {
        401 => "Discord rejected the token".into(),
        403 => "no access to that channel".into(),
        429 => "Discord says slow down".into(),
        _ => body["message"].as_str().map(String::from).unwrap_or_else(|| status.to_string()),
    }
}

struct Session {
    kind: Kind,
    ui: Sender<String>,
    me: String,
    known: HashSet<String>,
    dms: Vec<Value>,
    users: Value,
}

impl Session {
    async fn status(&self, text: &str) {
        eprintln!("guard: {text}");
        let _ = self.ui.send(shape::line("STATUS", json!(text))).await;
    }

    async fn guild(&mut self, g: Value) {
        self.known.extend(g["channels"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str().map(String::from)));
        let _ = self.ui.send(shape::line("GUILD", g)).await;
    }

    async fn direct_messages(&mut self) {
        let g = shape::dms(&self.dms, &self.users, &self.me);
        if g["channels"].as_array().is_some_and(|c| !c.is_empty()) {
            self.guild(g).await;
        }
    }

    async fn dispatch(&mut self, event: &str, d: &Value) {
        match event {
            "READY" => {
                self.me = d["user"]["id"].as_str().unwrap_or("").into();
                let name = d["user"]["username"].as_str().unwrap_or("");
                let _ = self.ui.send(shape::line("READY", json!({"id": self.me, "username": name}))).await;
                if self.kind == Kind::User {
                    self.status("Connected with your account").await;
                    self.dms = d["private_channels"].as_array().cloned().unwrap_or_default();
                    self.users = d["users"].clone();
                    self.direct_messages().await;
                    for g in shape::ready_guilds(d, &self.me) {
                        self.guild(g).await;
                    }
                } else {
                    self.status("Connected as your bot").await;
                }
            }
            "GUILD_CREATE" if d["channels"].is_array() => {
                let g = shape::guild(d, &self.me);
                self.guild(g).await;
            }
            "CHANNEL_CREATE" if d["type"] == 1 || d["type"] == 3 => {
                self.dms.push(d.clone());
                self.direct_messages().await;
            }
            "MESSAGE_CREATE" => {
                let _ = self.ui.send(shape::line("MESSAGE", shape::message(d))).await;
            }
            _ => {}
        }
    }
}

enum End {
    Quit,
    Retry,
    Fatal(String),
}

async fn connection(token: &Token, rest: &Rest, session: &mut Session, asks: &mut Receiver<String>) -> End {
    // An account's first message lists every server at once and can be large.
    let config = WebSocketConfig::default().max_message_size(Some(128 << 20)).max_frame_size(Some(128 << 20));
    let Ok((mut socket, _)) = tokio_tungstenite::connect_async_with_config(GATEWAY, Some(config), false).await else { return End::Retry };
    let mut seq = Value::Null;
    let mut acked = true;
    let mut last_send = Instant::now() - Duration::from_secs(1);
    let mut last_load = last_send;
    let mut beat = tokio::time::interval(Duration::from_secs(3600));
    beat.tick().await;
    loop {
        tokio::select! {
            _ = beat.tick() => {
                // A missed acknowledgement means the connection is dead.
                if !acked || socket.send(Message::text(json!({"op": 1, "d": seq}).to_string())).await.is_err() {
                    return End::Retry;
                }
                acked = false;
            }
            incoming = socket.next() => {
                let text = match incoming {
                    Some(Ok(Message::Text(t))) => t,
                    Some(Ok(Message::Close(frame))) => {
                        let code = frame.map(|f| u16::from(f.code)).unwrap_or(0);
                        return match code {
                            4004 => End::Fatal("Discord rejected the token: restart with --browser".into()),
                            4014 => End::Fatal("Turn on Message Content Intent for your bot, then restart".into()),
                            4010..=4013 => End::Fatal(format!("Discord refused the connection ({code})")),
                            _ => End::Retry,
                        };
                    }
                    Some(Ok(_)) => continue,
                    _ => return End::Retry,
                };
                let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
                if !v["s"].is_null() { seq = v["s"].clone(); }
                match v["op"].as_u64() {
                    Some(0) => session.dispatch(v["t"].as_str().unwrap_or(""), &v["d"]).await,
                    Some(1) => {
                        if socket.send(Message::text(json!({"op": 1, "d": seq}).to_string())).await.is_err() { return End::Retry; }
                    }
                    Some(7) | Some(9) => return End::Retry,
                    Some(10) => {
                        let ms = v["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250).max(1000);
                        beat = tokio::time::interval(Duration::from_millis(ms));
                        beat.tick().await;
                        let mut identify = json!({"op": 2, "d": {"token": token.2,
                            "properties": {"os": "linux", "browser": "BloodCord", "device": "BloodCord"}}});
                        if token.0 == Kind::Bot {
                            identify["d"]["intents"] = INTENTS.into();
                        }
                        if socket.send(Message::text(identify.to_string())).await.is_err() { return End::Retry; }
                    }
                    Some(11) => acked = true,
                    _ => {}
                }
            }
            line = asks.recv() => {
                let Some(line) = line else { return End::Quit };
                match shape::ask(&line, &session.known) {
                    Some(Ask::Quit) => return End::Quit,
                    Some(Ask::Open(channel)) => {
                        // Flicking through channels must not turn into a burst of requests.
                        tokio::time::sleep(Duration::from_millis(500).saturating_sub(last_load.elapsed())).await;
                        last_load = Instant::now();
                        match rest.history(&channel).await {
                            Ok(messages) => {
                                let _ = session.ui.send(shape::line("HISTORY", json!({"channel_id": channel, "messages": messages}))).await;
                            }
                            Err(e) => session.status(&format!("Could not load messages: {e}")).await,
                        }
                    }
                    Some(Ask::Send(channel, content)) => {
                        if last_send.elapsed() < Duration::from_secs(1) {
                            session.status("Slow down: one message a second").await;
                        } else {
                            last_send = Instant::now();
                            match rest.send(&channel, &content).await {
                                Ok(sent) => {
                                    let _ = session.ui.send(shape::line("MESSAGE", sent)).await;
                                }
                                Err(e) => session.status(&format!("Not sent: {e}")).await,
                            }
                        }
                    }
                    None => eprintln!("guard: refused a request from the window"),
                }
            }
        }
    }
}

pub async fn run(token: Token, ui: Sender<String>, mut asks: Receiver<String>) {
    let rest = Rest::new(&token);
    let mut session = Session { kind: token.0, ui, me: String::new(), known: HashSet::new(), dms: Vec::new(), users: Value::Null };
    let mut wait = 5;
    loop {
        session.status("Connecting to Discord").await;
        let started = Instant::now();
        match connection(&token, &rest, &mut session, &mut asks).await {
            End::Quit => return,
            End::Fatal(why) => {
                session.status(&why).await;
                match rest.check().await {
                    Ok(()) => eprintln!("guard: check: the web API accepts this token, so the gateway connection is at fault"),
                    // A dead token is useless; drop it so the next start asks for a new login.
                    Err(e) if e.starts_with("401") && token.0 == Kind::User && forget().is_ok() => {
                        session.status("That login no longer works and was removed. Check the account's email, then start again").await;
                    }
                    Err(e) => eprintln!("guard: check: the web API refuses it too ({e})"),
                }
                while let Some(line) = asks.recv().await {
                    if shape::ask(&line, &session.known) == Some(Ask::Quit) { return }
                }
                return;
            }
            End::Retry => {
                // Back off, so a broken connection cannot hammer Discord.
                wait = if started.elapsed() > Duration::from_secs(60) { 5 } else { (wait * 2).min(300) };
                session.status(&format!("Disconnected, retrying in {wait}s")).await;
                tokio::time::sleep(Duration::from_secs(wait)).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_account_ready_reaches_the_window() {
        let (ui, mut out) = tokio::sync::mpsc::channel(16);
        let mut session = Session { kind: Kind::User, ui, me: String::new(), known: HashSet::new(), dms: Vec::new(), users: Value::Null };
        let ready = json!({"user": {"id": "7", "username": "spare", "email": "secret"}, "analytics_token": "secret",
            "private_channels": [{"id": "20", "type": 1, "recipients": [{"username": "b"}]}],
            "guilds": [{"id": "5", "name": "Lab", "channels": [{"id": "30", "type": 0, "name": "general"}]}]});
        session.dispatch("READY", &ready).await;
        drop(session.ui);
        let mut lines = String::new();
        while let Some(line) = out.recv().await {
            lines.push_str(&line);
        }
        assert!(!lines.contains("secret"));
        for part in [r#""t":"READY""#, "Direct Messages", "general"] {
            assert!(lines.contains(part), "{part}");
        }
        assert!(session.known.contains("20") && session.known.contains("30"));
    }
}
