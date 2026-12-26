//! Plays the story in `assets/` many ways and checks that everything it asks for exists.
//!
//! Run this after editing ink, scenes or actors: a typo shows up here instead of on stage.

use std::{
    collections::{BTreeSet, HashMap},
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use inkstage_story::{ActorSpec, Direction, Id, Line, Narrator, Place, SceneSpec, Script};

const PLAYTHROUGHS: usize = 400;
const LONGEST_STORY: usize = 2_000;

type Problems = BTreeSet<String>;

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Loads specs once each, and notes missing pictures as it goes.
#[derive(Default)]
struct Library {
    scenes: HashMap<Id, Option<SceneSpec>>,
    actors: HashMap<Id, Option<ActorSpec>>,
}

impl Library {
    fn scene(&mut self, id: &Id, problems: &mut Problems) -> Option<&SceneSpec> {
        self.scenes
            .entry(id.clone())
            .or_insert_with(|| {
                let folder = assets().join("scenes").join(id.as_str());
                let spec = read(&folder.join("scene.toml"), SceneSpec::parse, problems)?;
                let files = spec.layers.iter().map(|l| &l.image);
                need_files(
                    &folder,
                    files.chain(spec.models.iter().map(|m| &m.file)),
                    problems,
                );
                Some(spec)
            })
            .as_ref()
    }

    fn actor(&mut self, id: &Id, problems: &mut Problems) -> Option<&ActorSpec> {
        self.actors
            .entry(id.clone())
            .or_insert_with(|| {
                let folder = assets().join("actors").join(id.as_str());
                let spec = read(&folder.join("actor.toml"), ActorSpec::parse, problems)?;
                need_files(
                    &folder,
                    spec.poses.values().flat_map(|p| &p.frames),
                    problems,
                );
                Some(spec)
            })
            .as_ref()
    }
}

fn read<T, E: std::fmt::Display>(
    path: &Path,
    parse: impl Fn(&str) -> Result<T, E>,
    problems: &mut Problems,
) -> Option<T> {
    let parsed = fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|source| parse(&source).map_err(|e| e.to_string()));
    parsed
        .map_err(|e| problems.insert(format!("{}: {e}", path.display())))
        .ok()
}

fn need_files<'a>(folder: &Path, files: impl Iterator<Item = &'a String>, problems: &mut Problems) {
    for file in files.filter(|file| !folder.join(file).is_file()) {
        problems.insert(format!("{} is missing", folder.join(file).display()));
    }
}

/// Follows one playthrough's directions, as the stage would.
#[derive(Default)]
struct Rehearsal {
    scene: Option<Id>,
    on_stage: BTreeSet<Id>,
}

impl Rehearsal {
    fn follow(&mut self, line: &Line, library: &mut Library, problems: &mut Problems) {
        for mistake in &line.mistakes {
            problems.insert(format!("{mistake} (near \"{}\")", line.text));
        }
        for direction in &line.directions {
            if let Some(problem) = self.act(direction, library, problems) {
                problems.insert(format!("{problem} (near \"{}\")", line.text));
            }
        }
        if let Some(speaker) = &line.speaker
            && !self.on_stage.contains(speaker)
        {
            problems.insert(format!("`{speaker}` speaks off stage: \"{}\"", line.text));
        }
    }

    fn act(
        &mut self,
        direction: &Direction,
        library: &mut Library,
        problems: &mut Problems,
    ) -> Option<String> {
        match direction {
            Direction::Scene(id) => {
                self.scene = Some(id.clone());
                self.on_stage.clear();
                library.scene(id, problems);
                None
            }
            Direction::Shot(shot) => {
                let scene = library.scene(self.scene.as_ref()?, problems)?;
                (!scene.shots.contains_key(shot)).then(|| format!("no shot `{shot}`"))
            }
            Direction::Enter { actor, at } => {
                self.on_stage.insert(actor.clone());
                library.actor(actor, problems);
                self.place(at, library, problems)
            }
            Direction::Move {
                actor,
                to,
                seconds: _,
            } => self
                .present(actor)
                .or_else(|| self.place(to, library, problems)),
            Direction::Exit {
                actor,
                to,
                seconds: _,
            } => {
                let problem = self
                    .present(actor)
                    .or_else(|| to.as_ref().and_then(|to| self.place(to, library, problems)));
                self.on_stage.remove(actor);
                problem
            }
            Direction::Face { actor, side: _ } => self.present(actor),
            Direction::Pose { actor, pose } | Direction::Play { actor, pose } => {
                self.present(actor).or_else(|| {
                    let known = library.actor(actor, problems)?.poses.contains_key(pose);
                    (!known).then(|| format!("`{actor}` has no pose `{pose}`"))
                })
            }
            Direction::Wait(_)
            | Direction::Fx(_)
            | Direction::Ask(_)
            | Direction::Review
            | Direction::Sheet
            | Direction::Card => None,
        }
    }

    fn present(&self, actor: &Id) -> Option<String> {
        (!self.on_stage.contains(actor)).then(|| format!("`{actor}` is not on stage"))
    }

    fn place(&self, at: &Place, library: &mut Library, problems: &mut Problems) -> Option<String> {
        let Place::Mark(mark) = at else { return None };
        let id = self.scene.as_ref()?;
        let known = library.scene(id, problems)?.marks.contains_key(mark);
        (!known).then(|| format!("scene `{id}` has no mark `{mark}`"))
    }
}

/// A small repeatable random sequence, so a failure happens again next time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from(self.0 >> 40).unwrap_or(0) % sides.max(1)
    }
}

#[test]
fn every_path_can_be_staged() -> Result<(), Box<dyn Error>> {
    let script = Script::open(&assets().join("story/main.ink"))?;
    let mut library = Library::default();
    let mut problems = Problems::new();
    let mut classes = BTreeSet::new();
    let mut dice = Dice(7);
    for _ in 0..PLAYTHROUGHS {
        let mut narrator = Narrator::new(&script)?;
        let mut rehearsal = Rehearsal::default();
        let mut ended = false;
        for _ in 0..LONGEST_STORY {
            if let Some(line) = narrator.next_line()? {
                rehearsal.follow(&line, &mut library, &mut problems);
                for direction in &line.directions {
                    if let Direction::Ask(variable) = direction {
                        narrator.answer(variable, "Wren")?;
                    }
                }
                if line.directions.contains(&Direction::Card) && line.text.contains(' ') {
                    classes.insert(line.text);
                }
            } else {
                let choices = narrator.choices().len();
                if choices == 0 {
                    ended = true;
                    break;
                }
                narrator.choose(dice.roll(choices))?;
            }
        }
        if !ended {
            problems.insert("a playthrough never ended".to_owned());
        }
    }
    let report: Vec<_> = problems.into_iter().collect();
    assert!(report.is_empty(), "\n{}", report.join("\n"));
    for class in ["Fighter", "Rogue", "Wizard", "Cleric", "Ranger"] {
        assert!(
            classes.iter().any(|line| line.contains(class)),
            "nobody became a {class}"
        );
    }
    Ok(())
}
