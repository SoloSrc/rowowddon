# Rowowddon

A lightweight, open source addon manager for World of Warcraft, written in Rust.

> **Status:** early development. Nothing is usable yet.

## Goals

Rowowddon aims to be the addon manager that stays out of your way:

- **Small CPU footprint**: idle means idle. No background polling while you play.
- **Small memory footprint**: a native app, no bundled browser engine.
- **Small disk footprint**: a single self-contained binary (installed addons excluded).
- **Easy to use**: find your game, pick an addon, click install.

## Planned features

- [ ] Find World of Warcraft installs on any disk
- [ ] Support every flavor separately (Retail, Classic, Classic Era, Anniversary, Forever, PTR, Beta), each with its own addon list
- [ ] Search for addons
- [ ] Install addons
- [ ] Update addons

## Building from source

You need a recent stable [Rust toolchain](https://rustup.rs/).

```sh
git clone https://github.com/SoloSrc/rowowddon.git
cd rowowddon
cargo run            # debug build
cargo build --release
```

Run the checks before opening a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Contributing

Issues and pull requests are welcome. Please open an issue to discuss larger changes first.

## License

Rowowddon is released under the [MIT License](LICENSE).

World of Warcraft is a trademark of Blizzard Entertainment, Inc. This project is not affiliated with or endorsed by Blizzard Entertainment.
