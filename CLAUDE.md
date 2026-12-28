# Rustless

A native Rust desktop character called Run. macOS first, Windows later.

- Run must feel alive: no fixed loops. Feelings in `mind.rs` choose what he does,
  and poses are worked out in code in `pose.rs`. No sprites or Blender.
- Run always travels to a destination and has fun along the way.
- Flow first: one move leads straight into the next, and he only stops when he is
  tired. `parkour.rs` looks for ways with a lot to do. `--style` decides how many
  tricks he adds. The rope is a rare treat, and only ever fired in mid-air.
- The mind only makes plans. The body in `run.rs` carries them out.
- Keep the code easy to read for people new to Rust. Prefer plain, simple Rust with
  clear names and short comments. Avoid macros, clever generics and `unsafe`.
- Ask before adding a dependency, and say why it is needed.
- Never save, log or send what is on the user's screen, and never commit
  screenshots of a real desktop.
- Before committing, run `cargo fmt`, `cargo clippy` and `cargo test`.
- Run is peak human, not superhuman. The limits for jumps and drops are at the top of
  `world.rs`, in his own units: he is 67 units tall, so a metre is about 38 units.
- `windows.rs` holds the only `unsafe` line, because macOS lists its windows in C. It
  must only ever read places and sizes, never titles or pictures.
- Keep him light: under 1% of a core while he hides, and no more than 60 pictures a
  second while he is out. Build with a few cores (`.cargo/config.toml`).
