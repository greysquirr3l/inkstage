//! The printed page: panel border, captions, balloons, choices and the character card.

use bevy::{
    picking::{events::PointerClick, hover::Hovered},
    prelude::*,
};
use inkstage_story::{Direction, Effect};

use crate::{
    Phase,
    assets::ActorAsset,
    director::{Advance, Beat, Cue, Director, Pick},
    stage::Stage,
};

pub const INK: Color = Color::srgb(0.08, 0.06, 0.1);
pub const PAPER: Color = Color::srgb(0.96, 0.93, 0.85);
pub const BALLOON: Color = Color::srgb(1.0, 0.995, 0.97);
const NARRATION: Color = Color::srgb(0.99, 0.87, 0.5);
pub const HIGHLIGHT: Color = Color::srgb(1.0, 0.8, 0.25);
pub const NAME_TAG: Color = Color::srgb(0.78, 0.2, 0.2);

const NUMBER_KEYS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, lay_out_page)
        .add_observer(pick_with_pointer)
        .add_observer(close_app)
        .add_systems(Update, (read_keys, read_taps).in_set(Phase::Input))
        .add_systems(
            Update,
            (
                scale_page,
                draw_curtain,
                draw_flash,
                draw_caption,
                draw_choices,
                draw_card,
                highlight_choice,
                highlight_close,
            )
                .in_set(Phase::Draw),
        );
}

#[derive(Resource)]
pub struct Lettering {
    title: Handle<Font>,
    body: Handle<Font>,
}

impl Lettering {
    pub fn title(&self, size: f32) -> TextFont {
        TextFont {
            font: self.title.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }

    pub fn body(&self, size: f32) -> TextFont {
        TextFont {
            font: self.body.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        }
    }
}

#[derive(Component)]
struct CurtainPanel;
#[derive(Component)]
struct FlashPanel(f32);
#[derive(Component)]
struct CaptionBox;
#[derive(Component)]
struct NameTag;
#[derive(Component)]
struct NameText;
#[derive(Component)]
struct Lettered;
#[derive(Component)]
struct Unlettered;
#[derive(Component)]
struct MoreMark;
#[derive(Component)]
struct ChoiceList;
#[derive(Component)]
struct Choice(usize);
#[derive(Component)]
struct CardPanel;
#[derive(Component)]
struct CloseButton;

fn full_page() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

fn lay_out_page(mut commands: Commands, assets: Res<AssetServer>) {
    let fonts = Lettering {
        title: assets.load("fonts/Bangers-Regular.ttf"),
        body: assets.load("fonts/ComicNeue-Bold.ttf"),
    };
    commands.spawn((
        CurtainPanel,
        full_page(),
        BackgroundColor(INK),
        GlobalZIndex(1),
    ));
    commands.spawn((
        FlashPanel(0.0),
        full_page(),
        BackgroundColor(Color::NONE),
        GlobalZIndex(2),
        Pickable::IGNORE,
    ));
    // Paper margin with an inked line inside it, like a comic panel.
    commands.spawn((
        Node {
            border: UiRect::all(px(14)),
            ..full_page()
        },
        BorderColor::all(PAPER),
        GlobalZIndex(3),
        Pickable::IGNORE,
        children![(
            Node {
                border: UiRect::all(px(5)),
                ..full_page()
            },
            BorderColor::all(INK),
            Pickable::IGNORE,
        )],
    ));
    commands.spawn((
        CardPanel,
        Node {
            position_type: PositionType::Absolute,
            top: px(44),
            left: px(44),
            width: percent(82),
            max_width: px(640),
            flex_direction: FlexDirection::Column,
            row_gap: px(10),
            padding: UiRect::axes(px(30), px(22)),
            border: UiRect::all(px(5)),
            ..default()
        },
        BackgroundColor(PAPER),
        BorderColor::all(INK),
        GlobalZIndex(4),
        Visibility::Hidden,
    ));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(34),
                width: percent(100),
                padding: UiRect::horizontal(px(36)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(12),
                ..default()
            },
            GlobalZIndex(5),
            Pickable::IGNORE,
        ))
        .with_children(|page| {
            page.spawn(caption_box(&fonts));
            page.spawn((
                ChoiceList,
                Node {
                    width: percent(100),
                    max_width: px(1080),
                    // Two columns where there is room, one on a phone held upright.
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: px(8),
                    column_gap: px(8),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        });
    // A browser tab has its own way to close.
    if cfg!(not(target_family = "wasm")) {
        commands.spawn(close_button(&fonts));
    }
    commands.insert_resource(fonts);
}

/// Sits above everything, the review page included.
fn close_button(fonts: &Lettering) -> impl Bundle {
    (
        CloseButton,
        Hovered::default(),
        Node {
            position_type: PositionType::Absolute,
            top: px(46),
            right: px(46),
            width: px(36),
            height: px(36),
            border: UiRect::all(px(3)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(BALLOON),
        BorderColor::all(INK),
        GlobalZIndex(8),
        children![(
            Text::new("X"),
            fonts.title(24.0),
            TextColor(INK),
            Pickable::IGNORE,
        )],
    )
}

fn close_app(
    click: On<PointerClick>,
    buttons: Query<(), With<CloseButton>>,
    mut exit: MessageWriter<AppExit>,
) {
    if buttons.contains(click.entity) {
        exit.write(AppExit::Success);
    }
}

fn highlight_close(
    mut buttons: Query<(&Hovered, &mut BackgroundColor), (With<CloseButton>, Changed<Hovered>)>,
) {
    for (hovered, mut colour) in &mut buttons {
        colour.0 = if hovered.get() { HIGHLIGHT } else { BALLOON };
    }
}

fn caption_box(fonts: &Lettering) -> impl Bundle {
    (
        CaptionBox,
        Node {
            width: percent(100),
            max_width: px(900),
            padding: UiRect::axes(px(26), px(18)),
            border: UiRect::all(px(4)),
            border_radius: BorderRadius::all(px(18)),
            ..default()
        },
        BackgroundColor(BALLOON),
        BorderColor::all(INK),
        Visibility::Hidden,
        children![
            (
                NameTag,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-24),
                    left: px(22),
                    padding: UiRect::axes(px(14), px(3)),
                    border: UiRect::all(px(4)),
                    ..default()
                },
                BackgroundColor(NAME_TAG),
                BorderColor::all(INK),
                children![(
                    NameText,
                    Text::default(),
                    fonts.title(24.0),
                    TextColor(BALLOON)
                )],
            ),
            (
                Lettered,
                Text::default(),
                fonts.body(25.0),
                TextColor(INK),
                // Unlettered text takes up room from the start, so words never jump lines.
                children![(
                    Unlettered,
                    TextSpan::default(),
                    fonts.body(25.0),
                    TextColor(Color::NONE),
                )],
            ),
            (
                MoreMark,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(16),
                    bottom: px(6),
                    ..default()
                },
                Text::new(">>"),
                fonts.title(22.0),
                TextColor(NAME_TAG),
            ),
        ],
    )
}

fn read_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut advance: MessageWriter<Advance>,
    mut pick: MessageWriter<Pick>,
) {
    if keys.any_just_pressed([KeyCode::Space, KeyCode::Enter]) {
        advance.write(Advance);
    }
    if let Some(number) = NUMBER_KEYS.iter().position(|&key| keys.just_pressed(key)) {
        pick.write(Pick(number));
    }
}

