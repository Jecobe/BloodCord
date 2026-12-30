//! An offline, made-up Discord. No account, no network.
use crate::shape::{self, Ask};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::sync::mpsc::{Receiver, Sender};

const ME: &str = "100";

fn message(id: u64, channel: &str, author: &str, content: &str) -> Value {
    json!({"id": id.to_string(), "channel_id": channel, "content": content,
           "timestamp": format!("2026-12-30T16:{:02}:00", if id < 2000 { id - 1000 } else { 9 + id - 2000 } % 60), "author": {"username": author}})
}

fn guilds() -> Vec<Value> {
    let ch = |id: &str, kind: u64, pos: i64, name: &str, parent: &str| {
        json!({"id": id, "type": kind, "position": pos, "name": name, "parent_id": parent, "permission_overwrites": []})
    };
    // VIEW_CHANNEL (1024) for everyone; "mods-only" takes it away, so it is not listed.
    let mut hidden = ch("215", 0, 9, "mods-only", "210");
    hidden["permission_overwrites"] = json!([{"id": "200", "type": 0, "allow": "0", "deny": "1024"}]);
    vec![
        json!({"id": "200", "name": "Blood Bank", "owner_id": "1", "members": [{"user": {"id": ME}, "roles": []}],
            "roles": [{"id": "200", "name": "everyone", "permissions": "3072"}],
            "channels": [ch("210", 4, 0, "the lab", ""), ch("211", 0, 1, "general", "210"), ch("212", 0, 2, "code", "210"),
                         ch("213", 0, 3, "memes", "210"), hidden]}),
        json!({"id": "300", "name": "Rust Refugees", "owner_id": "1", "members": [{"user": {"id": ME}, "roles": []}],
            "roles": [{"id": "300", "name": "everyone", "permissions": "3072"}],
            "channels": [ch("310", 4, 0, "support group", ""), ch("311", 0, 1, "borrow-checker", "310"), ch("312", 0, 2, "off-topic", "310")]}),
    ]
}

fn history() -> HashMap<String, Vec<Value>> {
    let mut all: HashMap<String, Vec<Value>> = HashMap::new();
    let rows: &[(&str, &str, &str)] = &[
        ("211", "vex", "# Welcome to BloodCord\nThis window is **written in Blood**. A small *Rust* guard sits behind it."),
        ("211", "mira", "so is it actually faster?"),
        ("211", "vex", "> decoding messages: **2.1x**\n> permissions: 1.5x *slower*, for now\nsee <#212> for code 🩸"),
        ("211", "mira", "try the emoji box: type `:sku` and press Tab. ||no spoilers||"),
        ("212", "vex", "the guard only lets through what it knows:\n```rust\nmatch text(&v[\"op\"]) {\n    \"quit\" => Some(Ask::Quit), // bye\n    _ => None,\n}\n```"),
        ("212", "mira", "and Blood reads like this\n```js\nconst answer = await fetch(`https://example.com/${id}`);\nif (answer !== null) console.log(\"got it\", 42);\n```"),
        ("213", "mira", "- no garbage collector\n- no token in the window\n- no bans (it is all made up)"),
        ("400", "mira", "psst, this is a direct message"),
        ("311", "ferris", "I fought the borrow checker and the borrow checker won.\n-# again"),
        ("312", "ferris", "what is this red app"),
    ];
    for (i, (channel, author, content)) in rows.iter().enumerate() {
        all.entry(channel.to_string()).or_default().push(message(1000 + i as u64, channel, author, content));
    }
    all
}

pub async fn run(ui: Sender<String>, mut asks: Receiver<String>) {
    let mut history = history();
    let mut known = HashSet::new();
    let mut next = 2000u64;
    let _ = ui.send(shape::line("READY", json!({"id": ME, "username": "you (demo)"}))).await;
    let direct = [json!({"id": "400", "type": 1, "recipients": [{"username": "mira"}]})];
    let dms = shape::dms(&direct, &Value::Null, ME);
    for g in guilds().iter().map(|g| shape::guild(g, ME)).chain(std::iter::once(dms)) {
        known.extend(g["channels"].as_array().into_iter().flatten().filter_map(|c| c["id"].as_str().map(String::from)));
        let _ = ui.send(shape::line("GUILD", g)).await;
    }
    let _ = ui.send(shape::line("STATUS", json!("Demo: offline, nothing is sent"))).await;
    while let Some(line) = asks.recv().await {
        match shape::ask(&line, &known) {
            Some(Ask::Open(channel)) => {
                let messages: Vec<Value> = history.get(&channel).into_iter().flatten().map(shape::message).collect();
                let _ = ui.send(shape::line("HISTORY", json!({"channel_id": channel, "messages": messages}))).await;
            }
            Some(Ask::Send(channel, content)) => {
                next += 1;
                let mine = message(next, &channel, "you", &content);
                let _ = ui.send(shape::line("MESSAGE", shape::message(&mine))).await;
                history.entry(channel.clone()).or_default().push(mine);
                tokio::time::sleep(Duration::from_millis(600)).await;
                next += 1;
                let reply = message(next, &channel, "mira", &format!("> {}\nloud and clear 🩸", content.lines().next().unwrap_or("")));
                let _ = ui.send(shape::line("MESSAGE", shape::message(&reply))).await;
                history.entry(channel).or_default().push(reply);
            }
            Some(Ask::Quit) => break,
            None => eprintln!("guard: refused a request from the window"),
        }
    }
}
