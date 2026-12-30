// The RustCord side of the benchmark: `rustcord-baseline WORKLOAD ROUNDS DATA_DIR`.
// Permission and search code is RustCord's (store.rs, ui/switcher.rs, ui/slash.rs), cut out of its app types.
// Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)
#![allow(dead_code)]

mod emoji;
mod emoji_data;
mod emoji_search;
mod highlight;
mod markdown;
mod more;
mod ready_lite;
mod i18n {
    pub fn tr(s: &str) -> &str {
        s
    }
}

use markdown::{Block, Inline, LineKind, Style};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Id(pub u64);

fn mix(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x100000001b3)
}

fn mix_str(h: u64, s: &str) -> u64 {
    s.bytes().fold(h, |h, b| mix(h, b as u64))
}

const SEED: u64 = 0xcbf29ce484222325;

// ---- markdown ----

fn flags(s: &Style) -> String {
    let mut out = String::new();
    for (on, c) in [(s.bold, 'b'), (s.italic, 'i'), (s.underline, 'u'), (s.strike, 's'), (s.code, 'c')] {
        if on {
            out.push(c);
        }
    }
    if let Some(n) = s.spoiler {
        write!(out, "|{n}").unwrap();
    }
    out
}

fn opt<T: std::fmt::Display>(x: Option<T>) -> String {
    x.map_or("-".to_string(), |n| n.to_string())
}

fn dump_inline(i: &Inline, out: &mut String) {
    match i {
        Inline::Text(t, s) => write!(out, "T<{}>{t}", flags(s)),
        Inline::Link { text, url, style } => write!(out, "L<{}>{text} {url}", flags(style)),
        Inline::User(id) => write!(out, "U{}", id.0),
        Inline::Channel(id) => write!(out, "C{}", id.0),
        Inline::Role(id) => write!(out, "R{}", id.0),
        Inline::Game(id) => write!(out, "G{}", id.0),
        Inline::Emoji { name, id, animated } => write!(out, "E{name} {} {}", id.0, *animated as u8),
        Inline::Unicode { seq, style } => write!(out, "N<{}>{seq}", flags(style)),
        Inline::Timestamp { unix, style } => write!(out, "S{unix} {style}"),
        Inline::Everyone(w) => write!(out, "V{w}"),
        Inline::Command(name) => write!(out, "M{name}"),
        Inline::Nav(page) => write!(out, "A{page}"),
        Inline::ChannelLink { guild, channel, message, url } => write!(out, "H{} {} {} {url}", opt(guild.map(|g| g.0)), channel.0, opt(message.map(|m| m.0))),
        Inline::Covered(n, inner) => {
            write!(out, "X{n} ").unwrap();
            dump_inline(inner, out);
            Ok(())
        }
    }
    .unwrap();
    out.push('\x1f');
}

fn dump(blocks: &[Block]) -> String {
    let mut out = String::new();
    for b in blocks {
        match b {
            Block::Line { kind, quote, inlines } => {
                let k = match kind {
                    LineKind::Normal => "n".to_string(),
                    LineKind::Heading(n) => format!("h{n}"),
                    LineKind::Bullet(d) => format!("b{d}"),
                    LineKind::Numbered(n, d) => format!("o{n}.{d}"),
                    LineKind::Subtext => "s".to_string(),
                };
                write!(out, "\x1eL{k} {}\x1f", *quote as u8).unwrap();
                for i in inlines {
                    dump_inline(i, &mut out);
                }
            }
            Block::Code { lang, code, quote, spoiler } => write!(out, "\x1eC {} {} {lang}\x1f{code}", *quote as u8, opt(*spoiler)).unwrap(),
        }
    }
    out
}

fn count(blocks: &[Block]) -> u64 {
    blocks.len() as u64 + blocks.iter().map(|b| if let Block::Line { inlines, .. } = b { inlines.len() as u64 } else { 0 }).sum::<u64>()
}

// ---- permissions ----

