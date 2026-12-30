An early build: a chat window written in Blood with a small Rust guard.

**Warning:** Discord forbids unofficial clients and can permanently ban the account. Use a spare.

- **Linux** (`.tar.gz`): unpack and run `./bloodcord-guard` for the offline demo, or `./bloodcord-guard --user`.
- **Windows** (`.zip`): unpack and run `Demo.cmd` or `Account.cmd`. Compiled by CI but never tried by a person, and not code-signed.

Both need a CPU with AVX2. The one user login tried so far (on Linux) ended with Discord refusing the token, cause unknown.
