# BloodCord

The CPU-heavy core of [RustCord](https://github.com/VRonGitHub/RustCord), a native Discord client, ported from Rust to [Blood](https://github.com/anomalyco/blood) to see how much faster it gets.

**BloodCord is not a Discord client yet.** It has no login, network or window. It is four pieces of logic and a benchmark. It is not affiliated with Discord or RustCord.

## Results

| Workload | Rust (as RustCord ships) | Rust (matched) | Blood |
|---|---|---|---|
| Parse 10,000 messages | 17.16 ms | 18.36 ms | 17.37 ms (same speed) |
| Permissions of 500 channels | 238 µs | 189 µs | 412 µs (**1.7× slower**) |
| 16 quick-switcher searches, 3,000 names | 6.16 ms | 6.23 ms | 5.40 ms (**1.14× faster**) |
| Decode 5,000 gateway messages | 3.75 ms | 3.68 ms | 1.78 ms (**2.1× faster**) |
| Program size | 608 KB | 617 KB | 428 KB |

Blood is not faster across the board: it wins clearly at JSON decoding, narrowly at search, ties at parsing and loses at permissions.

Measured on AMD Ryzen 7 7800X3D 8-Core Processor, Linux, Rust 1.99.0 and Blood 0.0.28, against RustCord at commit `3934857`. Each number is the median of 11 alternating runs.

- **As RustCord ships:** `--release`, thin LTO, baseline x86-64, no overflow checks.
- **Matched:** the same, plus `target-cpu=x86-64-v3` and overflow checks, which is what Blood does by default.
- **Permissions:** a profile shows 68% of Blood's time inside its standard `Vec.contains`, a plain loop where Rust's is optimised. The port keeps the standard call rather than tuning one side.

## Is it the same code?

| Blood | From RustCord |
|---|---|
| `blood/markdown.blood` | `apps/rustcord/src/markdown.rs` (parser) |
| `blood/emoji.blood` | `emoji_len` in `crates/vendor/epaint/src/emoji.rs` |
| `blood/perms.blood` | `base_perms`, `overwritten_perms` in `store.rs` |
| `blood/search.blood` | scoring in `ui/switcher.rs` and `ui/slash.rs` |
| `blood/gateway.blood` | a subset of the message fields, decoded on both sides |

- The Rust parser is RustCord's file, with one import changed. The permission and search functions are cut out of its app types, without the lurker and role-preview cases.
- Before timing, `bench.py` runs both parsers on 120,000 messages, most of them deliberately malformed. The output has to be byte for byte identical, and every workload's checksum has to match.
- The data is generated from a fixed seed. No real Discord data is used.

These are benchmarks of four hot paths. A chat client spends most of its time waiting for the network and drawing, so they say little about how fast a whole client would feel.

## Run it

Needs Blood, Clang 16+, Rust and Python 3.

```sh
python3 bench.py          # build, check parity, time
cd blood && blood test    # the Blood unit tests
```

## Not ported yet

The rest of RustCord may follow: the gateway connection, the data model and store, the HTTP API, the interface, and voice and video. One known gap for the gateway: Discord compresses it as a zlib stream, and Blood 0.0.28's standard library has no streaming zlib decompression. Blood is also pre-alpha, and its TLS is unaudited.

## License

[PolyForm Noncommercial 1.0.0](LICENSE), as RustCord: noncommercial use only.

> Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)

The emoji code comes from RustCord's vendored copy of epaint, which is MIT OR Apache-2.0 ([MIT text](LICENSE-MIT-epaint)).
