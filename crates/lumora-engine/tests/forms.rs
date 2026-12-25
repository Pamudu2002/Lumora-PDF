//! Integration tests for form fields: reading, filling in, calculating, designing, flattening and
//! exchanging data, checked against what PDFium renders and against the saved file.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::{TestPage, engine, repo_root, temp_dir, write_pdf};
use lumora_engine::{
    Applied, Color, EngineError, EngineOp, FieldChanges, FieldFormat, FieldKind, FieldOption,
    FieldStyle, FieldValue, FieldWidget, FilledCopy, Form, FormDataFormat, FormField, FormOp,
    Negative, NewField, OpenOptions, PageOp, PdfEngine, PdfiumEngine, Rect, RgbaImage, Separators,
    TextAlign, TextFont, WidgetPlace, parse_form_data, parse_form_table,
};

const BLACK: Color = Color { r: 0, g: 0, b: 0 };
const STYLE: FieldStyle = FieldStyle {
    font: TextFont::Sans,
    font_size: 0.0,
    align: TextAlign::Left,
    color: BLACK,
    border: Some(BLACK),
    fill: None,
};
const TEXT: FieldKind = FieldKind::Text {
    multiline: false,
    password: false,
    comb: false,
    max_length: None,
};

fn corpus(name: &str) -> PathBuf {
    repo_root().join("tests/corpus").join(name)
}

/// A copy of a corpus file that can be saved to.
fn copied(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(Path::new(name).file_name().unwrap());
    std::fs::copy(corpus(name), &path).unwrap();
    path
}

fn open(engine: &PdfiumEngine, path: &Path) -> u32 {
    engine.open(path, OpenOptions::default()).unwrap().0
}

fn apply(engine: &PdfiumEngine, doc: u32, op: FormOp) -> Applied {
    engine.apply(doc, EngineOp::Form(op)).unwrap()
}

fn field(form: &Form, name: &str) -> FormField {
    let found = form.fields.iter().find(|f| f.name == name);
    found
        .unwrap_or_else(|| panic!("there is no field {name}"))
        .clone()
}

fn get(engine: &PdfiumEngine, doc: u32, name: &str) -> FormField {
    field(&engine.form(doc).unwrap(), name)
}

fn value(engine: &PdfiumEngine, doc: u32, name: &str) -> String {
    get(engine, doc, name).value.join("|")
}

fn try_fill(
    engine: &PdfiumEngine,
    doc: u32,
    values: &[(&str, &str)],
) -> Result<Applied, EngineError> {
    let form = engine.form(doc).unwrap();
    let values = values.iter().map(|(name, value)| FieldValue {
        id: field(&form, name).id,
        value: value.split('|').map(str::to_string).collect(),
    });
    engine.apply(doc, EngineOp::Form(FormOp::Fill(values.collect())))
}

fn fill(engine: &PdfiumEngine, doc: u32, values: &[(&str, &str)]) -> Applied {
    try_fill(engine, doc, values).unwrap()
}

fn render(engine: &PdfiumEngine, doc: u32, page: u32) -> RgbaImage {
    let image = engine.render_page(doc, page, 2.0).unwrap();
    // For looking at the results: LUMORA_DUMP=<folder> cargo test …
    if let Some(dir) = std::env::var_os("LUMORA_DUMP") {
        let name = std::thread::current().name().unwrap().replace(':', "-");
        let path = |n: u32| Path::new(&dir).join(format!("{name}-{n}.png"));
        let n = (1..).find(|n| !path(*n).exists()).unwrap();
        let file = std::fs::File::create(path(n)).unwrap();
        let mut encoder = png::Encoder::new(file, image.width, image.height);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&image.pixels).unwrap();
    }
    image
}

/// How many pixels inside a rectangle are darker than `limit`.
fn dark(image: &RgbaImage, rect: Rect, limit: u8) -> usize {
    let at = |v: f32| (v * 2.0).max(0.0) as u32;
    let mut count = 0;
    for y in at(rect.y + 1.5)..at(rect.y + rect.height - 1.5).min(image.height) {
        for x in at(rect.x + 1.5)..at(rect.x + rect.width - 1.5).min(image.width) {
            let i = ((y * image.width + x) * 4) as usize;
            count += usize::from(image.pixels[i..i + 3].iter().all(|c| *c < limit));
        }
    }
    count
}

