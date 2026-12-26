//! Reads the story line by line and decides when each thing happens.

use std::collections::VecDeque;

use bevy::prelude::*;
use inkstage_sheet::{Sheet, SheetError, System, systems};
use inkstage_story::{Direction, Id, Line, Narrator, NarratorError};

use crate::{Phase, assets::StoryAsset, sheet, stage::Stage};

const STORY: &str = "story/main.ink";
const LETTERS_PER_SECOND: f32 = 48.0;

pub fn plugin(app: &mut App) {
    app.add_message::<Cue>()
        .add_message::<Advance>()
        .add_message::<Pick>()
        .add_message::<Answer>()
        .add_message::<Approve>()
        .insert_non_send(Teller::default())
        .add_systems(Startup, load_story)
        .add_systems(Update, (reload_story, direct).chain().in_set(Phase::Direct));
}

/// A stage direction for whoever it concerns to act on.
#[derive(Message, Debug, Clone)]
pub struct Cue(pub Direction);

/// The reader tapped, clicked or pressed space.
#[derive(Message)]
pub struct Advance;

/// The reader picked a choice.
#[derive(Message)]
pub struct Pick(pub usize);

/// The reader typed what the story asked for.
#[derive(Message)]
pub struct Answer(pub String);

/// The reader is happy with their character.
#[derive(Message)]
pub struct Approve;

/// Ink's runtime is not thread-safe, so Bevy keeps this on the main thread.
#[derive(Default)]
struct Teller(Option<Narrator>);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    #[default]
    Loading,
    /// Directions are being acted out. No text is showing.
    Staging,
    /// Letters are appearing.
    Speaking,
    /// The line is complete and more follow.
    Waiting,
    Choosing,
    /// The reader is typing an answer.
    Asking,
    /// The character is open for changes.
    Reviewing,
    Ended,
}

/// A character, and the game it belongs to.
pub struct Hero {
    pub system: &'static dyn System,
    pub sheet: Box<dyn Sheet>,
}

/// Where the show has got to.
#[derive(Resource, Default)]
pub struct Director {
    pub beat: Beat,
    pub line: Line,
    pub choices: Vec<String>,
    /// Lines printed on the character card so far.
    pub card: Vec<String>,
    /// The character, once the story has made one.
    pub hero: Option<Hero>,
    /// The variable to put the reader's answer in, once this line has been read.
    question: Option<Id>,
    letters_shown: f32,
    queue: VecDeque<Direction>,
    hold: f32,
    story: Handle<StoryAsset>,
}

impl Director {
    pub fn is_talking(&self) -> bool {
        self.beat == Beat::Speaking
    }

    /// Whether the caption box belongs on the page right now.
    pub const fn has_caption(&self) -> bool {
        matches!(
            self.beat,
            Beat::Speaking | Beat::Waiting | Beat::Choosing | Beat::Asking | Beat::Ended
        )
    }

