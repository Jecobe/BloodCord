// The highlighter, emoji search and login workloads. ROUNDS 0 prints the output instead of timing it.
use crate::emoji_search::Search;
use crate::{highlight, mix, mix_str, ready_lite, timed, SEED};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fmt::Write;
use std::hint::black_box;

#[derive(Deserialize)]
struct Snippet {
    lang: String,
    code: String,
}

#[derive(Deserialize)]
struct Frecent {
    name: String,
    value: u64,
}

#[derive(Deserialize)]
struct Queries {
    custom: Vec<String>,
    frecent: Vec<Frecent>,
    queries: Vec<String>,
}

fn dump_spans(all: &[Snippet]) -> String {
    let mut out = String::new();
    for s in all {
        for (from, to, tok) in highlight::bench_tokenize(&s.lang, &s.code) {
            write!(out, "{from} {to} {};", tok as u8).unwrap();
        }
        out.push('\n');
    }
    out
}

fn highlight_round(all: &[Snippet]) -> u64 {
    all.iter().flat_map(|s| highlight::bench_tokenize(&s.lang, &s.code)).map(|(from, to, tok)| (to - from) as u64 + tok as u64).sum()
}

fn emoji_round(q: &Queries, used: &HashMap<String, f64>, mut text: Option<&mut String>) -> u64 {
    let mut h = SEED;
    for query in &q.queries {
        let Some(search) = Search::new(query) else { continue };
        let mut hits: Vec<(f64, &str)> = Vec::new();
        for name in &q.custom {
            if search.matches(name) {
                hits.push((search.score(name, used.get(name).copied()), name));
            }
        }
        for (e, n) in crate::emoji_data::CATEGORIES.iter().flat_map(|(_, list)| list.iter()).filter(|(e, n)| search.matches_standard(e, n)) {
            let _ = e;
            hits.push((search.score(n, used.get(*n).copied()), n));
        }
        // Best first, then by name (RustCord's ranking; the sort is stable).
        hits.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        for (score, name) in &hits {
            let points = (score * 1000.0) as u64;
            h = mix(mix_str(h, name), points);
            if let Some(out) = text.as_deref_mut() {
                write!(out, "{name} {points};").unwrap();
            }
        }
        if let Some(out) = text.as_deref_mut() {
            out.push('\n');
        }
    }
    h
}

#[derive(Deserialize)]
struct Overwrite2 {
    id: String,
    kind: u64,
    allow: String,
    deny: String,
}

#[derive(Deserialize)]
struct ModelChannel {
    id: String,
    kind: u64,
    name: Option<String>,
    topic: Option<String>,
    position: i64,
    parent_id: Option<String>,
    permission_overwrites: Vec<Overwrite2>,
}

#[derive(Deserialize)]
struct ModelRole {
    id: String,
    name: String,
    color: u64,
    position: i64,
    permissions: String,
    hoist: bool,
    managed: bool,
    mentionable: bool,
}

#[derive(Deserialize)]
struct ModelEmoji {
    id: String,
    name: String,
    animated: bool,
    available: bool,
    managed: bool,
}

#[derive(Deserialize)]
struct ModelSticker {
    id: String,
    name: String,
    tags: String,
}

fn read_guild(g: &[String; 4], out: &mut String) {
    let channels: Vec<ModelChannel> = serde_json::from_str(&g[0]).unwrap();
    let roles: Vec<ModelRole> = serde_json::from_str(&g[1]).unwrap();
    let emojis: Vec<ModelEmoji> = serde_json::from_str(&g[2]).unwrap();
    let stickers: Vec<ModelSticker> = serde_json::from_str(&g[3]).unwrap();
    write!(out, "{} {} {} {};", channels.len(), roles.len(), emojis.len(), stickers.len()).unwrap();
    for c in &channels {
        write!(out, "{}:{}:{}:{},", c.id, c.kind, c.position, c.permission_overwrites.len()).unwrap();
    }
    for r in &roles {
        write!(out, "{}:{}:{}:{},", r.id, r.name, r.color, r.permissions).unwrap();
    }
    for e in &emojis {
        write!(out, "{}:{},", e.id, e.name).unwrap();
    }
}

pub fn run(what: &str, rounds: u64, dir: &str) {
    let read = |file: &str| std::fs::read_to_string(format!("{dir}/{file}")).expect("data file");
    match what {
        "highlight" => {
            let all: Vec<Snippet> = serde_json::from_str(&read("code.json")).unwrap();
            if rounds == 0 {
                return print!("{}", dump_spans(&all));
            }
            timed(rounds, mix_str(SEED, &dump_spans(&all)), || highlight_round(&all));
        }
        "emoji" => {
            let q: Queries = serde_json::from_str(&read("emoji_queries.json")).unwrap();
            let used: HashMap<String, f64> = q.frecent.iter().map(|f| (f.name.clone(), f.value as f64)).collect();
            let mut text = String::new();
            let sum = emoji_round(&q, &used, Some(&mut text));
            if rounds == 0 {
                return print!("{text}");
            }
            timed(rounds, sum, || emoji_round(&q, &used, None));
        }
        "emojitable" => {
            // RustCord's emoji table, written out for the Blood side to read.
            let list: Vec<Value> = crate::emoji_data::CATEGORIES.iter().flat_map(|(_, l)| l.iter()).map(|(e, n)| serde_json::json!({"e": e, "n": n})).collect();
            let search: Vec<Value> = crate::emoji_data::SEARCH.iter().map(|(e, c, w)| serde_json::json!({"e": e, "c": c, "w": w})).collect();
            std::fs::write(format!("{dir}/emoji_table.json"), serde_json::json!({"list": list, "search": search}).to_string()).unwrap();
        }
        "login" => {
            let ready = read("ready.json");
            let tree = ready_lite::parse(&ready).unwrap();
            let encoded = tree.to_string();
            if rounds == 0 {
                return print!("{encoded}");
            }
            timed(rounds, mix_str(SEED, &encoded), || {
                let t = ready_lite::parse(black_box(&ready)).unwrap();
                black_box(t["guilds"].get(0).is_some()) as u64
            });
        }
        "servers" => {
            let tree = ready_lite::parse(&read("ready.json")).unwrap();
            let guilds: Vec<[String; 4]> = tree["guilds"].as_array().unwrap().iter()
                .map(|g| ["channels", "roles", "emojis", "stickers"].map(|k| g[k].as_str().unwrap_or("[]").to_string()))
                .collect();
            let round = || {
                let mut out = String::new();
                for g in &guilds {
                    read_guild(g, &mut out);
                }
                out
            };
            let text = round();
            if rounds == 0 {
                return print!("{text}");
            }
            timed(rounds, mix_str(SEED, &text), || round().len() as u64);
        }
        _ => panic!("unknown workload"),
    }
}