fn ink(engine: &PdfiumEngine, doc: u32, widget: &FieldWidget) -> usize {
    dark(&render(engine, doc, widget.page), widget.rect, 110)
}

fn new_field(name: &str, kind: FieldKind, rect: [f32; 4]) -> NewField {
    let [x, y, width, height] = rect;
    NewField {
        page: 0,
        rect: Rect {
            x,
            y,
            width,
            height,
        },
        name: name.into(),
        label: None,
        kind,
        state: None,
        style: STYLE,
    }
}

fn blank(dir: &Path, rotate: u16) -> PathBuf {
    let path = dir.join(format!("blank-{rotate}.pdf"));
    let page = TestPage {
        width: 400.0,
        height: 500.0,
        rotate,
        content: "0.5 g".into(),
    };
    write_pdf(&path, "Blank", &[page]);
    path
}

#[test]
fn reads_every_kind_of_field() {
    let engine = engine();
    let doc = open(&engine, &corpus("generated/application-form.pdf"));
    let form = engine.form(doc).unwrap();
    assert!(!form.needs_scripts && !form.xfa_only);
    assert_eq!(form.fields.len(), 14);

    let first = field(&form, "applicant.first");
    assert_eq!(first.label.as_deref(), Some("First name"));
    assert!(first.required && !first.read_only);
    assert_eq!(first.kind, TEXT);
    let place = first.widgets[0].rect;
    assert!((place.x - 40.0).abs() < 0.2 && (place.y - 124.0).abs() < 0.2);

    let id = field(&form, "applicant.id");
    let comb = FieldKind::Text {
        multiline: false,
        password: false,
        comb: true,
        max_length: Some(10),
    };
    assert_eq!(id.kind, comb);
    let date = FieldFormat::Date {
        pattern: "dd/mm/yyyy".into(),
    };
    assert_eq!(field(&form, "applicant.birth").format, date);
    let country = field(&form, "applicant.country");
    assert_eq!(country.value, ["lk"]);
    assert_eq!(country.default, ["lk"]);
    let FieldKind::Dropdown {
        options,
        editable: true,
    } = &country.kind
    else {
        panic!("{:?}", country.kind);
    };
    assert_eq!(options[1].label, "India");

    let permit = field(&form, "permit");
    assert_eq!(permit.kind, FieldKind::Radio);
    let states: Vec<_> = permit.widgets.iter().map(|w| w.state.clone()).collect();
    assert_eq!(
        states,
        ["Resident", "Business", "Visitor"].map(|s| Some(s.to_string()))
    );
    assert!(permit.value.is_empty());
    assert_eq!(field(&form, "news").value, ["Yes"]);
    assert!(field(&form, "office").read_only);
    assert_eq!(field(&form, "signature").kind, FieldKind::Signature);
    assert_eq!(field(&form, "remarks").widgets[0].page, 1);

    // Tab goes through the pages in order.
    let mut widgets: Vec<_> = form.fields.iter().flat_map(|f| &f.widgets).collect();
    widgets.sort_by_key(|w| w.order);
    assert!(widgets.windows(2).all(|w| w[0].page <= w[1].page));
    assert_eq!(widgets[0].id, first.widgets[0].id);
}

