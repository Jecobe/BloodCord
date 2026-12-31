An early build: a chat window written in Blood with a small Rust guard.

**New in v0.1.1**

- Closing the window during a reconnect no longer hangs.
- Text that could not be sent, or is over 2,000 characters, stays in the box.
- The open channel reloads after a reconnect.
- A login Discord refuses is dropped instead of being used again.

**Warning:** Discord forbids unofficial clients and can permanently ban the account. Use a spare.

- **Linux** (`.tar.gz`): unpack and run `./bloodcord-guard` for the offline demo.
- **Windows** (`.zip`): unpack and run `Demo.cmd`. Compiled by CI but never tried by a person, and not code-signed.

Both need a CPU with AVX2.

**User accounts do not work at the moment:** Discord refused all three logins tried (on Linux). A bot token should work but has never been tried.
