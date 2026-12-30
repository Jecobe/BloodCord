//! The guard. It starts the window (written in Blood) and is the only process
//! that reads the token or talks to Discord.
//!
//! bloodcord-guard [--bot | --user] [-- arguments for the window]
//! bloodcord-guard --browser  (log in again on Discord's own page, then as --user)
//! bloodcord-guard --login    (email and password in the terminal, saves a user token)
//! --user opens the browser login by itself when there is no saved token.
//! Without either it runs the offline demo.
mod demo;
mod discord;
mod login;
mod shape;
mod store;

#[path = "../../rust/src/emoji_data.rs"]
mod emoji_data;

use serde_json::{json, Value};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

fn emoji() -> String {
    let list: Vec<Value> = emoji_data::CATEGORIES.iter().flat_map(|(_, l)| l.iter()).map(|(e, n)| json!({"e": e, "n": n})).collect();
    let search: Vec<Value> = emoji_data::SEARCH.iter().map(|(e, c, w)| json!({"e": e, "c": c, "w": w})).collect();
    shape::line("EMOJI", json!({"list": list, "search": search}))
}

// Discord's login page in its own window; it saves the token itself.
async fn browser_login() -> bool {
    let window = std::env::current_exe().expect("own path").with_file_name(format!("bloodcord-login{}", std::env::consts::EXE_SUFFIX));
    println!("Log in on Discord's page in the window that opens. Use a spare: Discord can ban unofficial clients.");
    match Command::new(&window).status().await {
        Ok(status) if status.success() => {
            println!("Logged in. Opening BloodCord...");
            true
        }
        Ok(_) => {
            eprintln!("guard: not logged in");
            false
        }
        Err(e) => {
            eprintln!("guard: could not open {}: {e}", window.display());
            false
        }
    }
}

#[tokio::main]
async fn main() {
    // Other programs of this user may not attach to this process and read the token.
    #[cfg(target_os = "linux")]
    unsafe {
        libc::prctl(libc::PR_SET_DUMPABLE, 0)
    };
    let _ = rustls::crypto::ring::default_provider().install_default();

    let mut args = std::env::args().skip(1);
    let own: Vec<String> = args.by_ref().take_while(|a| a != "--").collect();
    let kind = match own.first().map(String::as_str) {
        None => None,
        Some("--bot") => Some(discord::Kind::Bot),
        Some("--user") => {
            if !discord::logged_in() && !browser_login().await {
                return;
            }
            Some(discord::Kind::User)
        }
        Some("--browser") => {
            if !browser_login().await {
                return;
            }
            Some(discord::Kind::User)
        }
        Some("--login") => {
            if let Err(why) = login::run().await {
                eprintln!("guard: {why}");
            }
            return;
        }
        Some(other) => return eprintln!("guard: unknown option {other}"),
    };
    let window_args: Vec<String> = args.collect();
    let token = match kind.map(discord::token) {
        Some(Err(why)) => return eprintln!("guard: {why}"),
        other => other.map(|t| t.unwrap()),
    };

    let ui = std::env::current_exe().expect("own path").with_file_name(format!("bloodcord-ui{}", std::env::consts::EXE_SUFFIX));
    let mut child = match Command::new(&ui).args(window_args).env_remove("DISCORD_TOKEN").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() {
        Ok(child) => child,
        Err(e) => return eprintln!("guard: could not start {}: {e}", ui.display()),
    };
    let mut to_ui = child.stdin.take().expect("window input");
    let mut from_ui = BufReader::new(child.stdout.take().expect("window output")).lines();

    let (ui_tx, mut ui_rx) = mpsc::channel::<String>(256);
    let (ask_tx, ask_rx) = mpsc::channel::<String>(64);
    let writer = tokio::spawn(async move {
        while let Some(line) = ui_rx.recv().await {
            if to_ui.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    tokio::spawn(async move {
        while let Ok(Some(line)) = from_ui.next_line().await {
            // The window's protocol lines are JSON; pass other output to the terminal.
            if !line.starts_with('{') {
                eprintln!("{line}");
            } else if ask_tx.send(line).await.is_err() {
                break;
            }
        }
    });

    let _ = ui_tx.send(emoji()).await;
    // Returns when the window asks to quit; dropping the sender then closes its input.
    match token {
        Some(token) => discord::run(token, ui_tx, ask_rx).await,
        None => demo::run(ui_tx, ask_rx).await,
    }
    let _ = writer.await;
    match child.wait().await {
        Ok(status) if status.success() => eprintln!("guard: the window was closed"),
        Ok(status) => eprintln!("guard: the window stopped unexpectedly ({status})"),
        Err(e) => eprintln!("guard: lost the window: {e}"),
    }
}