#[test]
fn fills_an_application_and_keeps_it_after_saving() {
    let engine = engine();
    let dir = temp_dir("forms-application");
    let path = copied(&dir, "generated/application-form.pdf");
    let doc = open(&engine, &path);
    let before = engine.form(doc).unwrap();
    let empty = render(&engine, doc, 0);
    let values = [
        ("applicant.first", "Nimali"),
        ("applicant.last", "Jayawardena"),
        ("applicant.birth", "4.7.1991"),
        ("applicant.id", "1991456789"),
        ("applicant.phone", "0771234567"),
        ("applicant.address", "12 Lake Road\nKandy 20000"),
        ("applicant.country", "Germany"),
        ("permit", "Business"),
        ("days", "Friday|Monday"),
        ("badge", "Yes"),
        ("news", ""),
        ("remarks", "Please send the permit to my office."),
    ];
    let applied = fill(&engine, doc, &values);
    assert!(applied.annotations.len() >= 14);
    let check = |doc: u32| {
        assert_eq!(value(&engine, doc, "applicant.first"), "Nimali");
        assert_eq!(value(&engine, doc, "applicant.birth"), "04/07/1991");
        assert_eq!(value(&engine, doc, "applicant.phone"), "(077) 123-4567");
        assert_eq!(
            value(&engine, doc, "applicant.address"),
            "12 Lake Road\nKandy 20000"
        );
        assert_eq!(value(&engine, doc, "applicant.country"), "de");
        assert_eq!(value(&engine, doc, "permit"), "Business");
        assert_eq!(value(&engine, doc, "days"), "Monday|Friday");
        assert_eq!(value(&engine, doc, "badge"), "Yes");
        assert_eq!(value(&engine, doc, "news"), "");
        let pages = [render(&engine, doc, 0), render(&engine, doc, 1)];
        for (name, _) in &values {
            let field = field(&before, name);
            for widget in &field.widgets {
                let ink = dark(&pages[widget.page as usize], widget.rect, 110);
                let is_text = !matches!(field.kind, FieldKind::Radio | FieldKind::CheckBox);
                assert!(!is_text || ink > 20, "{name} shows nothing");
            }
        }
        let business = &field(&before, "permit").widgets[1];
        assert!(dark(&pages[0], business.rect, 110) > dark(&empty, business.rect, 110) + 20);
    };
    check(doc);
    engine.save(doc).unwrap();
    check(doc);
    let again = open(&engine, &path);
    check(again);

    // Only an update was added to the file.
    let (old, new) = (
        std::fs::read(corpus("generated/application-form.pdf")).unwrap(),
        std::fs::read(&path).unwrap(),
    );
    assert_eq!(new[..old.len()], old);

    engine.restore(doc, applied.undo).unwrap();
    assert_eq!(value(&engine, doc, "applicant.first"), "");
    assert_eq!(value(&engine, doc, "news"), "Yes");
    // What an undone change leaves behind after saving must be complete too.
    engine.close(again).unwrap();
    engine.save(doc).unwrap();
    let again = open(&engine, &path);
    assert_eq!(value(&engine, again, "permit"), "");
    let news = &field(&before, "news").widgets[0];
    assert!(ink(&engine, again, news) > 20, "the check mark is back");
}

#[test]
fn calculates_and_formats_an_invoice() {
    let engine = engine();
    let doc = open(&engine, &corpus("generated/invoice-form.pdf"));
    let form = engine.form(doc).unwrap();
    assert!(!form.needs_scripts, "these scripts are known");
    let total = field(&form, "total");
    assert!(total.calculated && total.read_only);
    assert_eq!(field(&form, "rate").range, Some((0.0, 1.0)));

    fill(&engine, doc, &[("quantity1", "3"), ("price1", "$1,250.50")]);
    assert_eq!(value(&engine, doc, "price1"), "1250.5");
    assert_eq!(value(&engine, doc, "amount1"), "3751.5");
    fill(&engine, doc, &[("quantity2", "2"), ("price2", "10")]);
    assert_eq!(value(&engine, doc, "subtotal"), "3771.5");
    assert_eq!(value(&engine, doc, "tax"), "301.72");
    assert_eq!(value(&engine, doc, "total"), "4073.22");
    fill(&engine, doc, &[("rate", "10%"), ("date", "24 dec 2026")]);
    assert_eq!(value(&engine, doc, "rate"), "0.1");
    assert_eq!(value(&engine, doc, "date"), "Dec 24, 2026");
    assert_eq!(value(&engine, doc, "total"), "4148.65");
    assert!(ink(&engine, doc, &total.widgets[0]) > 40);

    for (name, wrong) in [("quantity1", "-1"), ("quantity1", "many"), ("rate", "120")] {
        let error = try_fill(&engine, doc, &[("item1", "Rope"), (name, wrong)]).unwrap_err();
        assert!(matches!(error, EngineError::InvalidValue(f) if f == name));
    }
    assert_eq!(value(&engine, doc, "item1"), "", "nothing was kept");
    let error = try_fill(&engine, doc, &[("total", "1")]).unwrap_err();
    assert!(matches!(error, EngineError::NotEditable(_)));
    let same = fill(&engine, doc, &[("quantity1", "3")]);
    assert!(same.annotations.is_empty());
}

