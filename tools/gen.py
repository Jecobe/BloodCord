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
