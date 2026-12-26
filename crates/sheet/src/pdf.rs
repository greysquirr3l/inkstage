//! Fills in an `AcroForm`, and draws each answer so that every PDF viewer shows it.

use std::collections::BTreeSet;

use lopdf::{
    Dictionary, Document, Object, ObjectId, Stream, decode_text_string, dictionary, text_string,
};

use crate::Form;

const FONT: &str = "InkstageHelv";
const PADDING: f32 = 2.0;
const LARGEST_LINE: f32 = 12.0;
const LARGEST_PARAGRAPH: f32 = 9.0;
const SMALLEST: f32 = 4.0;
const LINE_SPACING: f32 = 1.15;
/// The form flag that marks a box as holding several lines.
const MULTILINE: i64 = 1 << 12;
/// How far to follow a field's parents before calling the file broken.
const DEEPEST_FIELD: usize = 16;

/// A finished sheet.
pub struct Filled {
    pub pdf: Vec<u8>,
    /// Fields the PDF did not have. Empty when the module matches its sheet.
    pub missing: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum FormError {
    #[error("the character sheet could not be read as a PDF: {0}")]
    Pdf(#[from] lopdf::Error),
    #[error("the finished sheet could not be written: {0}")]
    Write(#[from] std::io::Error),
    #[error("that PDF has no form fields. Use the form-fillable sheet")]
    NoForm,
}

/// Writes `form` into a copy of a form-fillable PDF.
pub fn fill_in(template: &[u8], form: &Form) -> Result<Filled, FormError> {
    let mut document = Document::load_mem(template)?;
    if document.is_encrypted() {
        document.decrypt("")?;
    }
    let fields = named_fields(&document);
    if fields.is_empty() {
        return Err(FormError::NoForm);
    }
    let font = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    prepare_form(&mut document, font)?;

    let mut missing = BTreeSet::new();
    let find = |name: &str| {
        let key = simplify(name);
        fields
            .iter()
            .filter(move |(field, _)| *field == key)
            .map(|(_, id)| *id)
    };
    for (name, value) in &form.text {
        let ids: Vec<_> = find(name).collect();
        if ids.is_empty() {
            missing.insert(name.clone());
        }
        for id in ids {
            write_text(&mut document, id, value, font)?;
        }
    }
    for name in &form.ticks {
        let ids: Vec<_> = find(name).collect();
        if ids.is_empty() {
            missing.insert(name.clone());
        }
        for id in ids {
            tick(&mut document, id)?;
        }
    }
    let mut pdf = Vec::new();
    document.save_to(&mut pdf)?;
    Ok(Filled {
        pdf,
        missing: missing.into_iter().collect(),
    })
}

/// Publishers' field names have stray spaces, as in `Race ` and `SpellSaveDC  2`.
fn simplify(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn named_fields(document: &Document) -> Vec<(String, ObjectId)> {
    document
        .objects
        .iter()
        .filter_map(|(id, object)| {
            let field = object.as_dict().ok()?;
            field.get(b"T").ok()?;
            inherited(document, field, b"FT")?;
            Some((simplify(&full_name(document, field)), *id))
        })
        .collect()
}

fn full_name(document: &Document, field: &Dictionary) -> String {
    let mut full = String::new();
    for part in lineage(document, field).into_iter().rev() {
        if let Some(name) = part.get(b"T").ok().and_then(|t| decode_text_string(t).ok()) {
            if !full.is_empty() {
                full.push('.');
            }
            full.push_str(&name);
        }
    }
    full
}

/// A field followed by its parents.
fn lineage<'a>(document: &'a Document, field: &'a Dictionary) -> Vec<&'a Dictionary> {
    let parent = |field: &&'a Dictionary| {
        document
            .get_dictionary(field.get(b"Parent").ok()?.as_reference().ok()?)
            .ok()
    };
    std::iter::successors(Some(field), parent)
        .take(DEEPEST_FIELD)
        .collect()
}

fn inherited(document: &Document, field: &Dictionary, key: &[u8]) -> Option<Object> {
    let value = lineage(document, field)
        .into_iter()
        .find_map(|f| f.get(key).ok())?;
    document
        .dereference(value)
        .ok()
        .map(|(_, value)| value.clone())
}

/// Lets viewers find our font, and stops them redrawing what we have drawn.
fn prepare_form(document: &mut Document, font: ObjectId) -> Result<(), FormError> {
    let entry = document
        .catalog()?
        .get(b"AcroForm")
        .map_err(|_| FormError::NoForm)?
        .clone();
    let mut form = document.dereference(&entry)?.1.as_dict()?.clone();
    form.remove(b"XFA");
    form.remove(b"NeedAppearances");

    let mut resources = child(document, &form, b"DR");
    let mut fonts = child(document, &resources, b"Font");
    fonts.set(FONT, font);
    resources.set("Font", fonts);
    form.set("DR", resources);

    match entry.as_reference() {
        Ok(id) => *document.get_object_mut(id)? = form.into(),
        Err(_) => document.catalog_mut()?.set("AcroForm", form),
    }
    Ok(())
}

fn child(document: &Document, parent: &Dictionary, key: &[u8]) -> Dictionary {
    parent
        .get(key)
        .and_then(|value| document.dereference(value))
        .and_then(|(_, value)| value.as_dict())
        .cloned()
        .unwrap_or_default()
}

/// The parts of a field that sit on a page: the field itself, or its kids.
fn widgets(document: &Document, id: ObjectId) -> Result<Vec<ObjectId>, FormError> {
    let field = document.get_dictionary(id)?;
    let kids = field
        .get(b"Kids")
        .and_then(|kids| document.dereference(kids))
        .and_then(|(_, kids)| kids.as_array());
    Ok(kids.map_or_else(
        |_| vec![id],
        |kids| {
            kids.iter()
                .filter_map(|kid| kid.as_reference().ok())
                .collect()
        },
    ))
}

fn write_text(
    document: &mut Document,
    id: ObjectId,
    value: &str,
    font: ObjectId,
) -> Result<(), FormError> {
    document
        .get_dictionary_mut(id)?
        .set("V", text_string(value));
    for widget in widgets(document, id)? {
        let field = document.get_dictionary(widget)?;
        let Some((width, height)) = size(document, field) else {
            continue;
        };
        let flags = inherited(document, field, b"Ff")
            .and_then(|f| f.as_i64().ok())
            .unwrap_or(0);
        let centred = inherited(document, field, b"Q").and_then(|q| q.as_i64().ok()) == Some(1);
        let layout = Layout::fit(value, width, height, flags & MULTILINE != 0);

        let drawing = document.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), width.into(), height.into()],
                "Resources" => dictionary! { "Font" => dictionary! { FONT => font } },
            },
            layout.draw(width, height, centred),
        ));
        let field = document.get_dictionary_mut(widget)?;
        field.set(
            "DA",
            Object::string_literal(format!("/{FONT} {:.1} Tf 0 g", layout.size)),
        );
        field.set("AP", dictionary! { "N" => drawing });
    }
    Ok(())
}