#[test]
fn resets_and_clears() {
    let engine = engine();
    let doc = open(&engine, &corpus("generated/application-form.pdf"));
    fill(
        &engine,
        doc,
        &[
            ("applicant.country", "fr"),
            ("permit", "Visitor"),
            ("news", ""),
        ],
    );
    let country = get(&engine, doc, "applicant.country").id;
    apply(&engine, doc, FormOp::Clear(Some(vec![country])));
    assert_eq!(value(&engine, doc, "applicant.country"), "");
    assert_eq!(value(&engine, doc, "permit"), "Visitor");
    apply(&engine, doc, FormOp::Reset(None));
    assert_eq!(value(&engine, doc, "applicant.country"), "lk");
    assert_eq!(value(&engine, doc, "permit"), "");
    assert_eq!(value(&engine, doc, "news"), "Yes");
    apply(&engine, doc, FormOp::Clear(None));
    assert_eq!(value(&engine, doc, "news"), "");
    assert_eq!(value(&engine, doc, "applicant.country"), "");
}

#[test]
fn fills_the_forms_of_the_corpus() {
    let engine = engine();
    let dir = temp_dir("forms-corpus");
    let files = [
        "text_form",
        "text_form_multiple",
        "combobox_form",
        "listbox_form",
        "multiple_form_types",
        "click_form",
    ];
    for name in files {
        let path = copied(&dir, &format!("pdfium/{name}.pdf"));
        let doc = open(&engine, &path);
        let form = engine.form(doc).unwrap();
        assert!(!form.fields.is_empty(), "{name} has fields");
        let mut wanted = Vec::new();
        for field in form.fields.iter().filter(|f| !f.read_only) {
            let value = match &field.kind {
                FieldKind::Text { max_length, .. } => {
                    let text = "Filled in";
                    text[..text.len().min(max_length.unwrap_or(99) as usize)].to_string()
                }
                FieldKind::CheckBox | FieldKind::Radio => {
                    field.widgets.last().unwrap().state.clone().unwrap()
                }
                FieldKind::Dropdown { options, .. } | FieldKind::List { options, .. } => {
                    match options.last() {
                        Some(option) => option.value.clone(),
                        None => continue,
                    }
                }
                _ => continue,
            };
            wanted.push((field.id.clone(), value));
        }
        let values = wanted.iter().map(|(id, value)| FieldValue {
            id: id.clone(),
            value: vec![value.clone()],
        });
        apply(&engine, doc, FormOp::Fill(values.collect()));
        engine.save(doc).unwrap();
        let again = open(&engine, &path);
        let form = engine.form(again).unwrap();
        render(&engine, again, 0);
        for (id, value) in wanted {
            let field = form.fields.iter().find(|f| f.id == id).unwrap();
            assert_eq!(field.value, [value], "{name}: {}", field.name);
        }
    }
}

