# Rustless

**He's late. We don't know what for.**

![Run running, climbing, swinging and flipping from flag to flag across a made-up screen](media/run.gif)

This is Run. He has a scarf, no job and somewhere to be. Specifically, wherever that
little flag is. When he reaches it, he sometimes throws himself a tiny party. Then the
flag moves, and off he goes again. He has not noticed the pattern. Please don't tell him.

Run lives on top of your desktop and uses whatever he finds there. The bottom of the
screen and the Dock are ground. The top and bottom edges of a window are bars to run on
and hang from, and its sides are poles to climb up and slide down. The inside is a room.
What is hidden behind another window doesn't exist, as far as he is concerned.

The course in the picture is made up. Every hero needs a training montage.

## Things Run can do

- Sprint across your screen as if it owed him money
- Throw in a cartwheel, a handspring or a flip when he thinks nobody is watching
  (he thinks you're watching)
- Roll out of a big fall, or lower himself off a ledge by his fingertips when
  his knees file a complaint
- Climb the side of your screen, for lack of a door
- Hang from one box, look over his shoulder, and leap to the one behind him
- Fire a grappling hook and swing across a gap, or climb up the rope, but only on
  special occasions
- Crawl through a low gap with what little dignity he has left
- Run out of breath, sit down, and occasionally take a nap
- Check the time, laugh at his own luck, and now and then wave at you

He is as good as a human can be, and not one bit better. He weighs every drop before
he takes it, and his ankles are grateful. He is restless, not tireless. We've all
been there.

## Things Run can't do

- **Follow a script.** He gets restless, tired and out of breath, and he makes his own
  plans. How he runs, waves and yawns he learned from recordings of real people. The
  climbing, jumping and flipping he works out on the spot. We don't know what he'll
  do next either.
- **Snoop.** He never looks at your screen, takes screenshots or goes online. He knows how
  long ago you last touched the mouse or keyboard, but not what you did with them. He
  asks where your windows and the Dock are and how big they are, and that's all. What's inside is your
  business.
- **Get in your way.** Clicks go straight through him. He doesn't take it personally.

## Let him out

Install [Rust](https://rustup.rs), then run this in the project folder:

```bash
cargo run
```

Run likes to show off a little. How much is up to you: the style dial goes from 0.0
(parkour: get there) to 1.0 (free running: get there *beautifully*). He starts at 0.5,
because of course he does.

```bash
cargo run -- --style 1.0
```

Then take your hands off the mouse and the keyboard. Run only comes out when he thinks
you have left, and one touch makes him vanish. For now he waits 3 seconds. Click the
little runner in the top bar to make him more patient, or to send him home.

Want to film him? Choose "Always, even while you work" in the same menu. He stays out,
and your clicks go straight through him.

Want to see the course from the picture? Send him to practice:

```bash
cargo run -- --practice
```

He lives on macOS. A holiday home on Windows is planned.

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
| `src/scarf.rs` | The scarf. It has its own file. It earned it |
| `src/recorded.rs` | How real people run, wave and yawn, from the files in `src/moves` |
| `src/windows.rs` | Asks where your windows and the Dock are, and nothing else |
| `src/desktop.rs` | Turns windows into things to climb |
| `src/draw.rs` | Paints everything |
| `src/topbar.rs` | The little runner in the top bar, and his menu |

New here? Start with `src/main.rs`, then read `src/mind.rs`.

## Coming up

None of this works yet, but Run has been told, and he is stretching.

- Climbing on what is inside your windows, not only on their edges
- Vaults and wall runs
- Things to collect, and things to fight

## Thank you

To the real people who ran, waved and yawned for Run, and to Carnegie Mellon University
for sharing it:

> The data used in this project was obtained from mocap.cs.cmu.edu. The database was
> created with funding from NSF EIA-0196217.

*The screen in the GIF is made up. What Run does on it is not.*
