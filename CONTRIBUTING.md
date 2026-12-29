# Contributing

Thank you for wanting to help. A bug report with clear steps is already a lot.

## Reporting

- [Report a bug](https://github.com/LucasDelcloo/brimsy/issues/new?template=bug.yml) or
  [suggest an idea](https://github.com/LucasDelcloo/brimsy/issues/new?template=idea.yml).
- Search the open and closed issues first.
- A security problem goes [privately](SECURITY.md).
- Please leave out anything personal: your files, your music, your screen.

## Build

You need Windows 10 or 11, [Rust](https://rustup.rs) (stable, MSVC) and the Visual Studio C++ build tools.

```
cargo build -p brimsy --release --locked
```

The program is `target\release\brimsy.exe`.

## Try your change

Use an empty settings folder so your own stays as it is:

```
set STABAR_HOME=C:\temp\brimsy-test
set STABAR_SIMULATE=1
```

`STABAR_SIMULATE=1` accepts made-up events (charger, headphones, music), see `app/src/sim.rs`. A second
Brimsy hands over to the one already running, so quit yours first.

## Before you open a pull request

```
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace --locked
```

- One change per pull request, with no tidying beside it.
- No new dependency without asking in an issue first.
- `core` is logic without Windows calls, with tests; `app` is everything Windows.
- Comments are in Spanish and say why. Interface texts are `t!("español", "English")`. If you do not
  write Spanish, say so in the pull request and we will help.
- If people can see the change, update the page in `docs/` and the one in `docs/es/`. The READMEs stay short.
- Say what you tried on a real window and what you did not.

The rules for motion, settings and weight are in [AGENTS.md](AGENTS.md). They are for people too.

Your contribution is under the [MIT licence](LICENSE).
