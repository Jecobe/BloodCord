# BloodCord

The CPU-heavy core of [RustCord](https://github.com/VRonGitHub/RustCord), a native Discord client, ported from Rust to [Blood](https://github.com/anomalyco/blood) to see how much faster it gets.

**BloodCord is not a Discord client yet.** It has no login, network or window. It is eight pieces of logic and a benchmark. It is not affiliated with Discord or RustCord.

## Results

| Workload | Rust (as RustCord ships) | Rust (matched) | Blood | Blood vs shipped |
|---|---|---|---|---|
| Decode 5,000 gateway messages | 4.51 ms | 4.46 ms | 2.13 ms | **2.1× faster** |
| Filter a 4 MB login payload | 8.09 ms | 7.93 ms | 4.08 ms | **2.0× faster** |
| Read 100 servers' channels and roles | 5.00 ms | 4.90 ms | 2.60 ms | **1.9× faster** |
| 20 emoji autocomplete searches | 18.56 ms | 19.08 ms | 11.55 ms | **1.6× faster** |
| 16 quick-switcher searches, 3,000 names | 7.67 ms | 7.43 ms | 6.38 ms | **1.2× faster** |
| Highlight 4,000 code blocks | 8.14 ms | 7.86 ms | 6.99 ms | **1.16× faster** |
| Parse 10,000 messages' formatting | 21.58 ms | 21.62 ms | 21.86 ms | same speed |
| Permissions of 500 channels | 329 µs | 243 µs | 495 µs | **1.5× slower** |

Measured on an AMD Ryzen 7 7800X3D under Linux, with Rust 1.99.0 and Blood 0.0.28, against RustCord at commit `3934857`. Each number is the median of 11 alternating runs. This is a desktop PC with other programs open: absolute times moved by up to about 40% between sessions, while the ratios moved less.

- **As RustCord ships:** `--release`, thin LTO, baseline x86-64, no overflow checks.
- **Matched:** the same, plus `target-cpu=x86-64-v3` and overflow checks, which is what Blood does by default.
- **Permissions:** a profile shows most of Blood's time inside its standard `Vec.contains`, a plain loop where Rust's is optimised. The port keeps the standard call rather than tuning one side.
- **Login payload:** the first port used Blood's `std.json.Cursor`, which rescans nested values, and was 1.14× *slower* than Rust. `std.json.Pull` reads the input once, like the serde code it replaces. If you write Blood, use `Pull` for this.

## Is it the same code?

| Blood | From RustCord |
|---|---|
| `blood/markdown.blood`, `emoji.blood` | `markdown.rs` (parser) and `emoji_len` |
| `blood/perms.blood` | `base_perms`, `overwritten_perms` in `store.rs` |
| `blood/search.blood` | scoring in `ui/switcher.rs` and `ui/slash.rs` |
| `blood/emoji_search.blood` | `Search`, `whole_word`, `search_terms` in `emoji.rs` |
| `blood/highlight.blood` | the tokenizer in `highlight.rs` (timed without its cache) |
| `blood/ready.blood` | `ready_lite` in `crates/discord/src/gateway.rs` |
| `blood/ready.blood`, `gateway.blood` (types) | a subset of the fields in `model.rs`, declared the same on both sides |

- On the Rust side, `markdown.rs`, `highlight.rs`, `ready_lite.rs`, `emoji_search.rs` and `emoji_data.rs` are RustCord's code; at most an import changed or a timing hook added. Permissions and switcher scoring are cut out of its app types, without the lurker and role-preview cases.
- Before timing, `bench.py` requires all three programs to print byte for byte the same output for every workload, including 120,000 mostly malformed messages, 20,000 broken code blocks and 500 random emoji searches.
- The data is generated from a fixed seed. No real Discord data is used. The Blood side reads RustCord's emoji table from a file the Rust program writes; loading is not timed.

These are benchmarks of hot paths. A chat client spends most of its time waiting for the network and drawing, so they say little about how fast a whole client would feel.

## Run it

Needs Blood, Clang 16+, Rust and Python 3.

```sh
python3 bench.py          # build, check parity, time
cd blood && blood test    # the Blood unit tests
```

## Not ported yet

The rest of RustCord may follow: the gateway connection, the full data model and store, the HTTP API, the interface, and voice and video. One known gap for the gateway: Discord compresses it as a zlib stream, and Blood 0.0.28's standard library has no streaming zlib decompression. Blood is also pre-alpha, and its TLS is unaudited.

## License

[PolyForm Noncommercial 1.0.0](LICENSE), as RustCord: noncommercial use only.

> Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)

The emoji code comes from RustCord's vendored copy of epaint, which is MIT OR Apache-2.0 ([MIT text](LICENSE-MIT-epaint)).

The emoji table (`rust/src/emoji_data.rs`) is generated from [emojibase](https://github.com/milesj/emojibase) ([MIT](LICENSE-MIT-emojibase)).