    /// The line split into what has been lettered and what is still to come.
    pub fn lettering(&self) -> (&str, &str) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a letter count is small and never negative"
        )]
        let shown = self.letters_shown.max(0.0) as usize;
        let split = self
            .line
            .text
            .char_indices()
            .nth(shown)
            .map_or(self.line.text.len(), |c| c.0);
        self.line
            .text
            .split_at_checked(split)
            .unwrap_or((&self.line.text, ""))
    }

    fn begin(&mut self) {
        self.question = None;
        self.card.clear();
        self.choices.clear();
        self.queue.clear();
        self.hold = 0.0;
        self.line = Line::default();
        self.beat = Beat::Staging;
    }

    /// Acts out queued directions and moves on, until there is something to wait for.
    fn run_on(
        &mut self,
        narrator: &mut Narrator,
        stage: &mut Stage,
        cues: &mut MessageWriter<Cue>,
    ) -> Result<(), NarratorError> {
        self.beat = Beat::Staging;
        loop {
            while let Some(direction) = self.queue.pop_front() {
                match direction {
                    Direction::Scene(id) => {
                        self.card.clear();
                        stage.change_to(id);
                        return Ok(());
                    }
                    Direction::Wait(seconds) => {
                        self.hold = seconds;
                        return Ok(());
                    }
                    Direction::Ask(variable) => self.question = Some(variable),
                    Direction::Review => match read_character(narrator) {
                        Ok(hero) => {
                            self.hero = Some(hero);
                            self.beat = Beat::Reviewing;
                            return Ok(());
                        }
                        Err(error) => error!("the story's character: {error}"),
                    },
                    Direction::Sheet => {
                        let hero = self
                            .hero
                            .take()
                            .map_or_else(|| read_character(narrator), Ok);
                        self.card.push(match hero {
                            Ok(hero) => sheet::write(&hero),
                            Err(error) => format!("No sheet: {error}"),
                        });
                    }
                    Direction::Card => self.card.push(std::mem::take(&mut self.line.text)),
                    other => {
                        cues.write(Cue(other));
                    }
                }
            }
            if !self.line.text.is_empty() {
                self.letters_shown = 0.0;
                self.beat = Beat::Speaking;
                return Ok(());
            }
            let Some(mut line) = narrator.next_line()? else {
                self.settle(narrator);
                return Ok(());
            };
            for mistake in &line.mistakes {
                warn!("{mistake} (near \"{}\")", line.text);
            }
            self.queue.extend(line.directions.drain(..));
            self.line = line;
        }
    }

    /// A line has been read out: see what the story wants next.
    fn settle(&mut self, narrator: &Narrator) {
        self.choices = narrator.choices();
        self.beat = if self.question.is_some() {
            Beat::Asking
        } else if narrator.has_more_lines() {
            Beat::Waiting
        } else if self.choices.is_empty() {
            Beat::Ended
        } else {
            Beat::Choosing
        };
    }

    fn next(
        &mut self,
        narrator: &mut Narrator,
        stage: &mut Stage,
        cues: &mut MessageWriter<Cue>,
    ) -> Result<(), NarratorError> {
        self.line = Line::default();
        self.choices.clear();
        self.run_on(narrator, stage, cues)
    }
}

fn read_character(narrator: &Narrator) -> Result<Hero, SheetError> {
    let id = narrator
        .variable("system")
        .ok_or(SheetError::Missing("system"))?;
    let system = systems::find(&id)?;
    let sheet = system.create(&|name| narrator.variable(name))?;
    Ok(Hero { system, sheet })
}

/// Tells the story what the character ended up as.
fn hand_back(narrator: &mut Narrator, sheet: &dyn Sheet) -> Result<(), NarratorError> {
    for (name, value) in sheet.story_variables() {
        if let (Some(_), Ok(variable)) = (narrator.variable(name), name.parse()) {
            narrator.answer(&variable, &value)?;
        }
    }
    Ok(())
}

fn load_story(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Director {
        story: assets.load(STORY),
        ..default()
    });
}

/// When the script is edited, picks up again at the last choice the reader made.
fn reload_story(
    mut changes: MessageReader<AssetEvent<StoryAsset>>,
    stories: Res<Assets<StoryAsset>>,
    mut teller: NonSendMut<Teller>,
    mut director: ResMut<Director>,
) {
    let edited = changes
        .read()
        .any(|change| change.is_modified(&director.story));
    let (true, Some(new), Some(narrator)) =
        (edited, stories.get(&director.story), teller.0.as_ref())
    else {
        return;
    };
    match narrator.replay_onto(&new.0) {
        Ok((fresh, passed)) => {
            info!("Story reloaded");
            teller.0 = Some(fresh);
            director.begin();
            director.queue = shortcut(passed);
        }
        Err(error) => error!("{error}"),
    }
}

/// Keeps only what still shows after skipping ahead: the last scene and what happened in it.
fn shortcut(passed: Vec<Direction>) -> VecDeque<Direction> {
    let start = passed
        .iter()
        .rposition(|d| matches!(d, Direction::Scene(_)))
        .unwrap_or(0);
    passed
        .into_iter()
        .skip(start)
        .filter(|d| {
            !matches!(
                d,
                Direction::Wait(_)
                    | Direction::Fx(_)
                    | Direction::Play { actor: _, pose: _ }
                    | Direction::Card
                    | Direction::Ask(_)
                    | Direction::Review
                    | Direction::Sheet
            )
        })
        .collect()
}

