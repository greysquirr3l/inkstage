use std::str::FromStr;

use crate::{Id, IdError};

/// How long a `move` or `exit` takes when the script gives no time.
const DEFAULT_WALK_SECONDS: f32 = 1.2;

/// One stage direction, written in ink as `# verb: arguments`.
#[derive(Debug, Clone, PartialEq)]
pub enum Direction {
    /// `# scene: tavern` swaps the whole set and clears the stage.
    Scene(Id),
    /// `# shot: close` glides the camera to one of the scene's named shots.
    Shot(Id),
    /// `# enter: hero door` puts an actor on stage.
    Enter { actor: Id, at: Place },
    /// `# exit: hero door 0.8` walks an actor off; with no place, they vanish.
    Exit {
        actor: Id,
        to: Option<Place>,
        seconds: f32,
    },
    /// `# move: hero table 1.5` or `# move: hero -2,0.5 1.5`
    Move { actor: Id, to: Place, seconds: f32 },
    /// `# face: hero left`
    Face { actor: Id, side: Side },
    /// `# pose: hero drink` changes how an actor stands until told otherwise.
    Pose { actor: Id, pose: Id },
    /// `# play: hero swing` runs an animation once, then returns to the pose.
    Play { actor: Id, pose: Id },
    /// `# wait: 0.5` holds the text back for a beat.
    Wait(f32),
    /// `# fx: shake`
    Fx(Effect),
    /// `# ask: hero_name` lets the reader type an answer into an ink variable.
    Ask(Id),
    /// `# review` opens the character for changes before the line appears.
    Review,
    /// `# sheet` writes the character sheet PDF from the story's variables.
    Sheet,
    /// `# card` prints the line on the character card instead of the caption box.
    Card,
}

/// Somewhere on stage.
#[derive(Debug, Clone, PartialEq)]
pub enum Place {
    /// A mark named in the scene file.
    Mark(Id),
    /// Free coordinates: metres right of centre, and metres off the floor.
    Point { x: f32, y: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Shake,
    Flash,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DirectionError {
    #[error("unknown stage direction `{0}`")]
    UnknownVerb(String),
    #[error("`{verb}` needs {needs}")]
    Missing { verb: String, needs: &'static str },
    #[error("`{0}` is not a number of seconds")]
    Seconds(String),
    #[error("`{0}` is not a side: use left or right")]
    Side(String),
    #[error("`{0}` is not an effect: use shake or flash")]
    Effect(String),
    #[error("too many words at `{0}`")]
    Trailing(String),
    #[error(transparent)]
    Id(#[from] IdError),
}

impl FromStr for Direction {
    type Err = DirectionError;

    fn from_str(tag: &str) -> Result<Self, Self::Err> {
        let (verb, rest) = tag.split_once(':').unwrap_or((tag, ""));
        let mut args = Args {
            verb: verb.trim(),
            words: rest.split_whitespace(),
        };
        let direction = match args.verb {
            "scene" => Self::Scene(args.id("a scene")?),
            "shot" => Self::Shot(args.id("a shot")?),
            "enter" => Self::Enter {
                actor: args.id("an actor")?,
                at: args.word("a place")?.parse()?,
            },
            "exit" => Self::Exit {
                actor: args.id("an actor")?,
                to: args.words.next().map(str::parse).transpose()?,
                seconds: args.seconds_or_default()?,
            },
            "move" => Self::Move {
                actor: args.id("an actor")?,
                to: args.word("a place")?.parse()?,
                seconds: args.seconds_or_default()?,
            },
            "face" => Self::Face {
                actor: args.id("an actor")?,
                side: args.word("left or right")?.parse()?,
            },
            "pose" => Self::Pose {
                actor: args.id("an actor")?,
                pose: args.id("a pose")?,
            },
            "play" => Self::Play {
                actor: args.id("an actor")?,
                pose: args.id("a pose")?,
            },
            "wait" => Self::Wait(seconds(args.word("a number of seconds")?)?),
            "fx" => Self::Fx(args.word("an effect")?.parse()?),
            "ask" => Self::Ask(args.id("a variable")?),
            "review" => Self::Review,
            "sheet" => Self::Sheet,
            "card" => Self::Card,
            other => return Err(DirectionError::UnknownVerb(other.to_owned())),
        };
        args.words.next().map_or(Ok(direction), |extra| {
            Err(DirectionError::Trailing(extra.to_owned()))
        })
    }
}

struct Args<'a> {
    verb: &'a str,
    words: std::str::SplitWhitespace<'a>,
}

impl<'a> Args<'a> {
    fn word(&mut self, needs: &'static str) -> Result<&'a str, DirectionError> {
        self.words.next().ok_or_else(|| DirectionError::Missing {
            verb: self.verb.to_owned(),
            needs,
        })
    }

    fn id(&mut self, needs: &'static str) -> Result<Id, DirectionError> {
        Ok(self.word(needs)?.parse()?)
    }

    fn seconds_or_default(&mut self) -> Result<f32, DirectionError> {
        self.words.next().map_or(Ok(DEFAULT_WALK_SECONDS), seconds)
    }
}

fn seconds(raw: &str) -> Result<f32, DirectionError> {
    raw.parse::<f32>()
        .ok()
        .filter(|s| s.is_finite() && *s >= 0.0)
        .ok_or_else(|| DirectionError::Seconds(raw.to_owned()))
}

impl FromStr for Place {
    type Err = DirectionError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let point = raw.split_once(',').and_then(|(x, y)| {
            let (x, y) = (x.parse::<f32>().ok()?, y.parse::<f32>().ok()?);
            (x.is_finite() && y.is_finite()).then_some(Self::Point { x, y })
        });
        point.map_or_else(|| Ok(Self::Mark(raw.parse()?)), Ok)
    }
}

impl FromStr for Side {
    type Err = DirectionError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            other => Err(DirectionError::Side(other.to_owned())),
        }
    }
}

impl FromStr for Effect {
    type Err = DirectionError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "shake" => Ok(Self::Shake),
            "flash" => Ok(Self::Flash),
            other => Err(DirectionError::Effect(other.to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_marks_points_and_times() -> Result<(), DirectionError> {
        assert_eq!(
            "move: hero table 1.5".parse::<Direction>()?,
            Direction::Move {
                actor: "hero".parse()?,
                to: Place::Mark("table".parse()?),
                seconds: 1.5
            }
        );
        assert_eq!(
            "move: hero -2,0.5".parse::<Direction>()?,
            Direction::Move {
                actor: "hero".parse()?,
                to: Place::Point { x: -2.0, y: 0.5 },
                seconds: DEFAULT_WALK_SECONDS
            }
        );
        assert_eq!("card".parse::<Direction>()?, Direction::Card);
        Ok(())
    }

    #[test]
    fn rejects_bad_directions() {
        for tag in [
            "scnee: tavern",
            "scene:",
            "scene: ../secret",
            "move: hero table soon",
            "move: hero table -1",
            "face: hero up",
            "wait: NaN",
            "scene: tavern now",
        ] {
            assert!(tag.parse::<Direction>().is_err(), "accepted `{tag}`");
        }
    }
}
