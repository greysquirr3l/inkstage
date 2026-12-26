# inkstage

A motion-comic player for [ink](https://www.inklestudios.com/ink/) stories, built with Rust,
Bevy 0.20 and bladeink.

Scenes are flat drawings standing at different depths in a 3D box, like a paper theatre. A
camera glides between them, actors walk and flip through drawn frames, and ink runs the show.
The included story is a D&D character creator told by a stranger, a guard and a frog.

![A hooded stranger in a tavern tells the hero: "There is a paper bag on your head. It is smiling at me."](docs/screenshots/tavern.jpg)

| | |
| --- | --- |
| ![A guard in a prison cell asks for the charge, with five answers to choose from](docs/screenshots/cell.jpg) | ![A frog in an acorn hat sits on a log in a moonlit wood, talking to the hero](docs/screenshots/woods.jpg) |
| Your answers decide what kind of hero you are. | The frog is not going to ask about the bag. |
| ![The review page, with species, class, background, ability scores and skills](docs/screenshots/review.jpg) | ![The finished hero's card, saying the sheet was saved as a PDF](docs/screenshots/card.jpg) |
| Change anything the story got wrong. | Leave with a filled-in character sheet. |

## Run it

```sh
cargo run --features dev     # reloads art, scenes and ink whenever you save
cargo run --release          # what you would hand to players
cargo test --workspace       # also rehearses the story against the art
cargo l                      # clippy, with warnings denied
```

The first build compiles all of Bevy and takes several minutes. Linux also needs
`libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`.

Click, tap or press Space to go on. Click a choice or press its number. The X in the top
right corner closes the app.

## Get the character sheet

The app fills in Wizards of the Coast's own form-fillable sheet. Download it once:

```sh
curl -o assets/sheet/5E_CharacterSheet_Fillable.pdf \
  https://media.wizards.com/2016/dnd/downloads/5E_CharacterSheet_Fillable.pdf
cargo test -p inkstage-sheet official    # checks that every field the app fills is really there
```

Finished sheets are saved in `characters/`, one PDF per hero. The sheet stays a live form, so
players can go on editing it. Alignment and player name are left blank for them.

## Write the story

The story starts in `assets/story/main.ink`. A line that starts with an actor's folder name is
speech. Anything else is narration. Tags are stage directions, acted out before their line shows:

```ink
# scene: tavern
# enter: stranger seat
You step in from the rain. # enter: hero door # move: hero table 2.2
stranger: "Sit." # shot: close # pose: stranger amused
```

| Tag | What it does |
| --- | --- |
| `scene: tavern` | Changes the set and clears the stage |
| `shot: close` | Glides the camera to a named shot |
| `enter: hero door` | Puts an actor on a mark |
| `move: hero table 1.5` | Walks there in 1.5 seconds |
| `move: hero -2,0.5 1.5` | Same, to free coordinates: metres right of centre, and up |
| `exit: hero door 1` | Walks off. Without a place, the actor vanishes |
| `face: hero left` | Turns an actor around |
| `pose: hero guard` | Holds a pose until the next one |
| `play: hero swing` | Plays an animation once |
| `wait: 0.5` | Lets the action play before the text appears |
| `fx: shake`, `fx: flash` | Page effects |
| `card` | Prints the line on the character card |
| `ask: hero_name` | Lets the player type an answer into that ink variable |
| `review` | Opens the character for changes, then puts the results back into ink |
| `sheet` | Saves the PDF |

`review` and `sheet` read the variables listed near the top of `main.ink`.

After editing, run `cargo test`. It plays hundreds of random paths and lists any scene, mark,
pose or picture that is missing or misspelled.

## Draw a scene

Make a folder such as `assets/scenes/bridge/`, add transparent PNGs, and describe them in
`scene.toml`:

```toml
backdrop = "#1a0f14"
cast = ["hero"]                         # loaded together with the scene

[marks]
middle = [0.0, 0.0, 0.0]                # x right, y up, z towards the audience, in metres

[shots]
wide = { eye = [0.0, 2.2, 8.6], target = [0.0, 1.45, 0.0] }   # every scene needs `wide`

[[layers]]
image = "sky.png"
position = [0.0, 0.0, -6.0]             # middle of the drawing's bottom edge
height = 9.0                            # the width follows from the picture

[[layers]]
image = "floor.png"
position = [0.0, 0.0, 6.0]
height = 10.0
rotation = [-90.0, 0.0, 0.0]            # lies flat

[[models]]                              # optional 3D models
file = "barrel.glb"
position = [2.0, 0.0, 0.0]
```

Layers can also have:

- `blend`: `"cutout"` (the default), `"soft"` for mist, or `"glow"` for light
- `motion`: `{ kind = "sway", amount = 2.0, speed = 1.0 }`. The kinds are `sway`, `swing`
  (hangs from its top), `drift` and `flicker`

## Draw an actor

Make a folder such as `assets/actors/witch/` with an `actor.toml`:

```toml
name = "The Witch"
height = 2.2
faces = "right"          # the way you drew them; they are mirrored to look the other way

[poses]
idle = { frames = ["idle_1.png", "idle_2.png"], fps = 2.0 }
walk = { frames = ["walk_1.png", "walk_2.png", "walk_3.png", "walk_4.png"], fps = 8.0 }
```

`idle` is required. `walk` plays by itself while an actor moves, and `talk` while they speak.
Every other name is yours to use with `pose` and `play`. Keep all of an actor's frames the same
size with the feet in the same place, or they will jump around.

The PNGs in `assets/` are what the app loads. `just art` rebuilds them from the full paintings in
`art/painted/`, which were made with Meshy. The SVGs in `art/` are the original sketches. They set
each picture's size and position, so keep them.

## Add a game

A story picks its game with `VAR system = "dnd5e"`. Each game is one module in
`crates/sheet/src/systems/`, and the rest of the app knows nothing about its rules. For Call of
Cthulhu, that would be:

1. Write `systems/coc7e.rs` with two types:
   - one implementing `System`: its id (`"coc7e"`), the blank sheet's file name, and how to make
     an investigator from the story's variables
   - one implementing `Sheet`: what the review page shows (`view`), what each change does
     (`edit`), and which PDF field gets which answer (`form`)
2. Add it to `ALL` in `systems/mod.rs`.
3. Save the publisher's blank sheet in `assets/sheet/`. It has to be a PDF with form fields.
4. Write a story that starts with `VAR system = "coc7e"`.

Values are plain text, so `60%` works as well as `+3`. Skills can be a single tap
(`Adjust::Toggle`, as in D&D) or bought with minus and plus buttons (`Adjust::Steps`, which suits
Cthulhu's skill points). `systems/dnd5e.rs` is the example to copy, including its test that
20,000 random edits never break the rules.

To list a PDF's field names: `pdftk blank.pdf dump_data_fields`.

## How it fits together

- `crates/story`: ink, stage directions and file formats. No Bevy, so its tests run in seconds.
- `crates/sheet`: game rules, one module per game, and the PDF form filler. Also no Bevy.
- `crates/app`: the Bevy player. `director.rs` reads the story and sends out each direction as a
  `Cue`. `stage.rs`, `actors.rs`, `camera.rs` and `page.rs` each act on the cues meant for them. `review.rs`
  shows the character for changes, and `sheet.rs` saves the PDF.

To add a stage direction, add a variant to `Direction` in `crates/story/src/direction.rs`, then
handle its `Cue` in the module it belongs to.

## Phones

The quickest way onto a phone is the browser. This setup is included but has not been tried yet:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk
cd crates/app && trunk serve --release --address 0.0.0.0
```

The browser version cannot save the PDF yet, so make the sheets on a computer.

Native Android and iOS builds are not set up. Bevy's `examples/mobile` shows what they need.

## Credits

Lettering is Bangers and Comic Neue, both under the SIL Open Font License. The licences are in
`assets/fonts/`.

## License

[MIT](LICENSE), except for the fonts, which keep their own licences.
