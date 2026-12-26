//! Plays the shipped story to its end and fills in a sheet.

use std::{error::Error, fs, path::Path};

use inkstage_sheet::{FormError, Sheet, fill_in, systems};
use inkstage_story::{Direction, Narrator, Script};
use lopdf::{Dictionary, Document, Object, Stream, decode_text_string, dictionary};

type TestResult = Result<(), Box<dyn Error>>;

const NAME: &str = "Zoë (the Bold)";

fn assets() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Always takes the same choice, or the last one if there are fewer.
fn play(choice: usize) -> Result<Box<dyn Sheet>, Box<dyn Error>> {
    let script = Script::open(&assets().join("story/main.ink"))?;
    let mut narrator = Narrator::new(&script)?;
    loop {
        while let Some(line) = narrator.next_line()? {
            for direction in line.directions {
                match direction {
                    Direction::Ask(variable) => narrator.answer(&variable, NAME)?,
                    Direction::Sheet => {
                        let system =
                            systems::find(&narrator.variable("system").ok_or("no system")?)?;
                        return Ok(system.create(&|name| narrator.variable(name))?);
                    }
                    _ => {}
                }
            }
        }
        let last = narrator
            .choices()
            .len()
            .checked_sub(1)
            .ok_or("the story made no sheet")?;
        narrator.choose(choice.min(last))?;
    }
}

/// A tiny form with the official sheet's oddly spaced names.
fn small_form() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut document = Document::with_version("1.5");
    let mut fields: Vec<Object> = Vec::new();
    for name in ["CharacterName", "Race ", "DEXmod ", "Backstory"] {
        let flags = if name == "Backstory" { 1 << 12 } else { 0 };
        fields.push(
            document
                .add_object(dictionary! {
                    "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "Ff" => flags,
                    "T" => Object::string_literal(name),
                    "Rect" => vec![10.into(), 10.into(), 210.into(), 60.into()],
                })
                .into(),
        );
    }
    let look = document.add_object(Stream::new(Dictionary::new(), Vec::new()));
    fields.push(
        document
            .add_object(dictionary! {
                "Type" => "Annot", "Subtype" => "Widget", "FT" => "Btn",
                "T" => Object::string_literal("Check Box 11"),
                "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()],
                "AS" => "Off",
                "AP" => dictionary! { "N" => dictionary! { "Off" => look, "Ticked" => look } },
            })
            .into(),
    );
    let page = document.new_object_id();
    let pages = document.add_object(dictionary! {
        "Type" => "Pages", "Count" => 1, "Kids" => vec![page.into()],
    });
    document.set_object(
        page,
        dictionary! {
            "Type" => "Page", "Parent" => pages, "Annots" => fields.clone(),
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        },
    );
    let catalog = document.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => pages,
        "AcroForm" => dictionary! { "Fields" => fields },
    });
    document.trailer.set("Root", catalog);
    let mut pdf = Vec::new();
    document.save_to(&mut pdf)?;
    Ok(pdf)
}

fn field<'a>(document: &'a Document, name: &str) -> Option<&'a Dictionary> {
    document
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .find(|field| {
            field
                .get(b"T")
                .is_ok_and(|t| decode_text_string(t).is_ok_and(|t| t == name))
        })
}

#[test]
fn answers_land_in_the_right_boxes() -> TestResult {
    let hero = play(0)?;
    let filled = fill_in(&small_form()?, &hero.form())?;
    let document = Document::load_mem(&filled.pdf)?;
    let text = |name: &str| -> Result<String, Box<dyn Error>> {
        Ok(decode_text_string(
            field(&document, name).ok_or("no field")?.get(b"V")?,
        )?)
    };
    assert_eq!(text("Race ")?, "Human");
    assert_eq!(text("DEXmod ")?, "+2");
    assert!(text("Backstory")?.contains("army camp"));
    let tick = field(&document, "Check Box 11").ok_or("no box")?;
    assert_eq!(tick.get(b"AS")?.as_name()?, b"Ticked");
    // This form is tiny, so plenty of answers have nowhere to go, and that gets reported.
    assert!(filled.missing.contains(&"HPMax".to_owned()));
    Ok(())
}

#[test]
fn typed_names_survive() -> TestResult {
    let hero = play(2)?;
    assert_eq!(hero.name(), NAME);
    let filled = fill_in(&small_form()?, &hero.form())?;
    let document = Document::load_mem(&filled.pdf)?;
    let name = field(&document, "CharacterName").ok_or("no field")?;
    assert_eq!(decode_text_string(name.get(b"V")?)?, NAME);
    Ok(())
}

#[test]
fn other_files_are_refused() -> TestResult {
    let hero = play(0)?;
    assert!(matches!(
        fill_in(b"not a pdf", &hero.form()),
        Err(FormError::Pdf(_))
    ));
    Ok(())
}

/// Only runs once you have saved the official sheet in place (see the README).
#[test]
fn the_official_sheet_has_every_field() -> TestResult {
    let path = assets().join("sheet/5E_CharacterSheet_Fillable.pdf");
    let Ok(template) = fs::read(&path) else {
        eprintln!("skipped: {} is not there", path.display());
        return Ok(());
    };
    for choice in 0..5 {
        let filled = fill_in(&template, &play(choice)?.form())?;
        assert!(
            filled.missing.is_empty(),
            "missing fields: {:?}",
            filled.missing
        );
    }
    Ok(())
}
