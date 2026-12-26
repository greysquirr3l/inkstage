use std::collections::HashMap;

use bladeink::{
    story::{Story, error::StoryError},
    value_type::ValueType,
};

use crate::{Direction, DirectionError, Id, Script};

/// Plays a [`Script`] one line at a time.
///
/// It remembers which choices were made, so an edited script can be replayed to the same spot.
pub struct Narrator {
    story: Story,
    choices_made: Vec<usize>,
    /// What the reader typed, by variable.
    answers: HashMap<Id, String>,
}

/// One caption or speech balloon, with the directions to act out before it appears.
#[derive(Debug, Default, PartialEq)]
pub struct Line {
    /// Set when the line starts with an actor's name, as in `frog: "Hello."`
    pub speaker: Option<Id>,
    pub text: String,
    pub directions: Vec<Direction>,
    /// Tags that made no sense. The story carries on without them.
    pub mistakes: Vec<DirectionError>,
}

#[derive(Debug, thiserror::Error)]
#[error("ink stopped: {0}")]
pub struct NarratorError(#[from] StoryError);

impl Narrator {
    pub fn new(script: &Script) -> Result<Self, NarratorError> {
        Ok(Self {
            story: Story::new(script.json())?,
            choices_made: Vec::new(),
            answers: HashMap::new(),
        })
    }

    /// The next line, or `None` at a choice or the end of the story.
    pub fn next_line(&mut self) -> Result<Option<Line>, NarratorError> {
        if !self.story.can_continue() {
            return Ok(None);
        }
        let raw = self.story.cont()?;
        let tags = self.story.get_current_tags()?;
        let mut line = Line::default();
        for tag in tags {
            match tag.parse() {
                Ok(direction) => line.directions.push(direction),
                Err(mistake) => line.mistakes.push(mistake),
            }
        }
        let (speaker, text) = split_speaker(raw.trim());
        line.speaker = speaker;
        text.clone_into(&mut line.text);
        Ok(Some(line))
    }

    pub fn has_more_lines(&self) -> bool {
        self.story.can_continue()
    }

    /// What the reader can pick now. Empty while lines remain, and at the end.
    pub fn choices(&self) -> Vec<String> {
        if self.has_more_lines() {
            return Vec::new();
        }
        self.story
            .get_current_choice_infos()
            .into_iter()
            .map(|c| c.text)
            .collect()
    }

    pub fn choose(&mut self, index: usize) -> Result<(), NarratorError> {
        self.story.choose_choice_index(index)?;
        self.choices_made.push(index);
        Ok(())
    }

    /// Puts the reader's own words into an ink variable.
    pub fn answer(&mut self, variable: &Id, text: &str) -> Result<(), NarratorError> {
        self.story
            .set_variable(variable.as_str(), &ValueType::from(text))?;
        self.answers.insert(variable.clone(), text.to_owned());
        Ok(())
    }

    /// An ink variable as text, or `None` if the story does not declare it.
    pub fn variable(&self, name: &str) -> Option<String> {
        self.story.get_variable(name)?.coerce_to_string().ok()
    }

    /// Starts `script` over and repeats this narrator's choices as far as they still fit.
    ///
    /// Returns the new narrator and every direction it passed on the way.
    pub fn replay_onto(&self, script: &Script) -> Result<(Self, Vec<Direction>), NarratorError> {
        let mut fresh = Self::new(script)?;
        let mut passed = Vec::new();
        for &choice in &self.choices_made {
            while let Some(line) = fresh.next_line()? {
                for direction in &line.directions {
                    if let Direction::Ask(variable) = direction
                        && let Some(text) = self.answers.get(variable)
                    {
                        fresh.answer(variable, text)?;
                    }
                }
                passed.extend(line.directions);
            }
            if choice >= fresh.choices().len() {
                break;
            }
            fresh.choose(choice)?;
        }
        Ok((fresh, passed))
    }
}

/// Splits `frog: "Hello."` into the frog and what it says. Anything else is narration.
fn split_speaker(line: &str) -> (Option<Id>, &str) {
    line.split_once(':')
        .and_then(|(name, text)| Some((Some(name.parse().ok()?), text.trim_start())))
        .unwrap_or((None, line))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn script(source: &str) -> Result<Script, crate::ScriptError> {
        Script::compile("test.ink", source, &HashMap::new())
    }

    const POND: &str = "\
# scene: woods
Mist. # shot: wide
frog: \"Well?\" # bogus: tag
* [Bow] You bow. # pose: hero bow
* [Run] You run.
- frog: \"Hm.\"
* [Leave] -> END
";

    #[test]
    fn separates_speakers_directions_and_mistakes() -> TestResult {
        let mut narrator = Narrator::new(&script(POND)?)?;
        let first = narrator.next_line()?.ok_or("no first line")?;
        assert_eq!(first.speaker, None);
        assert_eq!(first.text, "Mist.");
        assert_eq!(
            first.directions,
            [
                Direction::Scene("woods".parse()?),
                Direction::Shot("wide".parse()?)
            ]
        );
        let second = narrator.next_line()?.ok_or("no second line")?;
        assert_eq!(second.speaker, Some("frog".parse()?));
        assert_eq!(second.text, "\"Well?\"");
        assert_eq!(second.mistakes.len(), 1);
        assert_eq!(narrator.choices(), ["Bow", "Run"]);
        Ok(())
    }

    #[test]
    fn replays_choices_onto_an_edited_script() -> TestResult {
        let mut narrator = Narrator::new(&script(POND)?)?;
        while narrator.next_line()?.is_some() {}
        narrator.choose(0)?;
        let edited = script(&POND.replace("You bow.", "You bow deeply."))?;
        let (mut fresh, passed) = narrator.replay_onto(&edited)?;
        assert_eq!(passed.len(), 2);
        assert_eq!(
            fresh.next_line()?.map(|l| l.text).as_deref(),
            Some("You bow deeply.")
        );
        Ok(())
    }

    #[test]
    fn follows_includes() -> TestResult {
        let main = "INCLUDE pond.ink\n-> pond";
        assert_eq!(crate::include_names(main).collect::<Vec<_>>(), ["pond.ink"]);
        let files = HashMap::from([(
            "pond.ink".to_owned(),
            "== pond\nRipples.\n-> END".to_owned(),
        )]);
        let mut narrator = Narrator::new(&Script::compile("main.ink", main, &files)?)?;
        assert_eq!(
            narrator.next_line()?.map(|l| l.text).as_deref(),
            Some("Ripples.")
        );
        assert!(script(main).is_err(), "a missing include must not compile");
        Ok(())
    }
}
