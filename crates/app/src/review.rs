//! The two places where the reader does more than choose: typing a name, and changing their
//! character before the sheet is written.

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::{MouseScrollUnit, MouseWheel},
    },
    picking::{
        events::{PointerClick, PointerDrag, PointerPress},
        hover::Hovered,
    },
    prelude::*,
};
use inkstage_sheet::{Adjust, Edit, Score, Skill, Standing, View};

use crate::{
    Phase,
    director::{Answer, Approve, Beat, Director},
    page::{BALLOON, HIGHLIGHT, INK, Lettering, NAME_TAG, PAPER},
};

const LONGEST_ANSWER: usize = 28;
/// How far one notch of the mouse wheel scrolls the review page.
const NOTCH: f32 = 60.0;
/// A finger that moves further than this is scrolling, not tapping.
const TAP_WOBBLE: f32 = 8.0;
const FADED: Color = Color::srgb(0.46, 0.43, 0.4);
const TRAINED: Color = Color::srgb(0.75, 0.88, 0.72);
const GRANTED: Color = Color::srgb(0.85, 0.82, 0.74);

pub fn plugin(app: &mut App) {
    app.init_resource::<Typed>()
        .init_resource::<Note>()
        .init_resource::<Scroll>()
        .add_observer(press)
        .add_observer(touch_down)
        .add_observer(drag_review)
        .add_systems(Update, type_answer.in_set(Phase::Input))
        .add_systems(
            Update,
            (draw_question, draw_review, scroll_review, highlight)
                .chain()
                .in_set(Phase::Draw),
        );
}

#[derive(Resource, Default)]
struct Typed(String);

/// What the last change did, in words.
#[derive(Resource, Default)]
struct Note(String);

/// How far down the review page is. Kept here because every change redraws the page.
#[derive(Resource, Default)]
struct Scroll {
    down: f32,
    /// The current press has turned into a drag, so letting go is not a tap.
    dragging: bool,
}

#[derive(Component, Clone, Copy)]
enum Control {
    Edit(Edit),
    /// Accept the character, or the typed answer.
    Done,
}

#[derive(Component)]
struct QuestionBox;
#[derive(Component)]
struct TypedText;
#[derive(Component)]
struct ReviewPage;
/// The part of the review page that scrolls, between the name and the button.
#[derive(Component)]
struct ReviewBody;
/// The colour a control goes back to when the pointer leaves.
#[derive(Component)]
struct Resting(Color);

fn type_answer(
    mut keys: MessageReader<KeyboardInput>,
    director: Res<Director>,
    mut typed: ResMut<Typed>,
    mut answer: MessageWriter<Answer>,
) {
    if director.beat != Beat::Asking {
        keys.clear();
        return;
    }
    for key in keys.read().filter(|key| key.state == ButtonState::Pressed) {
        match &key.logical_key {
            Key::Enter => send(&mut typed, &mut answer),
            Key::Backspace => {
                typed.0.pop();
            }
            Key::Space => typed.0.push(' '),
            Key::Character(text) => typed.0.extend(text.chars().filter(|c| !c.is_control())),
            _ => {}
        }
        if let Some((end, _)) = typed.0.char_indices().nth(LONGEST_ANSWER) {
            typed.0.truncate(end);
        }
    }
}

/// An empty answer is not an answer, so it stays put.
fn send(typed: &mut Typed, answer: &mut MessageWriter<Answer>) {
    if !typed.0.trim().is_empty() {
        answer.write(Answer(std::mem::take(&mut typed.0).trim().to_owned()));
    }
}