fn tick(document: &mut Document, id: ObjectId) -> Result<(), FormError> {
    for widget in widgets(document, id)? {
        let field = document.get_dictionary(widget)?;
        let looks = child(document, &child(document, field, b"AP"), b"N");
        let on = looks
            .iter()
            .map(|(state, _)| state.clone())
            .find(|state| state != b"Off")
            .unwrap_or_else(|| b"Yes".to_vec());
        document
            .get_dictionary_mut(widget)?
            .set("AS", Object::Name(on.clone()));
        document.get_dictionary_mut(id)?.set("V", Object::Name(on));
    }
    Ok(())
}

fn size(document: &Document, widget: &Dictionary) -> Option<(f32, f32)> {
    let (_, rect) = document.dereference(widget.get(b"Rect").ok()?).ok()?;
    let corners: Vec<f32> = rect
        .as_array()
        .ok()?
        .iter()
        .filter_map(|n| n.as_float().ok())
        .collect();
    let [x0, y0, x1, y1] = corners.try_into().ok()?;
    Some(((x1 - x0).abs(), (y1 - y0).abs()))
}

/// Text broken into lines, at the largest size that fits its box.
struct Layout {
    size: f32,
    lines: Vec<String>,
    multiline: bool,
}

impl Layout {
    fn fit(text: &str, width: f32, height: f32, multiline: bool) -> Self {
        let room = 2.0f32.mul_add(-PADDING, width).max(1.0);
        let mut size = if multiline {
            LARGEST_PARAGRAPH
        } else {
            (height * 0.7).min(LARGEST_LINE)
        };
        loop {
            let lines = if multiline {
                wrap(text, size, room)
            } else {
                vec![text.replace('\n', " ")]
            };
            let widest = lines
                .iter()
                .map(|line| text_width(line, size))
                .fold(0.0, f32::max);
            #[expect(clippy::cast_precision_loss, reason = "a page holds few lines")]
            let tall = lines.len() as f32 * size * LINE_SPACING;
            let fits = widest <= room && (!multiline || 2.0f32.mul_add(PADDING, tall) <= height);
            if fits || size <= SMALLEST {
                return Self {
                    size: size.max(SMALLEST),
                    lines,
                    multiline,
                };
            }
            size -= 0.25;
        }
    }

