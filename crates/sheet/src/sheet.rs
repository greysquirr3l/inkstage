/// Looks up an ink variable by name.
pub type Story<'a> = &'a dyn Fn(&str) -> Option<String>;

/// A tabletop game the app can make characters for.
pub trait System: Sync {
    /// What a story puts in `VAR system` to choose this game.
    fn id(&self) -> &'static str;

    /// The file name of the publisher's blank sheet, which the user saves in `assets/sheet/`.
    /// It must be a PDF with form fields.
    fn blank_sheet(&self) -> &'static str;

    /// Makes a legal character from the story's variables.
    fn create(&self, story: Story<'_>) -> Result<Box<dyn Sheet>, SheetError>;
}

/// One character. It must be legal when made, and stay legal through every edit.
pub trait Sheet: Send + Sync {
    fn name(&self) -> &str;

    /// What the review page shows.
    fn view(&self) -> View;

    /// Makes a change along with whatever the rules then require, and says what happened.
    /// An edit that is not allowed changes nothing and says why.
    fn edit(&mut self, edit: Edit) -> String;

    /// Fills any gaps the reader left, just before the sheet is written.
    fn finish(&mut self);

    /// Results to put back into the story's variables.
    fn story_variables(&self) -> Vec<(&'static str, String)>;

    /// What to write in each field of the blank sheet.
    fn form(&self) -> Form;
}

/// A character as the review page shows it. Numbers arrive as text, so each game can use its own
/// notation, such as `+3` or `60%`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    /// Things picked from a list, such as class or occupation.
    pub choices: Vec<Choice>,
    pub scores_heading: String,
    pub scores: Vec<Score>,
    pub skills_heading: String,
    pub skills: Vec<Skill>,
    /// Numbers that follow from the rest, such as hit points.
    pub summary: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: &'static str,
    pub value: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Score {
    pub label: &'static str,
    pub value: String,
    /// The number the players will use most, such as a modifier or a half value.
    pub derived: String,
    /// Where the value comes from.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: &'static str,
    pub value: String,
    pub standing: Standing,
    pub adjust: Adjust,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Comes with another choice, so it cannot be dropped.
    Granted,
    Picked,
    Open,
    Closed,
}

/// How the reader changes a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adjust {
    /// Known or not known: one tap switches it.
    Toggle,
    /// Bought in steps, with a minus and a plus.
    Steps,
}

/// A change the reader asks for. Each number is a position in the matching [`View`] list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    NextChoice(usize),
    RaiseScore(usize),
    LowerScore(usize),
    ToggleSkill(usize),
    RaiseSkill(usize),
    LowerSkill(usize),
}

/// One answer on a form: text or a whole number.
pub struct Answer(String);

impl From<&str> for Answer {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}

impl From<&String> for Answer {
    fn from(text: &String) -> Self {
        Self(text.clone())
    }
}

impl From<String> for Answer {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl From<i32> for Answer {
    fn from(number: i32) -> Self {
        Self(number.to_string())
    }
}

/// Answers for a PDF form, by field name. Spaces and capitals in field names do not matter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Form {
    pub text: Vec<(String, String)>,
    pub ticks: Vec<String>,
}

impl Form {
    pub fn put(&mut self, field: impl Into<String>, value: impl Into<Answer>) {
        self.text.push((field.into(), value.into().0));
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SheetError {
    #[error("the story has no variable `{0}`")]
    Missing(&'static str),
    #[error("`{value}` is not a {what} this game knows")]
    Unknown { what: &'static str, value: String },
}