fn press(
    click: On<PointerClick>,
    controls: Query<&Control>,
    mut director: ResMut<Director>,
    (mut note, scroll): (ResMut<Note>, Res<Scroll>),
    mut typed: ResMut<Typed>,
    mut answer: MessageWriter<Answer>,
    mut approve: MessageWriter<Approve>,
) {
    let Ok(control) = controls.get(click.entity) else {
        return;
    };
    if scroll.dragging {
        return;
    }
    match (control, director.beat) {
        (Control::Done, Beat::Asking) => send(&mut typed, &mut answer),
        (Control::Done, Beat::Reviewing) => {
            if let Some(hero) = director.hero.as_mut() {
                hero.sheet.finish();
            }
            note.0.clear();
            approve.write(Approve);
        }
        (Control::Edit(edit), Beat::Reviewing) => {
            if let Some(hero) = director.hero.as_mut() {
                note.0 = hero.sheet.edit(*edit);
            }
        }
        _ => {}
    }
}

fn touch_down(_: On<PointerPress>, mut scroll: ResMut<Scroll>) {
    scroll.dragging = false;
}

fn drag_review(
    drag: On<PointerDrag>,
    bodies: Query<(), With<ReviewBody>>,
    scale: Res<UiScale>,
    mut scroll: ResMut<Scroll>,
) {
    if bodies.contains(drag.entity) {
        scroll.down -= drag.delta.y / scale.0;
        scroll.dragging |= drag.distance.length() > TAP_WOBBLE;
    }
}

fn scroll_review(
    mut wheel: MessageReader<MouseWheel>,
    scale: Res<UiScale>,
    mut scroll: ResMut<Scroll>,
    body: Option<Single<(&ComputedNode, &mut ScrollPosition), With<ReviewBody>>>,
) {
    let Some(body) = body else {
        wheel.clear();
        return;
    };
    let (node, mut position) = body.into_inner();
    for turn in wheel.read() {
        scroll.down -= match turn.unit {
            MouseScrollUnit::Line => turn.y * NOTCH,
            MouseScrollUnit::Pixel => turn.y / scale.0,
        };
    }
    // A page drawn this frame has not been measured yet.
    if node.size.y > 0.0 {
        let hidden = (node.content_size.y - node.size.y) * node.inverse_scale_factor;
        scroll.down = scroll.down.clamp(0.0, hidden.max(0.0));
    }
    if (position.0.y - scroll.down).abs() > 0.01 {
        position.0.y = scroll.down;
    }
}

fn highlight(mut controls: Query<(&Hovered, &Resting, &mut BackgroundColor), Changed<Hovered>>) {
    for (hovered, resting, mut colour) in &mut controls {
        colour.0 = if hovered.get() { HIGHLIGHT } else { resting.0 };
    }
}

