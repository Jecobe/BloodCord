#!/usr/bin/env python3
"""Builds all three programs, checks they agree, and prints the timings.

    python3 bench.py          full run
    python3 bench.py --runs 3 quicker
"""
import argparse, os, pathlib, shutil, statistics, subprocess, sys

root = pathlib.Path(__file__).resolve().parent
ap = argparse.ArgumentParser()
ap.add_argument("--runs", type=int, default=11)
runs = ap.parse_args().runs

def sh(cmd, cwd=root, **env):
    subprocess.run(cmd, cwd=cwd, env={**os.environ, **env}, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

blood = shutil.which("blood") or str(pathlib.Path.home() / ".blood/bin/blood")
sh([sys.executable, "tools/gen.py", "data"])
sh(["cargo", "build", "--release", "--target-dir", "target/shipped"], root / "rust")
sh(["cargo", "build", "--release", "--target-dir", "target/matched"], root / "rust",
   RUSTFLAGS="-C target-cpu=x86-64-v3 -C overflow-checks=on")
sh([blood, "build", "--lto", "thin", "-o", "../bloodcord"], root / "blood")

bins = {"Rust (as RustCord ships)": root / "rust/target/shipped/release/rustcord-baseline",
        "Rust (matched)": root / "rust/target/matched/release/rustcord-baseline",
        "Blood": root / "bloodcord"}

# Parity first: identical parser output on every odd message, or no numbers.
dumps = [subprocess.run([b, "dump", "1", "data"], cwd=root, capture_output=True, check=True).stdout for b in bins.values()]
if len(set(dumps)) != 1:
    sys.exit("parser outputs differ")
print(f"parity: {dumps[0].count(bytes([29, 10])):,} messages, identical output\n")

def one(binary, work, rounds):
    """(nanoseconds per round, checksum)"""
    out = subprocess.run([binary, work, str(rounds), "data"], cwd=root, capture_output=True, check=True).stdout
    ns, total = out.split()
    return int(ns) / rounds, total

works = [("markdown", "Parse 10,000 messages", 20), ("permissions", "Permissions of 500 channels", 2000),
         ("search", "16 quick-switcher searches, 3,000 names", 10), ("decode", "Decode 5,000 gateway messages", 30)]
print("| Workload | " + " | ".join(bins) + " |")
print("|---" * (len(bins) + 1) + "|")
for work, title, rounds in works:
    got = {name: [] for name in bins}
    for _ in range(runs):
        for name, binary in bins.items():
            got[name].append(one(binary, work, rounds))
    if len({c for v in got.values() for _, c in v}) != 1:
        sys.exit(f"{work}: checksums differ")
    base = statistics.median(t for t, _ in got["Rust (as RustCord ships)"])
    cells = []
    for name, v in got.items():
        t = statistics.median(t for t, _ in v)
        unit = f"{t / 1e6:.2f} ms" if t >= 1e6 else f"{t / 1e3:.1f} µs"
        cells.append(unit if name == "Rust (as RustCord ships)" else f"{unit} ({t / base:.2f}×)")
    print(f"| {title} | " + " | ".join(cells) + " |")
print("| Program size | " + " | ".join(f"{os.path.getsize(b) / 1024:.0f} KB" for b in bins.values()) + " |")
print("\nTimes are medians; × is time relative to Rust as shipped (below 1 is faster).")