fn read_taps(
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut advance: MessageWriter<Advance>,
) {
    if mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed() {
        advance.write(Advance);
    }
}

/// Listens for the click itself: Bevy's button widget misses taps shorter than a frame.
fn pick_with_pointer(
    click: On<PointerClick>,
    choices: Query<&Choice>,
    mut pick: MessageWriter<Pick>,
) {
    if let Ok(choice) = choices.get(click.entity) {
        pick.write(Pick(choice.0));
    }
}

/// Keeps lettering readable from phones to large monitors.
fn scale_page(window: Single<&Window>, mut scale: ResMut<UiScale>) {
    let wanted = (window.width().min(window.height()) / 720.0).clamp(0.62, 2.5);
    if (scale.0 - wanted).abs() > 0.001 {
        scale.0 = wanted;
    }
}

fn draw_curtain(stage: Res<Stage>, mut curtain: Single<&mut Node, With<CurtainPanel>>) {
    let left = percent(stage.curtain_left());
    if curtain.left != left {
        curtain.left = left;
    }
}

fn draw_flash(
    time: Res<Time>,
    mut cues: MessageReader<Cue>,
    panel: Single<(&mut FlashPanel, &mut BackgroundColor)>,
) {
    let (mut flash, mut colour) = panel.into_inner();
    if cues.read().any(|cue| cue.0 == Direction::Fx(Effect::Flash)) {
        flash.0 = 1.0;
    }
    if flash.0 > 0.0 {
        flash.0 = time.delta_secs().mul_add(-2.0, flash.0).max(0.0);
        colour.0 = Color::WHITE.with_alpha(flash.0);
    }
}

