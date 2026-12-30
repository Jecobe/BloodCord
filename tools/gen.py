#!/usr/bin/env python3
"""Writes the benchmark data. Seeded, so every run gives the same files. No real Discord data."""
import json, pathlib, random, sys

out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "data")
out.mkdir(exist_ok=True)
r = random.Random(2026)

WORDS = ("the a to and it is we you that this lol yeah no game server later tonight build ship "
         "blood rust fast slow test works broke fix patch update voice chat pull request merge "
         "café naïve Ærø ok nice thanks").split()
# The odd pieces of RustCord's own no_message_is_too_odd_to_read test, and a few more.
ODD = ["`", "``", "```", "\n", "\n", "\n", "> ", ">>> ", ">", "# ", "### ", "-# ", "- ", "  * ", "1. ", "||", "|",
       "**", "*", "_", "__", "~~", "[x](", "[", "](", "https://a.b/c", ")", "(", "<", ">", "<:a:1>", "<@5>",
       "<t:1:R>", "</a b:1>", "\\", "¯\\_(ツ)_/¯", "\ufffc", " ", "a", "é", "👍", "\"",
       "https://discord.com/channels/1/2", "@everyone",
       "@here", "<@!7>", "<@&8>", "<#9>", "<@$3>", "<a:party:12>", "<id:guide>", "<t:-5>", "'", ".",
       "https://canary.discord.com/channels/@me/4/5?x=1", "1️⃣", "🇫🇮", "👩‍💻", "✌🏽", "❤️", "rs\n", "x_y", "<https://q.r>"]

def odd():
    return "".join(r.choice(ODD) for _ in range(r.randint(1, 24)))

def sentence():
    return " ".join(r.choice(WORDS) for _ in range(r.randint(3, 18)))

def chat():
    s = sentence()
    extra = r.choice(["", "", "", "", f" <@{r.randint(10**17, 10**18)}>", " https://example.com/a/b?c=1.",
                      " **really**", " *maybe*", " `code()`", " 👍", " ||secret||", f" <:pog:{r.randint(10**17, 10**18)}>",
                      " @everyone", " snake_case_name", f" <#{r.randint(10**17, 10**18)}>"])
    return s + extra

def rich():
    parts = [f"## {sentence()}", f"- {sentence()}", f"- **{sentence()}**", f"  - __{sentence()}__",
             f"1. {sentence()}", f"2. {sentence()} ~~{sentence()}~~", f"> {sentence()}", f"> *{sentence()}*",
             "```rust\nfn main() {\n    println!(\"hi\");\n}\n```", f"||{sentence()}\n{sentence()}||",
             f"[{sentence()}](https://example.com/{r.randint(1, 999)})", f"-# {sentence()}", sentence(), sentence()]
    return "\n".join(r.sample(parts, r.randint(2, 8)))

def message():
    k = r.random()
    return chat() if k < 0.75 else rich() if k < 0.95 else odd()

def dump(name, value):
    (out / name).write_text(json.dumps(value, ensure_ascii=False, separators=(",", ":")))

dump("messages.json", [message() for _ in range(10000)])
# For the parity check only: every output of both parsers must be identical on these.
dump("odd.json", [odd() for _ in range(100000)] + [message() for _ in range(20000)])

GUILD, ME = 1000, 2000
role_ids = [GUILD] + [3000 + i for i in range(120)]
mine = r.sample(role_ids[1:], 14)
def perm():
    return str(r.getrandbits(50) & ~(1 << 3))
def overwrites():
    ow = []
    if r.random() < 0.6:
        ow.append({"id": GUILD, "kind": 0, "allow": perm(), "deny": perm()})
    for rid in r.sample(role_ids[1:], r.randint(0, 8)):
        ow.append({"id": rid, "kind": 0, "allow": perm(), "deny": perm()})
    if r.random() < 0.1:
        ow.append({"id": ME, "kind": 1, "allow": perm(), "deny": perm()})
    return ow
channels = []
for i in range(500):
    thread = i > 50 and r.random() < 0.2
    channels.append({"id": 5000 + i, "kind": 11 if thread else 0,
                     "parent_id": 5000 + r.randrange(50) if thread else 0, "overwrites": [] if thread else overwrites()})
dump("guild.json", {"id": GUILD, "owner_id": 1, "me": ME, "my_roles": mine,
                    "roles": [{"id": i, "permissions": perm()} for i in role_ids], "channels": channels})

NAMES = "general random help memes dev off-topic announcements voice-lounge Ærø-fans Café bot-spam clips music art".split()
labels = [{"label": ("#" if r.random() < 0.5 else "") + r.choice(NAMES) + r.choice(["", "-" + r.choice(WORDS), " " + r.choice(WORDS).title()]),
           "sub": r.choice(WORDS).title() + " " + r.choice(["Server", "Club", "Gang", "HQ"])} for _ in range(3000)]
