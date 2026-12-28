# Rustless

**Your windows were never just windows. They were always parkour.**

![Run climbing, leaping, swinging and crawling across a made-up screen](media/run.gif)

This is Run. He has a red scarf, no job and somewhere to be. Specifically, wherever
that little flag is. When he gets there he throws a tiny party, and then the flag
moves. He has not noticed the pattern. Please don't tell him.

## Things Run can do

- Sprint across your spreadsheet as if it owed him money
- Jump, and flip when he thinks nobody is watching (he thinks you're watching)
- Roll out of a big fall, land carefully on a small target, or lower himself off a
  ledge by his fingertips when his legs have had enough
- Climb the side of your screen, for lack of a door
- Hang from one paragraph, look over his shoulder, and leap to the one behind him
- Fire a grappling hook and swing, because walking is for cursors
- Crawl between two menu items with what little dignity he has left
- Pull himself up onto a paragraph
- Stare into the abyss between two windows
- Get completely exhausted, sit with his legs over the edge and take a nap

He is as good as a human can be, and not one bit better. He weighs every drop, and
his knees thank him for it. He is restless, not tireless. We've all been there.

## Things Run can't do

- **Loop.** Nothing here is a recorded animation. He gets restless, tired and out
  of breath, makes his own plans, and his body works out how to move. We don't know
  what he'll do next either.
- **Snoop.** He doesn't look at your screen. The boxes he climbs are a made-up busy
  screen for now. When he meets your real windows, he only needs to know where their edges are.
  What's inside is your business, and he is far too busy anyway.
- **Get in your way.** Clicks go straight through him. He doesn't mind.

## Let him out

Install [Rust](https://rustup.rs), then run this in the project folder:

```bash
cargo run
```

He is mostly efficient. If you prefer him artistic, turn the dial from 0.0 (parkour:
get there) to 1.0 (free running: get there *beautifully*):

```bash
cargo run -- --style 1.0
```

To send him home, press Ctrl+C in the same terminal. He'll be fine.

He lives on macOS. A Windows holiday home is planned.

## What's inside his head (and the rest of him)

| File | What it does |
| --- | --- |
| `src/main.rs` | Opens a see-through layer over the desktop and keeps time |
| `src/world.rs` | The boxes, and every way to get from one to another |
| `src/mind.rs` | His feelings, his destination and his questionable plans |
| `src/parkour.rs` | His judgement: which move, which landing, and whether to show off |
| `src/rope.rs` | The hook, the rope, and just enough physics to swing |
| `src/run.rs` | His body, doing its best to carry out those plans |
| `src/pose.rs` | Where his knees go |
| `src/scarf.rs` | The scarf. It gets its own file. It earned it |
| `src/draw.rs` | Paints everything |

Start with `src/main.rs`, then read `src/mind.rs`.

## Coming up

- Real windows to climb on
- Vaults and wall runs
- Things to collect, and things to fight
- Appearing when you leave your desk, and acting innocent when you return

*The screen in the GIF is made up. Run's moves are not.*