#[test]
fn designs_a_form() {
    let engine = engine();
    let dir = temp_dir("forms-design");
    for rotate in [0, 90, 180, 270] {
        let path = blank(&dir, rotate);
        let doc = open(&engine, &path);
        assert_eq!(engine.form(doc).unwrap(), Form::default());
        let options = ["Red", "Green"].map(|label| FieldOption {
            value: label.to_lowercase(),
            label: label.into(),
        });
        let radio = |state: &str, y: f32| NewField {
            state: Some(state.into()),
            ..new_field("size", FieldKind::Radio, [40.0, y, 14.0, 14.0])
        };
        let list = FieldKind::List {
            options: options.to_vec(),
            multiple: false,
        };
        let dropdown = FieldKind::Dropdown {
            options: options.to_vec(),
            editable: false,
        };
        let fields = vec![
            new_field("Full.name", TEXT, [40.0, 40.0, 200.0, 22.0]),
            new_field("Full name", TEXT, [40.0, 70.0, 200.0, 22.0]),
            new_field("agree", FieldKind::CheckBox, [40.0, 100.0, 14.0, 14.0]),
            radio("small", 130.0),
            radio("large", 150.0),
            radio("large", 170.0),
            new_field("color", dropdown, [40.0, 190.0, 120.0, 20.0]),
            new_field("colors", list, [40.0, 220.0, 120.0, 40.0]),
        ];
        let added = apply(&engine, doc, FormOp::Add(fields));
        assert_eq!(added.annotations.len(), 8);
        let form = engine.form(doc).unwrap();
        let names: Vec<&str> = form.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Full name",
                "Full name 2",
                "agree",
                "size",
                "color",
                "colors"
            ]
        );
        let size = field(&form, "size");
        assert_eq!(size.widgets.len(), 3);
        assert_eq!(size.widgets[2].state.as_deref(), Some("large 2"));
        let place = field(&form, "agree").widgets[0].rect;
        assert!((place.x - 40.0).abs() < 0.2 && (place.y - 100.0).abs() < 0.2);
        assert_eq!(field(&form, "color").style, STYLE);

        fill(
            &engine,
            doc,
            &[
                ("Full name", "Kamal Perera"),
                ("agree", "Yes"),
                ("size", "large"),
                ("color", "green"),
                ("colors", "red"),
            ],
        );
        engine.save(doc).unwrap();
        let again = open(&engine, &path);
        assert_eq!(value(&engine, again, "size"), "large");
        let image = render(&engine, again, 0);
        let shown = |name: &str, at: usize| dark(&image, field(&form, name).widgets[at].rect, 110);
        assert!(shown("Full name", 0) > 100, "turned by {rotate}");
        assert_eq!(shown("Full name 2", 0), 0);
        assert!(shown("agree", 0) > 30);
        assert!(shown("size", 1) > shown("size", 0) + 30);
        assert_eq!(shown("size", 0), shown("size", 2));
        // The text reads from left to right for the person looking at the page.
        let place = field(&form, "Full name").widgets[0].rect;
        let left = Rect {
            width: 120.0,
            ..place
        };
        assert!(dark(&image, left, 110) > shown("Full name", 0) * 9 / 10);
    }
}

