# Rustless

A native Rust desktop character called Run. macOS first, Windows later.

- Run must feel alive: no fixed loops. Feelings in `mind.rs` choose what he does,
  and poses are worked out in code in `pose.rs`. No sprites or Blender.
- Run always travels to a destination and has fun along the way.
- Plain moves by default. `parkour.rs` picks a special move only when the situation
  asks for it, and `--style` decides how much he shows off.
- The mind only makes plans. The body in `run.rs` carries them out.
- Keep the code easy to read for people new to Rust. Prefer plain, simple Rust with
  clear names and short comments. Avoid macros, clever generics and `unsafe`.
- Ask before adding a dependency, and say why it is needed.
- Never save, log or send what is on the user's screen, and never commit
  screenshots of a real desktop.
- Before committing, run `cargo fmt`, `cargo clippy` and `cargo test`.
- Run is peak human, not superhuman. The limits for jumps and drops are at the top of
  `world.rs`, in his own units: he is 67 units tall, so a metre is about 38 units.