    fn draw(&self, width: f32, height: f32, centred: bool) -> Vec<u8> {
        let mut out = b"/Tx BMC\nq\n".to_vec();
        out.extend(
            format!(
                "0 0 {width:.2} {height:.2} re W n\nBT\n/{FONT} {:.2} Tf 0 g\n",
                self.size
            )
            .bytes(),
        );
        // Helvetica's capitals are about 0.72 of its size, so this centres them.
        let mut y = if self.multiline {
            self.size.mul_add(-0.9, height - PADDING)
        } else {
            self.size.mul_add(-0.72, height) / 2.0
        };
        for line in &self.lines {
            let x = if centred {
                ((width - text_width(line, self.size)) / 2.0).max(PADDING)
            } else {
                PADDING
            };
            out.extend(format!("1 0 0 1 {x:.2} {y:.2} Tm (").bytes());
            for byte in line.chars().map(win_ansi) {
                if matches!(byte, b'(' | b')' | b'\\') {
                    out.push(b'\\');
                }
                out.push(byte);
            }
            out.extend(b") Tj\n");
            y = self.size.mul_add(-LINE_SPACING, y);
        }
        out.extend(b"ET\nQ\nEMC");
        out
    }
}

fn wrap(text: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || text_width(&longer, size) <= room {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// Letters that Helvetica cannot show in this encoding become `?` in the drawing. The field's
/// value still holds the real text.
fn win_ansi(letter: char) -> u8 {
    match letter {
        '\u{2018}' => 0x91,
        '\u{2019}' => 0x92,
        '\u{201c}' => 0x93,
        '\u{201d}' => 0x94,
        '\u{2013}' => 0x96,
        '\u{2014}' => 0x97,
        ' '..='~' | '\u{a0}'..='\u{ff}' => u8::try_from(u32::from(letter)).unwrap_or(b'?'),
        _ => b'?',
    }
}

/// Helvetica's letter widths from space to `~`, in thousandths of the text size.
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

fn text_width(text: &str, size: f32) -> f32 {
    let thousandths: f32 = text
        .chars()
        .map(|letter| {
            let index = usize::from(win_ansi(letter)).checked_sub(32);
            f32::from(index.and_then(|i| WIDTHS.get(i)).copied().unwrap_or(600))
        })
        .sum();
    thousandths * size / 1000.0
}