#[test]
fn changes_moves_and_deletes_fields() {
    let engine = engine();
    let dir = temp_dir("forms-change");
    let doc = open(&engine, &blank(&dir, 0));
    let button = |state: &str, y: f32| NewField {
        state: Some(state.into()),
        ..new_field("pick", FieldKind::Radio, [40.0, y, 14.0, 14.0])
    };
    apply(
        &engine,
        doc,
        FormOp::Add(vec![
            new_field("price", TEXT, [40.0, 40.0, 200.0, 22.0]),
            new_field("other", TEXT, [40.0, 80.0, 200.0, 22.0]),
            button("a", 120.0),
            button("b", 140.0),
        ]),
    );
    fill(&engine, doc, &[("price", "1234.5"), ("pick", "b")]);
    let price = get(&engine, doc, "price");
    let euros = FieldFormat::Number {
        decimals: 2,
        separators: Separators::PointComma,
        negative: Negative::RedParentheses,
        currency: " \u{20ac}".into(),
        currency_first: false,
    };
    let changes = FieldChanges {
        name: Some("unit price".into()),
        label: Some("Unit price".into()),
        required: Some(true),
        default: Some(vec!["1,5".into()]),
        format: Some(euros.clone()),
        style: Some(FieldStyle {
            align: TextAlign::Right,
            color: Color { r: 200, g: 0, b: 0 },
            ..STYLE
        }),
        ..FieldChanges::default()
    };
    let update = |id: &str, changes: FieldChanges| FormOp::Update {
        id: id.into(),
        changes,
    };
    apply(&engine, doc, update(&price.id, changes));
    let now = get(&engine, doc, "unit price");
    assert_eq!(now.format, euros);
    assert_eq!(now.default, ["1.5"]);
    assert_eq!(now.value, ["1234.5"]);
    assert_eq!(now.style.align, TextAlign::Right);
    assert!(now.required);
    fill(&engine, doc, &[("unit price", "2.500,75")]);
    assert_eq!(value(&engine, doc, "unit price"), "2500.75");

    let taken = FieldChanges {
        name: Some("other".into()),
        ..FieldChanges::default()
    };
    let refused = engine.apply(doc, EngineOp::Form(update(&price.id, taken)));
    assert!(matches!(refused, Err(EngineError::InvalidRequest(_))));

    let pick = get(&engine, doc, "pick");
    let rename = |state: &str| FormOp::SetState {
        widget: pick.widgets[1].id.clone(),
        state: state.into(),
    };
    assert!(engine.apply(doc, EngineOp::Form(rename("a"))).is_err());
    apply(&engine, doc, rename("second one"));
    assert_eq!(value(&engine, doc, "pick"), "second one");

    let target = Rect {
        x: 100.0,
        y: 300.0,
        width: 250.0,
        height: 40.0,
    };
    let place = FormOp::Place(vec![WidgetPlace {
        id: price.widgets[0].id.clone(),
        rect: target,
    }]);
    apply(&engine, doc, place);
    let moved = get(&engine, doc, "unit price").widgets[0].clone();
    assert!((moved.rect.y - 300.0).abs() < 0.2 && (moved.rect.height - 40.0).abs() < 0.2);
    assert!(render(&engine, doc, 0).width > 0);

    // Deleting one button leaves the group; deleting the last removes it.
    let ids: Vec<String> = pick.widgets.iter().map(|w| w.id.clone()).collect();
    apply(&engine, doc, FormOp::Delete(vec![ids[0].clone()]));
    assert_eq!(get(&engine, doc, "pick").widgets.len(), 1);
    let last = apply(&engine, doc, FormOp::Delete(vec![ids[1].clone()]));
    assert_eq!(engine.form(doc).unwrap().fields.len(), 2);
    engine.restore(doc, last.undo).unwrap();
    assert_eq!(value(&engine, doc, "pick"), "second one");
}

#[test]
fn flattens_fields_into_the_page() {
    let engine = engine();
    let dir = temp_dir("forms-flatten");
    let path = copied(&dir, "generated/application-form.pdf");
    let doc = open(&engine, &path);
    fill(
        &engine,
        doc,
        &[
            ("applicant.first", "Nimali"),
            ("permit", "Visitor"),
            ("remarks", "None at all"),
        ],
    );
    let before = [render(&engine, doc, 0), render(&engine, doc, 1)];
    let first = get(&engine, doc, "applicant.first");
    apply(&engine, doc, FormOp::Flatten(Some(vec![first.id])));
    assert_eq!(engine.form(doc).unwrap().fields.len(), 13);
    let flat = apply(&engine, doc, FormOp::Flatten(None));
    engine.save(doc).unwrap();
    let again = open(&engine, &path);
    let left = engine.form(again).unwrap();
    assert_eq!(left.fields.len(), 1, "the signature stays");
    for (page, before) in before.iter().enumerate() {
        let after = render(&engine, again, page as u32);
        let differs = before
            .pixels
            .iter()
            .zip(&after.pixels)
            .filter(|(a, b)| a.abs_diff(**b) > 40)
            .count();
        assert!(differs < before.pixels.len() / 1000, "{differs} differ");
    }
    let text = engine.page_text(again, 0).unwrap();
    assert!(text.runs.iter().any(|run| run.text.contains("Nimali")));
    engine.restore(doc, flat.undo).unwrap();
    assert_eq!(engine.form(doc).unwrap().fields.len(), 13);
}

