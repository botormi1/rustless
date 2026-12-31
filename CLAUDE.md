# Rustless

A native Rust desktop character called Run. macOS first, Windows later.

- Run must feel alive: no fixed loops. Feelings choose what he does,
  and poses are worked out in code in `pose.rs`. No sprites or Blender.
- Run always travels to a destination and has fun along the way.
- Every gesture has a cause you can see. Stillness is part of the joke. `Step::Act` needs a
  `Reason`, so a gesture without one can't be written.
- Something happens to him, that causes a feeling, and the feeling changes how he moves.
  Events and mistakes are in `story.rs`, feelings in `feelings.rs`. A mistake has a cause
  you can see coming, and he is never hurt.
- What holds him stays put: hands on the edge, feet on the ground. `run.rs` tests this.
- `parkour.rs` looks for ways with a lot to do. `--style` decides how much he thinks of
  himself, and so how many tricks he adds. The rope is the last resort: when he has failed
  twice, or for places that nothing else can reach.
- `--diary` prints what happens to him and why. It is about him, never about the screen.
- On a real screen nothing is made up. The rules are in the README: ground, bars, poles,
  rooms, and hidden edges don't exist.
- The mind only makes plans. The body in `run.rs` carries them out.
- Keep the code easy to read for people new to Rust. Prefer plain, simple Rust with
  clear names and short comments. Avoid macros, clever generics and `unsafe`.
- Ask before adding a dependency, and say why it is needed.
- Never save, log or send what is on the user's screen, and never commit
  screenshots of a real desktop.
- `eyes.rs` is the only file that may get a picture of the screen. The picture and the map
  stay private in there, and only places of ledges leave it. Test it with made-up
  pictures, not with somebody's real screen.
- Before committing, run `cargo fmt`, `cargo clippy` and `cargo test`.
- Run is peak human, not superhuman. The limits for jumps and drops are at the top of
  `world.rs`, in his own units: he is 67 units tall, so a metre is about 38 units.
- `windows.rs` holds the only `unsafe` line, because macOS lists its windows in C. It
  must only ever read places and sizes, never titles or pictures. It counts the icons in
  the Dock, and the names of those apps never leave the counting.
- All of Run and the flag stay in sight: never below the floor, in the Dock or in the top
  bar. `desktop.rs` tests this for every moment on many screens.
- Keep him light: under 1% of a core while he hides, and no more than 60 pictures a
  second while he is out. Build with a few cores (`.cargo/config.toml`).
