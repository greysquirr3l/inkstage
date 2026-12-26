# inkstage: type `just` to see everything you can do here.

story := "assets/story/main.ink"
sheet_pdf := "assets/sheet/5E_CharacterSheet_Fillable.pdf"
sheet_url := "https://media.wizards.com/2016/dnd/downloads/5E_CharacterSheet_Fillable.pdf"

# Show this list
[private]
default:
    @just --list --unsorted
    @echo
    @echo "New here? Run 'just guide'."

# How the pieces fit together, and what to do first
[group('start here')]
guide:
    #!/usr/bin/env bash
    cat <<'TEXT'
    PLAY
      just play        Opens the game. The first build takes several minutes.
      In the game      Click, tap or press Space to go on.
                       Click a choice, or press its number.
                       Click the X in the top right corner to quit.
      just sheet       Do this once, so the game can save a character sheet PDF.
      just heroes      Opens the folder of finished sheets.

    CHANGE THE STORY
      1. just play     Leave it running. It reloads whenever you save.
      2. just write    Opens the story in Inky, in a second terminal.
      3. just stage    Lists the actors, poses, scenes, marks and shots you can use.
         just tags     Lists the stage directions, such as '# enter: hero door'.
      4. just rehearse Plays hundreds of random paths and reports anything misspelled.

    CHANGE THE ART
      Edit the paintings in art/painted/, then run 'just art' to update the PNGs
      the game loads. The SVGs in art/ set each picture's size and position.
      Scene layouts are in assets/scenes/*/scene.toml.
      Actor poses are in assets/actors/*/actor.toml.

    CHANGE THE CODE
      crates/story     ink and stage directions
      crates/sheet     game rules and the PDF
      crates/app       the Bevy player
      Run 'just check' when you are done.
    TEXT

# Open the game; art, scenes and ink reload when you save
[group('play')]
play:
    cargo run --features dev

# Open the fast, optimised game, as players would get it
[group('play')]
play-release:
    cargo run --release

# Download the blank D&D sheet the game fills in (once)
[group('play')]
sheet:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -f "{{ sheet_pdf }}" ]]; then
        echo "Already there: {{ sheet_pdf }}"
    else
        curl -fL -o "{{ sheet_pdf }}.part" "{{ sheet_url }}"
        mv "{{ sheet_pdf }}.part" "{{ sheet_pdf }}"
    fi
    cargo test -p inkstage-sheet official

# Open the folder of finished character sheets
[group('play')]
heroes:
    #!/usr/bin/env bash
    if [[ -d characters ]]; then
        xdg-open characters
    else
        echo "No heroes yet. Run 'just sheet' once, then 'just play' to the end of the story."
    fi

# Open the story in Inky
[group('make')]
write:
    @setsid -f inky "{{ justfile_directory() }}/{{ story }}" >/dev/null 2>&1
    @echo "Opening {{ story }} in Inky. If it comes up empty, use File > Open."

# List the actors, poses, scenes, marks and shots the story can use
[group('make')]
stage:
    #!/usr/bin/env python3
    import pathlib, tomllib
    def show(label, names):
        print(f"    {label:<6} {', '.join(names) or '-'}")
    print("ACTORS")
    for path in sorted(pathlib.Path("assets/actors").glob("*/actor.toml")):
        actor = tomllib.loads(path.read_text())
        print(f"  {path.parent.name}  ({actor.get('name', '')})")
        show("poses", actor.get("poses", {}))
    print("\nSCENES")
    for path in sorted(pathlib.Path("assets/scenes").glob("*/scene.toml")):
        scene = tomllib.loads(path.read_text())
        print(f"  {path.parent.name}")
        show("marks", scene.get("marks", {}))
        show("shots", scene.get("shots", {}))

# List the stage directions you can write in ink
[group('make')]
tags:
    @sed -n '/^| Tag /,/^$/p' README.md

# Play hundreds of random paths and report missing or misspelled names
[group('make')]
rehearse:
    cargo test -p inkstage-story

# Rebuild the PNGs the game loads from the paintings in art/painted
[group('make')]
art:
    #!/usr/bin/env bash
    set -euo pipefail
    python3 art/painted/build.py
    # The soft light and shadow pictures are still drawn as SVGs.
    for name in scenes/cell/moonbeam scenes/tavern/glow scenes/woods/mist ui/shadow; do
        [[ "art/$name.svg" -nt "assets/$name.png" ]] || continue
        read -r w h < <(file -b "assets/$name.png" | sed -E 's/.* ([0-9]+) x ([0-9]+),.*/\1 \2/')
        rsvg-convert --width "$w" --height "$h" -o "assets/$name.png" "art/$name.svg"
        echo "assets/$name.png"
    done

# Run everything that should pass: formatting, clippy and tests
[group('code')]
check:
    cargo fmt --all --check
    cargo l
    cargo test --workspace

# Format the code
[group('code')]
fmt:
    cargo fmt --all

# Run all tests, or only those matching a name
[group('code')]
test name="":
    cargo test --workspace {{ name }}

# Serve the game to a browser or phone on your network (untested; needs trunk)
[group('code')]
web:
    @command -v trunk >/dev/null || { echo "Needs trunk: cargo install trunk"; exit 1; }
    cd crates/app && trunk serve --release --address 0.0.0.0