#[test]
fn exchanges_data_in_every_format() {
    let engine = engine();
    let path = corpus("generated/application-form.pdf");
    let source = open(&engine, &path);
    let values = [
        ("applicant.first", "Ni\"ma\"li, <A> & \u{0db1}\u{0dd2}"),
        ("applicant.birth", "04/07/1991"),
        ("applicant.address", "12 Lake Road\nKandy (20000)"),
        ("applicant.country", "de"),
        ("permit", "Business"),
        ("days", "Monday|Friday"),
        ("badge", "Yes"),
        ("news", ""),
    ];
    fill(&engine, source, &values);
    for format in [
        FormDataFormat::Fdf,
        FormDataFormat::Xfdf,
        FormDataFormat::Json,
        FormDataFormat::Csv,
    ] {
        let bytes = engine.export_form(source, format).unwrap();
        let data = parse_form_data(&bytes).unwrap();
        let doc = open(&engine, &path);
        apply(&engine, doc, FormOp::Import(data));
        for (name, wanted) in values {
            assert_eq!(value(&engine, doc, name), wanted, "{name} as {format:?}");
        }
    }
    for junk in [&b""[..], b"%FDF-1.2 junk", b"<a", b"{", b"\xff\xfe\x00"] {
        assert!(parse_form_data(junk).is_err(), "{junk:?}");
    }
    // Numbers are exchanged plainly: 0.25 is a quarter, not a quarter of a percent.
    let doc = open(&engine, &corpus("generated/invoice-form.pdf"));
    let data = br#"{"rate": 0.25, "quantity1": 2, "price1": "$1,000", "nobody": "x"}"#;
    apply(&engine, doc, FormOp::Import(parse_form_data(data).unwrap()));
    assert_eq!(value(&engine, doc, "total"), "2500");
    assert_eq!(value(&engine, doc, "rate"), "0.25");
}

#[test]
fn reads_tables() {
    let table = parse_form_table(b"name;note;\r\nA;\"x; \"\"y\"\"\nz\";1\r\n\r\nB").unwrap();
    assert_eq!(table.columns, ["name", "note", ""]);
    assert_eq!(table.rows[0], ["A", "x; \"y\"\nz", "1"]);
    assert_eq!(table.rows[1], ["B", "", ""]);
    assert_eq!(table.data(0).len(), 2);
    let old = parse_form_table(b"name,city\nJos\xe9,M\xfcnchen").unwrap();
    assert_eq!(old.rows[0], ["Jos\u{e9}", "M\u{fc}nchen"]);
}

#[test]
fn fills_a_copy_for_each_line_of_a_table() {
    let engine = engine();
    let dir = temp_dir("forms-copies");
    let doc = open(&engine, &corpus("generated/invoice-form.pdf"));
    fill(&engine, doc, &[("customer", "From the form")]);
    let table = b"number,quantity1,price1,rate\n1,2,10,0\n2,3,$20,10%\n3,,,\n";
    let table = parse_form_table(table).unwrap();
    let copies: Vec<FilledCopy> = (0..table.rows.len())
        .map(|row| FilledCopy {
            data: table.data(row),
            target: dir.join(format!("{row}.pdf")),
        })
        .collect();
    engine.fill_copies(doc, copies, &|_, _| true).unwrap();
    for (row, total) in ["20", "66", ""].into_iter().enumerate() {
        let copy = open(&engine, &dir.join(format!("{row}.pdf")));
        assert_eq!(value(&engine, copy, "number"), (row + 1).to_string());
        assert_eq!(value(&engine, copy, "customer"), "From the form");
        assert_eq!(value(&engine, copy, "total"), total);
    }
    assert_eq!(
        value(&engine, doc, "number"),
        "",
        "the form itself is untouched"
    );
}

