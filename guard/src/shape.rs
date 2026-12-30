//! Turns Discord's data into the few fields the window needs, and checks what
//! the window asks for. Nothing else crosses between the two.
use serde_json::{json, Value};
use std::collections::HashSet;

const MAX_CONTENT: usize = 2000;

pub fn line(t: &str, d: Value) -> String {
    let mut s = json!({"t": t, "d": d}).to_string();
    s.push('\n');
    s
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

// Ids are digits; anything else becomes "0".
fn id(v: &Value) -> &str {
    let s = text(v);
    if is_id(s) { s } else { "0" }
}

pub fn is_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit())
}

fn each<'a>(v: &'a Value) -> impl Iterator<Item = &'a Value> {
    v.as_array().into_iter().flatten()
}

fn is_me(m: &Value, me: &str) -> bool {
    text(&m["user"]["id"]) == me || text(&m["user_id"]) == me
}

// Accounts and bots are sent guild names in two different places.
fn prop<'a>(g: &'a Value, key: &str) -> &'a Value {
    if g[key].is_null() { &g["properties"][key] } else { &g[key] }
}

fn user_name(u: &Value) -> &str {
    u["global_name"].as_str().unwrap_or_else(|| text(&u["username"]))
}

/// The guilds in a user account's READY, where your own roles may be listed apart.
pub fn ready_guilds(d: &Value, me: &str) -> Vec<Value> {
    each(&d["guilds"])
        .enumerate()
        .filter(|(_, g)| g["channels"].is_array())
        .map(|(i, g)| {
            let mut out = guild(g, me);
            if out["my_roles"].as_array().is_some_and(|r| r.is_empty()) {
                if let Some(m) = each(&d["merged_members"][i]).find(|m| is_me(m, me)) {
                    out["my_roles"] = each(&m["roles"]).map(id).collect::<Vec<_>>().into();
                }
            }
            out
        })
        .collect()
}

/// Direct messages, shaped like a server you own, so the window needs nothing special.
/// `users` is READY's user list, for channels that name people by id only.
pub fn dms(channels: &[Value], users: &Value, me: &str) -> Value {
    let mut list: Vec<&Value> = channels.iter().filter(|c| c["type"] == 1 || c["type"] == 3).collect();
    list.sort_by_key(|c| std::cmp::Reverse(id(&c["last_message_id"]).parse::<u64>().unwrap_or(0)));
    let channels: Vec<Value> = list
        .iter()
        .map(|c| {
            let mut names: Vec<&str> = each(&c["recipients"]).map(user_name).collect();
            if names.is_empty() {
                names = each(&c["recipient_ids"])
                    .filter_map(|r| each(users).find(|u| u["id"] == *r))
                    .map(user_name)
                    .collect();
            }
            let name = c["name"].as_str().filter(|n| !n.is_empty()).map(String::from).unwrap_or_else(|| names.join(", "));
            json!({"id": id(&c["id"]), "kind": 0, "name": name, "parent_id": "0", "permission_overwrites": []})
        })
        .collect();
    json!({"id": "1", "name": "Direct Messages", "owner_id": me, "my_roles": [], "roles": [], "channels": channels})
}

/// A GUILD_CREATE, cut down. `me` is this account's id.
pub fn guild(g: &Value, me: &str) -> Value {
    let my_roles: Vec<&str> = each(&g["members"])
        .find(|m| is_me(m, me))
        .map(|m| each(&m["roles"]).map(id).collect())
        .unwrap_or_default();
    let roles: Vec<Value> = each(&g["roles"])
        .map(|r| json!({"id": id(&r["id"]), "name": text(&r["name"]), "permissions": id(&r["permissions"])}))
        .collect();
    let mut channels: Vec<&Value> = each(&g["channels"]).collect();
    // Discord's order: uncategorised first, then each category with its channels.
    let position = |c: &Value| (c["position"].as_i64().unwrap_or(0), id(&c["id"]).parse::<u64>().unwrap_or(0));
    let category = |c: &Value| -> (i64, u64) {
        if c["type"] == 4 {
            return position(c);
        }
        let parent = id(&c["parent_id"]);
        each(&g["channels"]).find(|p| text(&p["id"]) == parent).map(position).unwrap_or((-1, 0))
    };
    channels.sort_by_key(|c| (category(c), c["type"] != 4, position(c)));
    let channels: Vec<Value> = channels
        .iter()
        .map(|c| {
            let over: Vec<Value> = each(&c["permission_overwrites"])
                .map(|o| json!({"id": id(&o["id"]), "kind": o["type"].as_u64().unwrap_or(0), "allow": id(&o["allow"]), "deny": id(&o["deny"])}))
                .collect();
            json!({"id": id(&c["id"]), "kind": c["type"].as_u64().unwrap_or(0), "name": text(&c["name"]),
                   "parent_id": id(&c["parent_id"]), "permission_overwrites": over})
        })
        .collect();
    json!({"id": id(&g["id"]), "name": text(prop(g, "name")), "owner_id": id(prop(g, "owner_id")),
           "my_roles": my_roles, "roles": roles, "channels": channels})
}