/// Something to press. Give it children for its label.
fn control(control: Control, colour: Color, node: Node) -> impl Bundle {
    (
        control,
        Hovered::default(),
        Resting(colour),
        BackgroundColor(colour),
        BorderColor::all(INK),
        Node {
            border: UiRect::all(px(3)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..node
        },
    )
}

fn words(text: impl Into<String>, font: TextFont, colour: Color) -> impl Bundle {
    (Text::new(text), font, TextColor(colour), Pickable::IGNORE)
}

fn draw_question(
    director: Res<Director>,
    typed: Res<Typed>,
    fonts: Res<Lettering>,
    mut commands: Commands,
    question: Query<Entity, With<QuestionBox>>,
    mut text: Query<&mut Text, With<TypedText>>,
) {
    let asking = director.beat == Beat::Asking;
    if !asking {
        for question in &question {
            commands.entity(question).despawn();
        }
        return;
    }
    if question.is_empty() {
        commands
            .spawn((
                QuestionBox,
                Node {
                    position_type: PositionType::Absolute,
                    top: percent(8),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    column_gap: px(10),
                    ..default()
                },
                GlobalZIndex(6),
                Pickable::IGNORE,
            ))
            .with_children(|row| {
                row.spawn((
                    Node {
                        width: percent(52),
                        max_width: px(520),
                        padding: UiRect::axes(px(18), px(10)),
                        border: UiRect::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(PAPER),
                    BorderColor::all(INK),
                    children![(
                        TypedText,
                        Text::default(),
                        fonts.title(32.0),
                        TextColor(INK)
                    )],
                ));
                let node = Node {
                    padding: UiRect::axes(px(20), px(10)),
                    ..default()
                };
                row.spawn(control(Control::Done, HIGHLIGHT, node))
                    .with_children(|button| {
                        button.spawn(words("That's me", fonts.title(28.0), INK));
                    });
            });
    }
    for mut text in &mut text {
        let wanted = format!("{}_", typed.0);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

fn draw_review(
    director: Res<Director>,
    note: Res<Note>,
    fonts: Res<Lettering>,
    window: Single<&Window>,
    mut scroll: ResMut<Scroll>,
    mut commands: Commands,
    page: Query<Entity, With<ReviewPage>>,
    mut was_upright: Local<bool>,
) {
    let hero = director
        .hero
        .as_ref()
        .filter(|_| director.beat == Beat::Reviewing);
    let Some(hero) = hero else {
        for page in &page {
            commands.entity(page).despawn();
        }
        return;
    };
    let upright = window.height() > window.width();
    let turned = *was_upright != upright;
    let unseen = page.iter().next().is_none();
    if !(unseen || turned || note.is_changed()) {
        return;
    }
    *was_upright = upright;
    if unseen {
        scroll.down = 0.0;
    }
    for page in &page {
        commands.entity(page).despawn();
    }
    let view = hero.sheet.view();
    commands
        .spawn((
            ReviewPage,
            Node {
                position_type: PositionType::Absolute,
                left: px(34),
                right: px(34),
                top: px(30),
                bottom: px(30),
                padding: UiRect::all(px(if upright { 14 } else { 22 })),
                border: UiRect::all(px(5)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: px(8),
                ..default()
            },
            BackgroundColor(PAPER),
            BorderColor::all(INK),
            GlobalZIndex(7),
        ))
        .with_children(|page| {
            page.spawn(words(hero.sheet.name(), fonts.title(40.0), INK));
            page.spawn((
                ReviewBody,
                ScrollPosition(Vec2::new(0.0, scroll.down)),
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_height: px(0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ))
            .with_children(|body| {
                body.spawn(Node {
                    flex_direction: if upright {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    },
                    flex_shrink: 0.0,
                    column_gap: px(28),
                    row_gap: px(12),
                    ..default()
                })
                .with_children(|columns| {
                    let column = || Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        flex_basis: if upright { auto() } else { percent(50) },
                        row_gap: px(5),
                        ..default()
                    };
                    columns
                        .spawn(column())
                        .with_children(|left| who_you_are(left, &view, &fonts));
                    columns
                        .spawn(column())
                        .with_children(|right| what_you_know(right, &view, &fonts));
                });
            });
            footer(page, &note.0, &fonts);
        });
}

fn who_you_are(column: &mut ChildSpawnerCommands, view: &View, fonts: &Lettering) {
    for (at, choice) in view.choices.iter().enumerate() {
        let node = Node {
            padding: UiRect::axes(px(12), px(5)),
            column_gap: px(10),
            ..default()
        };
        column
            .spawn(control(Control::Edit(Edit::NextChoice(at)), BALLOON, node))
            .with_children(|row| {
                row.spawn((
                    words(choice.label, fonts.body(17.0), FADED),
                    Node {
                        width: px(110),
                        ..default()
                    },
                ));
                row.spawn((
                    words(choice.value, fonts.body(20.0), INK),
                    Node {
                        flex_grow: 1.0,
                        ..default()
                    },
                ));
                row.spawn(words("change >", fonts.body(15.0), NAME_TAG));
            });
    }
    column.spawn(words(
        view.scores_heading.clone(),
        fonts.body(16.0),
        NAME_TAG,
    ));
    for (at, score) in view.scores.iter().enumerate() {
        score_row(column, at, score, fonts);
    }
}

fn score_row(column: &mut ChildSpawnerCommands, at: usize, score: &Score, fonts: &Lettering) {
    column
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(10),
            ..default()
        })
        .with_children(|line| {
            line.spawn((
                words(score.label, fonts.title(24.0), INK),
                Node {
                    width: px(56),
                    ..default()
                },
            ));
            step(line, Edit::LowerScore(at), "-", fonts);
            line.spawn((
                words(score.value.clone(), fonts.title(28.0), INK),
                TextLayout::justify(Justify::Center),
                Node {
                    width: px(44),
                    ..default()
                },
            ));
            step(line, Edit::RaiseScore(at), "+", fonts);
            line.spawn((
                words(score.derived.clone(), fonts.title(26.0), NAME_TAG),
                Node {
                    min_width: px(44),
                    ..default()
                },
            ));
            line.spawn(words(score.note.clone(), fonts.body(15.0), FADED));
        });
}

/// A small square button marked plus or minus.
fn step(line: &mut ChildSpawnerCommands, edit: Edit, sign: &str, fonts: &Lettering) {
    let square = Node {
        width: px(44),
        height: px(36),
        ..default()
    };
    line.spawn(control(Control::Edit(edit), BALLOON, square))
        .with_children(|button| {
            button.spawn(words(sign, fonts.title(26.0), INK));
        });
}

fn what_you_know(column: &mut ChildSpawnerCommands, view: &View, fonts: &Lettering) {
    column.spawn(words(
        view.skills_heading.clone(),
        fonts.body(16.0),
        NAME_TAG,
    ));
    column
        .spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(6),
            row_gap: px(5),
            ..default()
        })
        .with_children(|grid| {
            for (at, skill) in view.skills.iter().enumerate() {
                skill_row(grid, at, skill, fonts);
            }
        });
    for line in &view.summary {
        column.spawn(words(line.clone(), fonts.body(18.0), INK));
    }
}

fn skill_row(grid: &mut ChildSpawnerCommands, at: usize, skill: &Skill, fonts: &Lettering) {
    let (paper, ink) = match skill.standing {
        Standing::Granted => (GRANTED, INK),
        Standing::Picked => (TRAINED, INK),
        Standing::Open => (BALLOON, INK),
        Standing::Closed => (PAPER, FADED),
    };
    let node = Node {
        flex_basis: percent(46),
        flex_grow: 1.0,
        align_items: AlignItems::Center,
        column_gap: px(6),
        padding: UiRect::axes(px(10), px(3)),
        ..default()
    };
    let label = |row: &mut ChildSpawnerCommands| {
        row.spawn((
            words(skill.name, fonts.body(17.0), ink),
            Node {
                flex_grow: 1.0,
                ..default()
            },
        ));
    };
    let value = |row: &mut ChildSpawnerCommands| {
        row.spawn(words(skill.value.clone(), fonts.body(17.0), ink));
    };
    match skill.adjust {
        Adjust::Toggle => {
            grid.spawn(control(Control::Edit(Edit::ToggleSkill(at)), paper, node))
                .with_children(|row| {
                    label(row);
                    value(row);
                });
        }
        Adjust::Steps => {
            grid.spawn((node, BackgroundColor(paper)))
                .with_children(|row| {
                    label(row);
                    step(row, Edit::LowerSkill(at), "-", fonts);
                    value(row);
                    step(row, Edit::RaiseSkill(at), "+", fonts);
                });
        }
    }
}

fn footer(page: &mut ChildSpawnerCommands, note: &str, fonts: &Lettering) {
    page.spawn(Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        column_gap: px(16),
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            words(note, fonts.body(18.0), NAME_TAG),
            Node {
                flex_shrink: 1.0,
                flex_grow: 1.0,
                flex_basis: px(0),
                ..default()
            },
        ));
        let shape = Node {
            padding: UiRect::axes(px(24), px(8)),
            ..default()
        };
        row.spawn(control(Control::Done, HIGHLIGHT, shape))
            .with_children(|button| {
                button.spawn(words("That's me", fonts.title(28.0), INK));
            });
    });
}