#[test]
fn suggests_fields_for_a_flat_form() {
    let engine = engine();
    let doc = open(&engine, &corpus("generated/flat-form.pdf"));
    let found = engine.detect_fields(doc, &|_, _| true).unwrap();
    let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Name",
            "E-mail",
            "Date of birth",
            "City",
            "Postcode",
            "Adult",
            "Student",
            "Senior",
            "Comments",
            "Signature",
            "Office use",
            "Bank",
            "Account",
        ]
    );
    let ticks = found.iter().filter(|f| f.kind == FieldKind::CheckBox);
    assert_eq!(ticks.count(), 3);
    apply(&engine, doc, FormOp::Add(found));
    render(&engine, doc, 0);
    let more = engine.detect_fields(doc, &|_, _| true).unwrap();
    assert!(more.is_empty(), "{more:?}");
}

#[test]
fn fields_on_copied_pages_can_be_filled() {
    let engine = engine();
    let dir = temp_dir("forms-copied-page");
    let path = copied(&dir, "generated/invoice-form.pdf");
    let doc = open(&engine, &path);
    let copy = PageOp::Duplicate { pages: vec![0] };
    engine.apply(doc, EngineOp::Pages(copy)).unwrap();
    // Copies of a field have the same name, so they show the same value.
    let customer = get(&engine, doc, "customer");
    assert_eq!(customer.widgets.len(), 2);
    fill(&engine, doc, &[("customer", "Twice")]);
    engine.save(doc).unwrap();
    let again = open(&engine, &path);
    for widget in &customer.widgets {
        assert!(ink(&engine, again, widget) > 30);
    }
}

#[test]
fn survives_a_hostile_form() {
    let engine = engine();
    let dir = temp_dir("forms-hostile");
    let path = dir.join("hostile.pdf");
    // Fields that contain themselves, widgets without a rectangle, and values of the wrong type.
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R 99 0 R 7] /CO [4 0 R 6 0 R] /DA 5 >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R 5 0 R 6 0 R 8 0 R 9 0 R] >>",
        "<< /Subtype /Widget /FT /Tx /T (loop) /Parent 4 0 R /Kids [4 0 R 5 0 R] /Rect [10 10 99999999999 (x)] /MaxLen -4 >>",
        "<< /Subtype /Widget /FT /Btn /T (box) /Rect [10 10 10 10] /AP << /N 7 >> /V [1] /MK 4 >>",
        "<< /Subtype /Widget /FT /Ch /Ff 9999999999 /T (list) /Opt [[] [[]] 5 (a) [(b)]] /V 5 0 R /Rect [10 50 60 80] /TI -5 /DA (Tf Tf rg k) >>",
        "<< /JS (x) >>",
        "<< /Subtype /Widget /Parent 9 0 R /T (up) /FT /Tx /Rect [10 90 60 110] /AA << /C << /S /JavaScript /JS (AFSimple_Calculate\\(\"SUM\", \"up\"\\)) >> >> >>",
        "<< /Subtype /Widget /Parent 8 0 R /Rect [0 0 1 1] >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
    }
    let xref = out.len();
    out.push_str("xref\n0 10\n0000000000 65535 f \n");
    for offset in offsets {
        out.push_str(&format!("{offset:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ));
    std::fs::write(&path, out).unwrap();

    let doc = open(&engine, &path);
    let form = engine.form(doc).unwrap();
    assert!(
        form.fields.iter().any(|f| f.name == "list"),
        "{:?}",
        form.fields
    );
    for field in &form.fields {
        let value = vec![FieldValue {
            id: field.id.clone(),
            value: vec!["a".into()],
        }];
        // Refusing is fine; crashing isn't.
        let _ = engine.apply(doc, EngineOp::Form(FormOp::Fill(value)));
        let style = FieldChanges {
            style: Some(STYLE),
            ..FieldChanges::default()
        };
        let update = FormOp::Update {
            id: field.id.clone(),
            changes: style,
        };
        let _ = engine.apply(doc, EngineOp::Form(update));
    }
    let _ = engine.apply(doc, EngineOp::Form(FormOp::Reset(None)));
    let _ = engine.detect_fields(doc, &|_, _| true);
    let _ = engine.apply(doc, EngineOp::Form(FormOp::Flatten(None)));
    engine.save(doc).unwrap();
    render(&engine, doc, 0);
}
