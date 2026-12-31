# Rustless

**He's late. We don't know what for.**

![Run running, climbing, swinging and flipping from flag to flag across a made-up screen](media/run.gif)

This is Run. He has a scarf, no job and somewhere to be. Specifically, wherever that
little flag is. When he reaches it, he sometimes throws himself a tiny party. Then the
flag moves, and off he goes again. He has not noticed the pattern. Please don't tell him.

Run lives on top of your desktop and uses whatever he finds there. The bottom of the
screen and the Dock are ground, and the top bar makes fine monkey bars. The top and bottom edges of a window are bars to run on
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
- Swing hand over hand along the top bar, right under your clock
- Hang from one box, look over his shoulder, and leap to the one behind him
- Fire a grappling hook and swing across a gap, or climb up the rope, but only on
  special occasions
- Crawl through a low gap with what little dignity he has left
- Run out of breath, sit down, and occasionally take a nap
- Hang from a window by one hand, just to show you that he can. Now and then he can't
- Fall on his bottom, look whether you saw it, and act as if he had planned to lie there
- Try again, with both hands this time, and cheer as if it was the first idea

He is as good as a human can be, and not one bit better. He weighs every drop before
he takes it, and his ankles are grateful. He is restless, not tireless. We've all
been there.

## Things Run can't do

- **Follow a script.** He gets restless, tired and out of breath, and he makes his own
  plans. How he runs, waits and yawns he learned from recordings of real people. The
  climbing, jumping, flipping and falling he works out on the spot. We don't know what he'll
  do next either.
- **Snoop.** What you read or watch is none of his business. See
  [what he sees](#what-he-sees).
- **Get in your way.** Clicks go straight through him. He doesn't take it personally.

## What he sees

Out of the box, Run only knows how long ago you last touched the mouse or keyboard, and
where your windows and the Dock are. macOS doesn't tell how wide the Dock is, so he counts
its icons: the apps you keep there and the ones that are open. That is all he needs to run
along the edges.

The first time you start him as a Mac app, he asks whether he may climb inside your apps
too, on their buttons, boxes and text. You can change your mind in his menu. If you say
no, he carries on with the edges. If you say yes, he gets eyes, and macOS asks you whether
he may record the screen. Then this happens each time he looks:

1. macOS hands him one picture of your windows and desktop icons, in memory.
2. He turns it into a rough map. For each patch of 12 by 4 points it says "something" or
   "nothing". Normal text is too small to survive that. Very large headings could still be
   made out in the map, which is one more reason why it is never saved or sent.
3. He also looks for long straight lines, even faint ones: the edges of boxes, buttons
   and panels. Only lines of 60 points or more count, and letters don't have those.
4. The picture is thrown away, and then the map. He keeps the places of the ledges and
   poles he found, until he looks again.

He looks when he comes out, when a window moves, and at most every 15 seconds while you
work next to him. He never saves a picture, never shows it and never sends it. His code
doesn't go online at all.

You don't have to take our word for it. All of this is in one short file,
[`src/eyes.rs`](src/eyes.rs). Its tests check that different words look the same to him,
and that no other file takes pictures.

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

Wondering why he just did that? With `--diary` he tells you, one line at a time. It is all
about him, and never about what is on your screen.

```bash
cargo run -- --diary
```

Then take your hands off the mouse and the keyboard. Run only comes out when he thinks
you have left, and one touch makes him vanish. For now he waits 3 seconds. Click the
little runner in the top bar to make him more patient, or to quit.

There is only ever one Run. If you start him again, the new one takes over from the old
one.

Want to film him? Choose "Always, even while you work" in the same menu. He stays out,
and your clicks go straight through him.

Want him to climb inside your apps? Build him as a Mac app of his own first, so that the
permission belongs to him alone and not to your whole Terminal:

```bash
./make-app.sh
```

Then double-click `Rustless.app` in the `target` folder and say yes when he asks. The
first line of his menu, "Climb inside your apps", shows whether he may. He doesn't need
the Terminal any more after that, and you can drag him to wherever you keep your apps.

macOS sees every new build as a new app, so it will ask you again after an update. If you
build him often, create a code signing certificate called "Rustless local signing" in
Keychain Access. `make-app.sh` uses it when it is there, and macOS then recognises him.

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
| `src/mind.rs` | What he wants, what he remembers, and what he does next |
| `src/feelings.rs` | Pride, shame and four other reasons to do something silly |
| `src/story.rs` | Everything that goes wrong, and how he takes it |
| `src/route.rs` | The way to somewhere, and his questionable plans for it |
| `src/parkour.rs` | His judgement: which move, which landing, and whether to show off |
| `src/rope.rs` | The hook, the rope, and just enough physics to swing |
| `src/run.rs` | His body, doing its best to carry out those plans |
| `src/pose.rs` | Where his knees go |
| `src/acting.rs` | Big poses for big moments |
| `src/scarf.rs` | The scarf. It has its own file. It earned it |
| `src/recorded.rs` | How real people run, wait and yawn, from the files in `src/moves` |
| `src/windows.rs` | Asks where your windows are, and how big the Dock is |
| `src/eyes.rs` | Takes a look at the screen, and forgets the picture at once |
| `src/desktop.rs` | Turns windows into things to climb |
| `src/draw.rs` | Paints everything |
| `src/start.rs` | Makes sure there is only one Run, and remembers what you chose |
| `src/topbar.rs` | The little runner in the top bar, and his menu |
| `src/glitches.rs` | Tests that watch him for hours, looking for floating hands and sliding feet |

New here? Start with `src/main.rs`, then read `src/mind.rs`.

## Coming up

None of this works yet, but Run has been told, and he is stretching.

- Vaults and wall runs
- Things to collect, and things to fight

## Thank you

To the real people who ran, waited and yawned for Run, and to Carnegie Mellon University
for sharing it:

> The data used in this project was obtained from mocap.cs.cmu.edu. The database was
> created with funding from NSF EIA-0196217.

The recordings in `src/moves` follow Carnegie Mellon's terms. Everything else is under the
[MIT License](LICENSE).

*The screen in the GIF is made up. What Run does on it is not.*