pub fn message(m: &Value) -> Value {
    let author = user_name(&m["author"]);
    let mut content = text(&m["content"]).to_string();
    for a in each(&m["attachments"]) {
        content.push_str(&format!("\n-# [file: {}]", text(&a["filename"])));
    }
    for st in each(&m["sticker_items"]) {
        content.push_str(&format!("\n-# [sticker: {}]", text(&st["name"])));
    }
    for e in each(&m["embeds"]) {
        content.push_str(&format!("\n-# [embed: {}]", e["title"].as_str().unwrap_or("link or media")));
    }
    let mentions: Vec<Value> = each(&m["mentions"]).map(|u| json!({"id": id(&u["id"]), "name": user_name(u)})).collect();
    let time = text(&m["timestamp"]).get(11..16).unwrap_or("");
    json!({"id": id(&m["id"]), "channel_id": id(&m["channel_id"]), "author": author,
           "content": content.trim_start(), "time": time, "mentions": mentions})
}

/// What the window may ask for.
#[derive(Debug, PartialEq)]
pub enum Ask {
    Open(String),
    Send(String, String),
    Quit,
}

/// `None` for anything malformed, too long, or about a channel the guard never showed.
pub fn ask(line: &str, known: &HashSet<String>) -> Option<Ask> {
    if line.len() > 16 * 1024 {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    let channel = text(&v["channel_id"]);
    let content = text(&v["content"]);
    match text(&v["op"]) {
        "quit" => Some(Ask::Quit),
        "open" if known.contains(channel) => Some(Ask::Open(channel.into())),
        "send" if known.contains(channel) && !content.trim().is_empty() && content.chars().count() <= MAX_CONTENT => {
            Some(Ask::Send(channel.into(), content.into()))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> HashSet<String> {
        ["42".to_string()].into()
    }

    #[test]
    fn only_known_channels_and_sane_sizes() {
        assert_eq!(ask(r#"{"op":"send","channel_id":"42","content":"hi"}"#, &known()), Some(Ask::Send("42".into(), "hi".into())));
        assert_eq!(ask(r#"{"op":"send","channel_id":"43","content":"hi"}"#, &known()), None);
        assert_eq!(ask(r#"{"op":"open","channel_id":"42/../../users/@me"}"#, &known()), None);
        assert_eq!(ask(r#"{"op":"send","channel_id":"42","content":"  "}"#, &known()), None);
        let long = format!(r#"{{"op":"send","channel_id":"42","content":"{}"}}"#, "x".repeat(2001));
        assert_eq!(ask(&long, &known()), None);
        assert_eq!(ask("not json", &known()), None);
    }

    #[test]
    fn account_ready_guilds_and_dms() {
        let d = json!({
            "guilds": [{"id": "5", "properties": {"name": "Lab", "owner_id": "9"}, "channels": [], "roles": []}],
            "merged_members": [[{"user_id": "7", "roles": ["8"]}]],
        });
        let g = &ready_guilds(&d, "7")[0];
        assert_eq!((g["name"].as_str(), g["owner_id"].as_str(), g["my_roles"][0].as_str()), (Some("Lab"), Some("9"), Some("8")));
        let list = [json!({"id": "20", "type": 1, "recipient_ids": ["3"], "last_message_id": "1"}),
                    json!({"id": "21", "type": 1, "recipients": [{"username": "b"}], "last_message_id": "2"})];
        let dm = dms(&list, &json!([{"id": "3", "username": "a"}]), "7");
        assert_eq!((dm["channels"][0]["name"].as_str(), dm["channels"][1]["name"].as_str()), (Some("b"), Some("a")));
    }

    #[test]
    fn nothing_extra_reaches_the_window() {
        let g = json!({"id": "1", "name": "g", "owner_id": "2", "session_token": "secret",
                       "channels": [{"id": "3", "type": 0, "name": "c", "secret": "secret"}]});
        assert!(!guild(&g, "2").to_string().contains("secret"));
        let m = json!({"id": "1", "channel_id": "3", "content": "x", "author": {"username": "u", "email": "secret"}});
        assert!(!message(&m).to_string().contains("secret"));
    }
}
