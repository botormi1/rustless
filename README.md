# Rustless

Run is a small, restless character who treats your screen as an obstacle course.
Nothing he does is a recorded animation or a fixed loop. He gets curious, bored and
tired, decides what to do about it, and his body works out how to move.

Run lives in a see-through layer above your windows, and your clicks pass straight
through him. For now he runs on made-up platforms. Next, your real windows become
his obstacle course.

## Try it

Install [Rust](https://rustup.rs), then run this in the project folder:

```bash
cargo run
```

To send him home, press Ctrl+C in the same terminal.

## How it fits together

| File | What it does |
| --- | --- |
| `src/main.rs` | Opens the window and keeps time |
| `src/world.rs` | The platforms, and which jumps are possible |
| `src/mind.rs` | His feelings, and the plans he makes |
| `src/run.rs` | His body, carrying out those plans |
| `src/pose.rs` | How his body looks at each moment |
| `src/scarf.rs` | The scarf that trails behind him |
| `src/draw.rs` | Paints everything |

Start with `src/main.rs`, then read `src/mind.rs`.

## Next

- Climbing, a grappling hook and swinging
- Standing on the edges of real windows
- Appearing when the computer is idle, and vanishing when someone returns
- Windows support

If Run ever looks at the real screen, it will only be to find edges to stand on.
What is on your screen must never be saved or sent anywhere.