dump("search.json", {"labels": labels, "queries": ["g", "gen", "general", "help", "dev", "mus", "café", "off topic",
                                                   "vl", "announce", "zzz", "server", "ærø", "bot spam", "cl", "art"]})

def user():
    return {"id": str(r.randint(10**17, 10**18)), "username": r.choice(WORDS) + str(r.randint(1, 999)),
            "global_name": r.choice([None, "Some Name", "Åsa"]), "avatar": r.choice([None, "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6"]),
            "bot": r.random() < 0.05}
lines = []
for i in range(5000):
    att = [{"id": str(10**17 + i), "filename": "image.png", "url": "https://cdn.example.com/a/image.png",
            "size": r.randint(100, 10**7), "width": 800, "height": 600}] if r.random() < 0.1 else []
    lines.append(json.dumps({"op": 0, "s": i + 1, "d": {
        "id": str(10**18 + i), "channel_id": "5001", "guild_id": "1000", "author": user(), "content": message(),
        "timestamp": "2026-12-30T12:00:00.000000+00:00", "edited_timestamp": None, "tts": False, "pinned": False,
        "mention_everyone": False, "mentions": [user() for _ in range(r.choice([0, 0, 0, 1, 2]))],
        "mention_roles": [str(3001)] if r.random() < 0.05 else [], "attachments": att}}, ensure_ascii=False, separators=(",", ":")))
(out / "gateway.jsonl").write_text("\n".join(lines) + "\n")

# ---- code blocks ----
SNIPPETS = {
    "rust": '#[derive(Debug)]\nstruct Point { x: i32 }\nfn main() {\n    let p = Point { x: 0x1F }; // origin\n    println!("{:?} {}", p, \'a\');\n}\n/* block\ncomment */\nfn id<\'a>(s: &\'a str) -> &\'a str { s }',
    "js": "import fs from 'fs';\nconst x = await fetch(`https://a.b/${id}`);\n@dec class A extends B { get y() { return null; } }\nif (x !== undefined) console.log(1.5e3, \"q\\\"uote\"); // done",
    "python": "@staticmethod\ndef f(a, b=None):\n    \"\"\"doc\n    string\"\"\"\n    for i in range(10):\n        print(f'{i}')  # note\n    return True",
    "cpp": "#include <vector>\nnamespace n { class A : public B {\n  int f(const char* s) { return printf(\"%s\", s) + 42u; }\n}; }",
    "lua": "--[[ long\ncomment ]]\nlocal function f(x) if x == nil then return game.Workspace end end -- short",
    "bash": "#!/bin/sh\nfor f in *.txt; do echo \"$f ${HOME}\" | grep -v x; done  # loop",
    "SQL": "SELECT id, COUNT(*) FROM users WHERE name LIKE 'a%' -- c\nGROUP BY id ORDER BY id LIMIT 10;",
    "json": '{"name": "x", "n": [1, 2.5, true, null], // c\n "deep": {"k": "v"}}',
    "yaml": "name: build\non: [push]\njobs:\n  run-it:\n    ok: true  # yes",
    "toml": "[package]\nname = \"x\"\n; other\nenabled = false",
    "css": ".a { color: red !important; }\n@media (x) { font-size: 12px; } /* c */",
    "html": "<!DOCTYPE html>\n<!-- c -->\n<div class=\"a\" data-x='1'><br/></div>",
    "diff": "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n same",
    "text": "just words 123",
}
def snippet():
    lang = r.choice(list(SNIPPETS))
    lines = SNIPPETS[lang].split("\n")
    picked = [r.choice(lines) for _ in range(r.randint(1, 30))]
    if r.random() < 0.3:
        picked.append(odd() + r.choice(["\"", "'", "/*", "`", "#[", "${", "é_1", "名前 x()"]))
    if r.random() < 0.5:
        return {"lang": lang, "code": SNIPPETS[lang]}
    return {"lang": r.choice([lang, lang, " " + lang.upper()]), "code": "\n".join(picked)}
dump("code.json", [snippet() for _ in range(4000)])

# ---- emoji search ----
PARTS = ["pog", "cat", "kek", "sad", "happy", "dance", "blob", "Pepe", "Smile", "fire", "love", "nice", "rip", "W", "L"]
def custom():
    a, b = r.choice(PARTS), r.choice(PARTS)
    return r.choice([a + b, a + "_" + b, a.lower() + b.title(), a + str(r.randint(1, 9))])
names = [custom() for _ in range(1500)]
dump("emoji_queries.json", {"custom": names, "frecent": [{"name": n, "value": r.randint(1, 900)} for n in sorted(set(r.sample(names, 60)))] + [{"name": "joy", "value": 500}],
                            "queries": [":sm", "cat", "joy", "laugh", "pog", "kek_", "heart", "fire", "thumbs up", "dance", "x", "a", "flag", "smile:", "tears_of", "W", "blob cat", "100", "+1", "zzzz"]})

# ---- the login payload (READY) ----
def sid():
    return str(r.randint(10**17, 10**18))