const ADMINISTRATOR: u64 = 1 << 3;
const VIEW_CHANNEL: u64 = 1 << 10;

#[derive(Deserialize)]
struct Overwrite {
    id: u64,
    kind: u64,
    allow: String,
    deny: String,
}

#[derive(Deserialize)]
struct Role {
    id: u64,
    permissions: String,
}

#[derive(Deserialize)]
struct Channel {
    id: u64,
    kind: u64,
    parent_id: u64,
    overwrites: Vec<Overwrite>,
}

#[derive(Deserialize)]
struct Guild {
    id: u64,
    owner_id: u64,
    me: u64,
    my_roles: Vec<u64>,
    roles: Vec<Role>,
    channels: Vec<Channel>,
}

fn bits(s: &str) -> u64 {
    s.parse().unwrap_or(0)
}

fn base_perms(g: &Guild) -> u64 {
    if g.owner_id == g.me {
        return u64::MAX;
    }
    let mut perms = 0;
    for r in &g.roles {
        if r.id == g.id || g.my_roles.contains(&r.id) {
            perms |= bits(&r.permissions);
        }
    }
    if perms & ADMINISTRATOR != 0 {
        return u64::MAX;
    }
    perms
}

fn apply(g: &Guild, ch: &Channel, base: u64) -> u64 {
    let mut perms = base;
    let ows = &ch.overwrites;
    if ows.is_empty() {
        return perms;
    }
    if let Some(o) = ows.iter().find(|o| o.id == g.id && o.kind != 1) {
        perms &= !bits(&o.deny);
        perms |= bits(&o.allow);
    }
    let (mut allow, mut deny) = (0u64, 0u64);
    for o in ows.iter().filter(|o| o.kind != 1 && o.id != g.id && g.my_roles.contains(&o.id)) {
        allow |= bits(&o.allow);
        deny |= bits(&o.deny);
    }
    perms &= !deny;
    perms |= allow;
    if let Some(o) = ows.iter().find(|o| o.kind == 1 && o.id == g.me) {
        perms &= !bits(&o.deny);
        perms |= bits(&o.allow);
    }
    perms
}

fn channel_perms(g: &Guild, by_id: &HashMap<u64, usize>, i: usize) -> u64 {
    let base = base_perms(g);
    if base == u64::MAX {
        return base;
    }
    let ch = &g.channels[i];
    if matches!(ch.kind, 10..=12) {
        if let Some(&p) = by_id.get(&ch.parent_id) {
            return apply(g, &g.channels[p], base);
        }
    }
    apply(g, ch, base)
}

fn permissions_round(g: &Guild, by_id: &HashMap<u64, usize>) -> u64 {
    (0..g.channels.len()).fold(SEED, |h, i| {
        let p = channel_perms(g, by_id, i);
        mix(h, if p & VIEW_CHANNEL != 0 { p } else { 0 })
    })
}

// ---- search ----

#[derive(Deserialize)]
struct Label {
    label: String,
    sub: String,
}

#[derive(Deserialize)]
struct SearchData {
    labels: Vec<Label>,
    queries: Vec<String>,
}

fn switcher_score(label: &str, sub: &str, q: &str) -> Option<u8> {
    if q.is_empty() {
        return Some(2);
    }
    let l = label.trim_start_matches('#').to_lowercase();
    if l.starts_with(q) {
        Some(0)
    } else if l.contains(q) {
        Some(1)
    } else if sub.to_lowercase().contains(q) {
        Some(2)
    } else {
        None
    }
}

fn fuzzy(needle: &str, hay: &str) -> bool {
    let (n, h) = (needle.chars().count(), hay.chars().count());
    if n > h {
        return false;
    }
    if n == h {
        return needle == hay;
    }
    let mut rest = hay.chars();
    needle.chars().all(|c| rest.any(|x| x == c))
}

