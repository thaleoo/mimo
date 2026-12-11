# mimo

A little creature that lives in your terminal. It has no mouth and no
purpose: just a pair of eyes that blink, look around, react to you, get
bored, entertain themselves and eventually fall asleep.

```sh
cargo run --release
```

Best in a terminal with truecolor (it falls back to 256 colors when
`COLORTERM` doesn't say `truecolor`), mouse support, and at least 24×8 cells.

## Rooms

- **Home** (`1`): MIMO itself. Pet it, make it look around, poke it.
- **Screensavers** (`2`): fireflies, aquarium, night sky, rain, snow,
  voyage (planets, galaxies, a black hole…), dvd.
  Calm things MIMO also starts on its own when you leave it alone (at night
  it prefers the sky).
- **Settings** (`4`): sound on or off, volume, which sounds play (MIMO's
  voice, clicks, game sounds), lo-fi music, and the language (English or
  Spanish; the first time it follows your system's `$LANG`). Saved in
  `~/.config/mimo/settings`.
- **Games** (`3`): follow the eyes, shell game, whack-a-critter (whack
  the critters, never MIMO when it hides in a hole), runner, breakout,
  catch, eye pong. Pick one, or let MIMO pick.

## Keys

| where        | key          | what it does                              |
| ------------ | ------------ | ----------------------------------------- |
| anywhere     | `1` `2` `3`  | home, screensavers, games                 |
|              | `4`          | settings                                  |
|              | `5`          | info: computer and weather                |
|              | `:`          | command bar                               |
|              | `esc`        | one step back                             |
|              | `q`          | quit                                      |
| home         | `space`      | pet MIMO                                  |
|              | `← → ↑ ↓`    | make it look somewhere (also `h j k l`)   |
|              | `e`          | cycle through its expressions             |
| a hall       | `← →` `enter`| choose and start                          |
|              | `m`          | let MIMO pick                             |
| screensavers | `← →`        | previous / next screensaver               |
| aquarium     | `space`      | drop a snack                              |

Each game shows its own keys at the bottom.

## Mouse

At home MIMO follows the pointer when it gets close, shuts an eye and
complains when you click on it, giggles when you rub its eyes, and gets
dizzy if you drag it around and let go. Scrolling over it is a little rub.
Hovering over a sleeping MIMO makes it stir; a click wakes it up. In halls,
click a card; in Pong your paddle follows the pointer; in the aquarium a
click drops a snack where you click.

MIMO also notices when you come back to its terminal window after a while.

## Talking

`:say hello there` (or `:di hola, soy mimo`) and MIMO says it out loud in
a robot voice, like an old speech chip, and its eyes bob on each
syllable. There are no recordings and no model: letters become sounds by
simple rules (Spanish is spelled as it sounds, English gets a fair guess),
and each sound is a buzz shaped by three resonances, a hiss or a pop. A
sentence takes a few milliseconds to make. It speaks in the language set
in the settings, and only with sound and its voice on.

To hear a sample without opening MIMO:
`cargo test speech_sample -- --ignored --nocapture` writes a `.wav`.

## Info

`5` (or `:info`) opens a room with tabs (←→, tab or a click). MIMO sits
beside a framed panel (above it in a narrow terminal) and gives its own
take on each. Space does the tab's thing.

- **Focus** (first tab), notomate-style: time comes from what you say
  you are doing, never from a countdown. Three states: **focus**, a
  **rest** you chose (space toggles them) and an **interruption** (`a`,
  or `:away` / `:fuera`), when the world pulls you out. `e` ends the
  session, `c` then 1–5 notes your energy (`:energy 4`). The panel shows
  the state and since when, today's effective time in big digits, the day
  as a strip coloured by state, the rests and interruptions, and your
  energy. MIMO keeps you company in each state.
- **Today:** your focus time against the goal, what you're on, time by
  label and the week as a little bar chart. Space starts or pauses focus.
- **Repo** (`:repo`, `:git`): the git repository you opened MIMO in:
  branch, ahead/behind its upstream, staged, modified and new files,
  uncommitted lines, the last commit, and your commits this week. Read
  locally with `git` (nothing is fetched), every 20 s while the tab is
  open; space looks again.
- **Computer:** system, uptime, CPU, memory, disk, battery and
  temperature, read locally from `/proc` and `/sys` (Linux). MIMO reacts
  anywhere when you plug in the charger or the battery runs low.
- **Network** (`:network`, `:red`): only when you press space, it times a
  TCP connection to Cloudflare, Google and Quad9 (best of three), a DNS
  lookup, and a 10 MB download from speed.cloudflare.com.
- **Weather:** `:city Bogotá` (or `:ciudad …`) and MIMO shows the weather
  now and for three days, sunrise and sunset, from
  [Open-Meteo](https://open-meteo.com) (free, no account). Only the city's
  name is sent, at most every 30 minutes, and only once you set one;
  `:city off` stops it, space asks again. MIMO dresses for it. The moon's
  phase is worked out locally, city or not.
- **Breathe** (`:breathe`, `:respira`): a one-minute break. MIMO's eyes
  swell as you breathe in (4 s), hold (4 s) and ease out (6 s), four
  times, then it suggests something small for the body.

## Focus

You decide how much effective time you want today and when to pause;
MIMO keeps count. Nothing is detected automatically and nothing nags.

- `f` at home (or `:focus [label]`, `:enfoque [etiqueta]`, `:sigue`)
  starts a block; `f` again or `:pause` pauses it. Quitting pauses too.
- `:goal 4h` (also `90m`, `1h30`) sets today's goal; `:goal off` clears it.
  The header shows `▸ 1h 05m / 4h` while focusing, `‖` while paused.
- `:today` shows the day by label; `:week` a little bar per day.
- While you focus MIMO stays with you: it doesn't doze off or wander to
  a screensaver. After 50 minutes in one block it invites you, once, to
  take a break (or play something); reaching the goal is a small party.
- Back after more than two hours without touching it, MIMO asks whether
  you were still at it: `:yes` counts it all, `:no` takes the time away
  out.

Each day is a text file in `~/.local/share/mimo/focus/` (`start end
label` per line, plus the goal), easy to read or delete.

## Wardrobe

MIMO dresses for the occasion: an astronaut helmet on its voyage, a
diving helmet in the aquarium, a woolly hat and scarf in the snow and on
cold nights, a rain hat in the rain, a nightcap when it sleeps, and
headphones when the music is on. At home it sometimes shows up in
something of its own (party hats, top hats, crowns, caps, bows, scarves,
a coat, glasses or a monocle), and changes now and then while you're
away. `:dress` / `:vestir` picks a new outfit, `:undress` takes it off.

## Command bar

Press `:` anywhere and a line opens at the bottom. Type and press enter:

- `home`, `games`, `screensavers`, `settings`
- `pong`, `play fish`, `voyage`… any activity by name; `play` or `random`
  for a surprise
- `music`, `music off`, `next`, `volume 7`, `mute`, `unmute`
- `sleep`, `wake`, `pet`, `hello`, `love`, `help`, `quit`

Commands work in Spanish too (`juegos`, `jugar pecera`, `música no`,
`volumen 4`…). `tab` (or `→`) completes, `↑`/`↓` bring back earlier lines, `esc` closes it,
and an empty bar slips away by itself after a few seconds. MIMO watches
the cursor while you type: curious while it could become something, puzzled
when it can't, happy when you write its name. Games wait while you type.

## Sound

Everything MIMO hears and says is synthesized on the fly (no audio files,
no network): little chirps for what it says, a purr when you pet it, a yawn
and soft snores, clicks in the halls, and effects in each game. It plays on
your default output device; without one, MIMO is simply quiet.

Turn on **lo-fi music** in the settings for endless, made-up-as-it-goes
background music: jazzy chords on an electric piano, a soft bass, swung
drums, a few melody notes and the crackle of an old record. It moves to a
new progression and key every few minutes, and MIMO nods along at home.

There are seven tracks, each with its own mood (*late bus*, *rainy window*,
*sunday pancakes*, *night shift*, *paper planes*, *cassette dreams*, *tea and
moss*): different tempo, piano, drums and ambience, some with rain on the
window. They take turns in shuffled order, a few minutes each; the name
shows in the header when one starts, and `n` in the settings skips ahead.

## How it's built

- `mimo/`: the creature. `Mimo` is the body (springs for eye shapes, gaze,
  blinks, sleep, glow); `personality.rs` is the mind (moods, glances,
  reactions, idle progression, wishes, day and night).
- `home.rs`, `menu.rs`: the rooms. `activities/`: one small module per
  screensaver or game, each in its hall.
- `ui/`: a half-block pixel canvas (`▀▄█`, two square-ish pixels per cell),
  the eye rasterizer, the hall cards and the layout.
- `sound/`: a tiny synthesizer (`synth.rs`), the sound catalog (`sfx.rs`)
  and the mixer that runs on the audio thread (`engine.rs`).
- `events.rs` + `main.rs`: a non-blocking ~30 fps loop with mouse and focus.

```sh
cargo test                                   # unit tests
cargo test preview -- --ignored --nocapture  # print every expression as text
```

Ideas and direction: [`docs/roadmap.md`](docs/roadmap.md).