fn draw_caption(
    director: Res<Director>,
    sheets: Res<Assets<ActorAsset>>,
    assets: Res<AssetServer>,
    caption: Single<
        (&mut Visibility, &mut BackgroundColor, &mut Node),
        (With<CaptionBox>, Without<NameTag>, Without<MoreMark>),
    >,
    mut tag: Single<&mut Visibility, (With<NameTag>, Without<MoreMark>)>,
    mut more: Single<&mut Visibility, With<MoreMark>>,
    mut name: Single<&mut Text, (With<NameText>, Without<Lettered>)>,
    mut shown: Single<&mut Text, With<Lettered>>,
    mut hidden: Single<&mut TextSpan, With<Unlettered>>,
) {
    let (mut visibility, mut colour, mut node) = caption.into_inner();
    let visible = director.has_caption() && !director.line.text.is_empty();
    *visibility = if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    more.set_if_neq(if visible && director.beat == Beat::Waiting {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });

    let (lettered, unlettered) = director.lettering();
    if shown.0 != lettered || hidden.0 != unlettered {
        lettered.clone_into(&mut shown.0);
        unlettered.clone_into(&mut hidden.0);
    }

    let speaker = director.line.speaker.as_ref();
    colour.0 = if speaker.is_some() {
        BALLOON
    } else {
        NARRATION
    };
    // Speech gets a rounded balloon, narration a square caption.
    node.border_radius = BorderRadius::all(px(if speaker.is_some() { 18 } else { 0 }));
    tag.set_if_neq(if visible && speaker.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if let Some(id) = speaker {
        let sheet = assets
            .get_handle::<ActorAsset>(crate::assets::actor_path(id))
            .and_then(|handle| sheets.get(&handle));
        let title = sheet.map_or_else(|| id.as_str(), |sheet| sheet.spec.name.as_str());
        if name.0 != title {
            title.clone_into(&mut name.0);
        }
    }
}

fn draw_choices(
    director: Res<Director>,
    fonts: Res<Lettering>,
    list: Single<Entity, With<ChoiceList>>,
    mut drawn: Local<Vec<String>>,
    mut commands: Commands,
) {
    let wanted = match director.beat {
        Beat::Choosing => director.choices.clone(),
        Beat::Ended => vec!["Tell it again".to_owned()],
        _ => Vec::new(),
    };
    if *drawn == wanted {
        return;
    }
    commands
        .entity(*list)
        .despawn_children()
        .with_children(|list| {
            for (index, text) in wanted.iter().enumerate() {
                list.spawn((
                    Choice(index),
                    Hovered::default(),
                    Node {
                        flex_basis: percent(45),
                        flex_grow: 1.0,
                        min_width: px(400),
                        padding: UiRect::axes(px(18), px(8)),
                        border: UiRect::all(px(4)),
                        column_gap: px(14),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(BALLOON),
                    BorderColor::all(INK),
                    children![
                        (
                            Text::new((index + 1).to_string()),
                            fonts.title(24.0),
                            TextColor(NAME_TAG),
                            Pickable::IGNORE,
                        ),
                        (
                            Text::new(text.clone()),
                            fonts.body(22.0),
                            TextColor(INK),
                            Pickable::IGNORE,
                        ),
                    ],
                ));
            }
        });
    *drawn = wanted;
}

fn highlight_choice(
    mut choices: Query<(&Hovered, &mut BackgroundColor), (With<Choice>, Changed<Hovered>)>,
) {
    for (hovered, mut colour) in &mut choices {
        colour.0 = if hovered.get() { HIGHLIGHT } else { BALLOON };
    }
}

fn draw_card(
    director: Res<Director>,
    fonts: Res<Lettering>,
    card: Single<(Entity, &mut Visibility), With<CardPanel>>,
    mut drawn: Local<Vec<String>>,
    mut commands: Commands,
) {
    if *drawn == director.card {
        return;
    }
    drawn.clone_from(&director.card);
    let (card, mut visibility) = card.into_inner();
    *visibility = if drawn.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    commands
        .entity(card)
        .despawn_children()
        .with_children(|card| {
            for (index, line) in drawn.iter().enumerate() {
                let font = if index == 0 {
                    fonts.title(46.0)
                } else {
                    fonts.body(22.0)
                };
                card.spawn((Text::new(line.clone()), font, TextColor(INK)));
            }
        });
}