def junk():
    return {"flags": r.getrandbits(20), "nsfw": False, "last_pin_timestamp": "2026-12-30T12:00:00+00:00", "extra": [r.randint(0, 999) for _ in range(8)], "note": sentence()}
def channel(i):
    return {"id": sid(), "kind": r.choice([0, 0, 0, 2, 4, 5, 15]), "name": r.choice(NAMES) + "-" + str(i), "topic": r.choice([None, sentence()]),
            "position": i, "parent_id": r.choice([None, sid()]), "rate_limit_per_user": 0,
            "permission_overwrites": [{"id": sid(), "kind": 0, "allow": perm(), "deny": perm()} for _ in range(r.randint(0, 4))], **junk()}
def role(i):
    return {"id": sid(), "name": r.choice(WORDS).title(), "color": r.getrandbits(24), "position": i, "permissions": perm(),
            "hoist": r.random() < 0.3, "managed": False, "mentionable": r.random() < 0.5, "tags": {}, **junk()}
def guild():
    return {"id": sid(), "name": sentence()[:40], "icon": r.choice([None, "abcdef0123456789"]), "owner_id": sid(), "member_count": r.randint(2, 90000),
            "premium_tier": r.randint(0, 3), "premium_subscription_count": r.randint(0, 30), "features": ["COMMUNITY", "NEWS"],
            "properties": {"name": "x", "verification_level": 1}, "lazy": True, "large": True, "application_command_counts": {"1": 5},
            "channels": [channel(i) for i in range(r.randint(10, 60))], "roles": [role(i) for i in range(r.randint(3, 40))],
            "emojis": [{"id": sid(), "name": custom(), "animated": r.random() < 0.3, "available": True, "managed": False, "require_colons": True, "roles": []} for _ in range(r.randint(0, 40))],
            "stickers": [{"id": sid(), "name": custom(), "tags": "smile", "format_type": 1, "type": 2} for _ in range(r.randint(0, 4))],
            "threads": [], "guild_scheduled_events": [{"id": sid(), "name": "Game night", "status": 1, "recurrence_rule": None, "user_count": 3}] if r.random() < 0.2 else [],
            "stage_instances": [], "joined_at": "2026-12-30T12:00:00+00:00", "soundboard_sounds": [junk() for _ in range(r.randint(0, 5))]}
def person():
    return {**user(), "discriminator": "0", "public_flags": r.getrandbits(8)}
dump("ready.json", {
    "v": 9, "user": person(), "session_id": "abc", "resume_gateway_url": "wss://gateway.example", "users": [person() for _ in range(2000)],
    "guilds": [guild() for _ in range(100)], "private_channels": [{"id": sid(), "type": 1, "recipient_ids": [sid()]} for _ in range(100)],
    "relationships": [{"id": sid(), "type": 1, "nickname": None} for _ in range(300)], "read_state": {"version": 3, "entries": [{"id": sid(), "last_message_id": sid(), "mention_count": 0} for _ in range(3000)]},
    "user_guild_settings": {"entries": [{"guild_id": sid(), "muted": False} for _ in range(100)]}, "merged_members": [[{"user_id": sid(), "roles": [sid(), sid()]}] for _ in range(100)],
    "experiments": [[r.getrandbits(32) for _ in range(20)] for _ in range(1500)], "guild_experiments": [[r.getrandbits(32), [[0, [1, 2, 3]]] * 8] for _ in range(600)],
    "notification_settings": {"flags": 0}, "tutorial": None, "analytics_token": "t" * 80, "geo_ordered_rtc_regions": ["a", "b"] * 20,
})

# ---- for the parity check only: broken code blocks and random searches ----
CODE_ODD = ["\"", "'", "`", "\"\"\"", "\\", "/*", "*/", "//", "#", "--", "--[[", "]]", "#[", "#![", "[", "]", "{", "}", "(", ")", "$", "${", "@", "!", "!=", ":", "=", ";", " ", " ", "\n", "\n", "\t",
            "a", "fn", "let", "class", "def", "function", "SELECT", "true", "null", "x9", "0x1F", "1.5", ".5", "é", "名", "👍", "_", "-", ".", "<", ">", "<!--", "-->", "</", "<?", "+++", "---", "@@", "+", "-", "println!", "'a", "'x'"]
fuzz = out / "fuzz"
fuzz.mkdir(exist_ok=True)
(fuzz / "code.json").write_text(json.dumps([{"lang": r.choice(list(SNIPPETS) + ["", "xml", "nope", "RS "]), "code": "".join(r.choice(CODE_ODD) for _ in range(r.randint(0, 40)))} for _ in range(20000)], ensure_ascii=False))
ALPHA = "abcdefgjlmopstWP_ :+-1é"
(fuzz / "emoji_queries.json").write_text(json.dumps({"custom": names, "frecent": [{"name": "joy", "value": 500}], "queries": ["".join(r.choice(ALPHA) for _ in range(r.randint(0, 6))) for _ in range(500)]}, ensure_ascii=False))
