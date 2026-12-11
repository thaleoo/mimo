# mimo

A small creature for your terminal. It's just two eyes, and it keeps me
company while I work.

![mimo at home](assets/home.gif)

It blinks, looks around, follows the mouse, gets bored when you ignore it
and falls asleep after a while. You can pet it with the space bar. If you
poke it, it complains.

Over time it picked up a few useful habits too: it plays lo-fi music that
it makes up as it goes, keeps track of how long you've actually been
focused, and every now and then suggests a break, a game or a minute of
breathing. It speaks English and Spanish.

## Install

Linux, macOS and Windows. Whichever way you pick, the command is `mimo`.

```sh
# Linux and macOS
curl -LsSf https://github.com/thaleoo/mimo/releases/latest/download/mimo-pet-installer.sh | sh

# Windows (PowerShell)
powershell -c "irm https://github.com/thaleoo/mimo/releases/latest/download/mimo-pet-installer.ps1 | iex"

# Homebrew
brew install thaleoo/tap/mimo-pet

# Arch
yay -S mimo-pet-bin

# Rust: a prebuilt binary, or build it yourself
cargo binstall mimo-pet
cargo install mimo-pet
```

Or grab the archive for your system from the
[releases](https://github.com/thaleoo/mimo/releases). The package is
called `mimo-pet` because `mimo` was taken.

Building it yourself needs Rust 1.88 or newer, and on Linux the ALSA
headers for the sound:

```sh
sudo apt install libasound2-dev     # Debian, Ubuntu
sudo dnf install alsa-lib-devel     # Fedora
sudo pacman -S alsa-lib             # Arch
```

If you don't want to deal with that (or want a silent mimo), skip the
sound entirely:

```sh
cargo install mimo-pet --no-default-features
```

It looks best in a terminal with truecolor and mouse support, at least
24×8 cells. Kitty, foot, WezTerm, Ghostty and Alacritty also tell mimo when
you let go of a key, which makes the games feel better.

## Getting around

The number keys switch rooms: `1` home, `2` screensavers, `3` games,
`4` settings, `5` info. `esc` goes back, `q` quits.

Press `:` and a command bar opens at the bottom. mimo watches you type
and gets curious when it recognizes something.

![the command bar](assets/commands.gif)

Some things you can type: `games`, `play pong`, `aquarium`, `music`,
`next`, `volume 4`, `focus thesis`, `pause`, `goal 4h`, `weather`,
`city Lisbon`, `say hello`, `sleep`, `help`. Spanish works too (`jugar
pecera`, `música no`, `enfoque tesis`). `tab` completes, `↑` brings back
what you typed before.

## Games and screensavers

![games](assets/games.gif)

Seven games, all built around mimo's eyes: follow the eyes, a shell game,
whack-a-critter (just don't hit mimo when it hides in a hole), a runner,
breakout where its face is the paddle, catch the stars and dodge the
rocks, and eye pong against mimo itself. Or press `m` and let it choose.

The games room is a little console: a shelf of cartridges, and a screen
where the one you're on plays itself while you decide. Next to it is a
card with how to play and your record. mimo keeps the history (best score,
the day you got it, how many times you've played) and gets excited when
you beat it.

The screensavers are calmer: fireflies, an aquarium you can feed, a night
sky where you can make a wish, rain with thunder, snow that piles up on
its eyes, a trip through space, the old dvd logo, and snake, which mimo
plays by itself. When you leave mimo alone for a while it puts one on.

![snake](assets/snake.gif)

In snake, mimo's eyes are the head and it plans its way to the food so
it doesn't box itself in. It still crashes now and then, and looks
confused about it. Press an arrow and you're steering; let go for a few
seconds and mimo takes over again.

| | |
|---|---|
| ![aquarium](assets/aquarium.png) | ![voyage](assets/voyage.gif) |

It also dresses for the occasion: a helmet in space, a diving helmet in
the aquarium, a woolly hat when it snows, a nightcap when it sleeps,
headphones when the music is on. Some days it shows up at home in a
crown or a top hat for no reason. `:dress` picks something new.

## Focus

This part is based on an older project of mine. There's no timer and
nothing counts down. You tell mimo what you're doing and it keeps the
count:

- `f` (or `:focus thesis`) starts focusing. `f` again is a break you chose.
- `a` (or `:away`) means something pulled you out: a call, a meeting,
  someone at the door. It's counted apart from your breaks.
- `e` ends the session, and `c` followed by 1 to 5 notes how your energy is.

![focus tab](assets/focus.png)

The header shows `▸` while you focus, `‖` on a break, `↯` when you were
pulled away. Set a daily goal with `:goal 4h`. After 50 minutes in a row
mimo suggests a break, once, and it gets excited when you reach the goal.
While you focus it never wanders off to a screensaver or falls asleep.

Each day is saved as a plain text file in `~/.local/share/mimo/focus/`.
You can read them, edit them or delete them.

## The info room

`5` opens a room with tabs. Use `←` `→` to switch between them; space does
whatever makes sense on each one.

![info room](assets/info.gif)

- **focus** and **today**: the session above, your time per label and the
  last seven days.
- **repo**: the git repository you started mimo in. Branch, what's not
  committed yet, the last commit and your commits this week. It only runs
  `git` locally.
- **computer**: CPU, memory, disk, battery and temperature, read from
  `/proc` and `/sys`. mimo is happy when you plug in the charger and
  sleepy when the battery is low.
- **network**: press space to measure latency to a few DNS servers and a
  short download from Cloudflare.
- **weather**: `:city Lisbon` and you get the current weather and the
  next three days from [Open-Meteo](https://open-meteo.com). mimo dresses
  for it.
- **breathe**: one minute of breathing in 4, holding 4 and out 6. Its eyes
  grow and shrink with you.

| | |
|---|---|
| ![weather](assets/weather.png) | ![breathe](assets/breathe.png) |

## Sound

Every sound is synthesized while it plays. There are no audio files.
mimo chirps when it reacts, purrs when you pet it and snores when it
sleeps, and each game has its own effects.

The lo-fi music has seven moods that take turns (*late bus*, *rainy
window*, *sunday pancakes* and others). Each has its own tempo, piano and
drums, and the chords change every few minutes. Turn it on in settings;
`n` skips to the next one.

`:say hello there` makes mimo talk. It sounds like an old speech chip,
because that's more or less what it is: letters turn into sounds through
simple rules and get shaped by a few filters. Spanish comes out better
than English, since Spanish is written the way it sounds.

## Privacy

Everything stays on your machine. Settings live in
`~/.config/mimo/settings`, focus days in `~/.local/share/mimo/focus/` and
game records in `~/.local/share/mimo/records` (on Windows, all of them
under `%APPDATA%\mimo`).
mimo only goes online in two cases, and you start both: the weather
(once you set a city, and only the city name is sent) and the network
test (when you press space on its tab).

## Building from source

```sh
git clone https://github.com/thaleoo/mimo
cd mimo
cargo run --release
cargo test
```

The code is plain Rust on top of [ratatui](https://ratatui.rs) and
[cpal](https://github.com/RustAudio/cpal). The eyes are drawn on a
half-block canvas (`▀▄`, two pixels per cell), and `src/mimo/` holds the
body (springs, gaze, blinks) and the personality (moods, boredom, sleep).

## License

MIT