fn choice_score(name: &str, q: &str) -> Option<u8> {
    let n = name.to_lowercase();
    let score = if n.starts_with(q) {
        if n == q {
            10
        } else {
            7
        }
    } else if n.contains(q) {
        5
    } else if q.split([',', ' ']).filter(|w| !w.is_empty()).all(|w| n.contains(w)) {
        3
    } else if fuzzy(q, &n) {
        1
    } else {
        return None;
    };
    Some(score)
}

fn search_round(data: &SearchData) -> u64 {
    let mut h = SEED;
    for q in &data.queries {
        let mut found = Vec::new();
        for (i, l) in data.labels.iter().enumerate() {
            if let Some(rank) = switcher_score(&l.label, &l.sub, q) {
                found.push((rank as u64) << 32 | i as u64);
            }
        }
        found.sort();
        for k in found.iter().take(30) {
            h = mix(h, *k);
        }
        for (i, l) in data.labels.iter().enumerate() {
            if let Some(score) = choice_score(&l.label, q) {
                h = mix(h, (score as u64) << 32 | i as u64);
            }
        }
    }
    h
}

// ---- gateway ----

#[derive(Deserialize)]
struct User {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
    bot: bool,
}

#[derive(Deserialize)]
struct Attachment {
    id: String,
    filename: String,
    url: String,
    size: u64,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Deserialize)]
struct Message {
    id: String,
    channel_id: String,
    guild_id: Option<String>,
    author: User,
    content: String,
    timestamp: String,
    edited_timestamp: Option<String>,
    tts: bool,
    pinned: bool,
    mention_everyone: bool,
    mentions: Vec<User>,
    mention_roles: Vec<String>,
    attachments: Vec<Attachment>,
}

#[derive(Deserialize)]
struct Dispatch {
    op: u8,
    s: u64,
    d: Message,
}

fn decode_round(lines: &[&str]) -> u64 {
    lines.iter().fold(SEED, |h, line| {
        let m: Dispatch = serde_json::from_str(line).expect("bad input");
        let h = mix(h, m.s);
        let h = mix_str(h, &m.d.id);
        let h = mix(h, m.d.content.len() as u64);
        let h = mix(h, m.d.author.username.len() as u64);
        mix(h, (m.d.mentions.len() * 1000 + m.d.attachments.len() * 10 + m.d.mention_roles.len()) as u64)
    })
}

fn timed(rounds: u64, mut sum: u64, mut round: impl FnMut() -> u64) {
    let start = Instant::now();
    for _ in 0..rounds {
        sum = mix(sum, black_box(round()));
    }
    println!("{} {sum}", start.elapsed().as_nanos());
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (what, rounds, dir) = (a[0].as_str(), a[1].parse::<u64>().expect("rounds"), &a[2]);
    let read = |file: &str| std::fs::read_to_string(format!("{dir}/{file}")).expect("data file");
    match what {
        "dump" => {
            let msgs: Vec<String> = serde_json::from_str(&read("odd.json")).unwrap();
            for m in &msgs {
                print!("{}\x1d\n", dump(&markdown::parse(m)));
            }
        }
        "markdown" => {
            let msgs: Vec<String> = serde_json::from_str(&read("messages.json")).unwrap();
            let sum = msgs.iter().fold(0, |h, m| mix_str(h, &dump(&markdown::parse(m))));
            timed(rounds, sum, || msgs.iter().map(|m| count(&markdown::parse(m))).sum());
        }
        "permissions" => {
            let g: Guild = serde_json::from_str(&read("guild.json")).unwrap();
            let by_id: HashMap<u64, usize> = g.channels.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
            timed(rounds, 0, || permissions_round(&g, &by_id));
        }
        "search" => {
            let data: SearchData = serde_json::from_str(&read("search.json")).unwrap();
            timed(rounds, 0, || search_round(&data));
        }
        "decode" => {
            let text = read("gateway.jsonl");
            let lines: Vec<&str> = text.lines().collect();
            timed(rounds, 0, || decode_round(&lines));
        }
        _ => more::run(what, rounds, dir),
    }
}