fn direct(
    time: Res<Time>,
    stories: Res<Assets<StoryAsset>>,
    mut teller: NonSendMut<Teller>,
    mut director: ResMut<Director>,
    mut stage: ResMut<Stage>,
    mut taps: MessageReader<Advance>,
    mut picks: MessageReader<Pick>,
    mut answers: MessageReader<Answer>,
    mut approvals: MessageReader<Approve>,
    mut cues: MessageWriter<Cue>,
) {
    let tapped = taps.read().count() > 0;
    let picked = picks.read().last().map(|pick| pick.0);
    let answered = answers.read().last().map(|answer| answer.0.clone());
    let approved = approvals.read().count() > 0;
    let director = director.as_mut();

    let restart = director.beat == Beat::Ended && picked.is_some();
    if director.beat == Beat::Loading || restart {
        let Some(story) = stories.get(&director.story) else {
            return;
        };
        match Narrator::new(&story.0) {
            Ok(narrator) => teller.0 = Some(narrator),
            Err(error) => error!("{error}"),
        }
        director.begin();
    }
    let Some(narrator) = teller.0.as_mut() else {
        return;
    };

    let outcome = match director.beat {
        Beat::Staging => {
            director.hold -= time.delta_secs();
            if director.hold > 0.0 || stage.is_changing() {
                return;
            }
            director.run_on(narrator, &mut stage, &mut cues)
        }
        Beat::Speaking => {
            let speed = LETTERS_PER_SECOND;
            director.letters_shown = time.delta_secs().mul_add(speed, director.letters_shown);
            if tapped {
                director.letters_shown = f32::INFINITY;
            }
            if director.lettering().1.is_empty() {
                director.settle(narrator);
            }
            Ok(())
        }
        Beat::Waiting if tapped => director.next(narrator, &mut stage, &mut cues),
        Beat::Choosing => picked
            .filter(|&index| index < director.choices.len())
            .map_or(Ok(()), |index| {
                narrator
                    .choose(index)
                    .and_then(|()| director.next(narrator, &mut stage, &mut cues))
            }),
        Beat::Asking => match (answered, director.question.take()) {
            (Some(text), Some(variable)) => narrator
                .answer(&variable, &text)
                .and_then(|()| director.next(narrator, &mut stage, &mut cues)),
            (_, question) => {
                director.question = question;
                Ok(())
            }
        },
        Beat::Reviewing if approved => {
            let handed_back = director
                .hero
                .as_ref()
                .map_or(Ok(()), |hero| hand_back(narrator, hero.sheet.as_ref()));
            handed_back.and_then(|()| director.run_on(narrator, &mut stage, &mut cues))
        }
        Beat::Loading | Beat::Waiting | Beat::Reviewing | Beat::Ended => Ok(()),
    };
    if let Err(error) = outcome {
        error!("{error}");
        director.beat = Beat::Ended;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_split_between_characters() {
        let line = Line {
            text: "né!".to_owned(),
            ..default()
        };
        let director = Director {
            line,
            letters_shown: 2.4,
            ..default()
        };
        assert_eq!(director.lettering(), ("né", "!"));
        let director = Director {
            letters_shown: f32::INFINITY,
            ..director
        };
        assert_eq!(director.lettering(), ("né!", ""));
    }

    #[test]
    fn a_shortcut_keeps_only_the_last_scene() -> Result<(), inkstage_story::DirectionError> {
        let passed = [
            "scene: cell",
            "fx: shake",
            "scene: woods",
            "enter: frog log",
            "wait: 2",
        ]
        .iter()
        .map(|tag| tag.parse())
        .collect::<Result<Vec<Direction>, _>>()?;
        assert_eq!(
            shortcut(passed),
            [
                "scene: woods".parse::<Direction>()?,
                "enter: frog log".parse()?
            ]
        );
        Ok(())
    }
}
