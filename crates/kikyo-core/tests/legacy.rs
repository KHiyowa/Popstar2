use std::path::{Path, PathBuf};

use kikyo_core::legacy::{
    Cell, Document, KeySpec, KeyboardMap, ReadError, new_jis_106, new_us_101,
};
use kikyo_core::{Context, Engine, Input, Timing};

const ROMAJI: &str = "ローマ字シフト無し";
const ACTIVE: Context = Context {
    generation: 0,
    enabled: true,
};
const FIXED: Timing = Timing::Fixed {
    max_skew: 25_000,
    min_overlap: 5_000,
};

#[cfg(windows)]
#[test]
fn windows_us_kana_uses_the_us_physical_output_keys() {
    use kikyo_core::legacy::new_ax;

    let source = "[かなシフト無し]\nろ,ー,へ,け,む,゛,゜,「,」,が,ぱ\n";
    let expected = [
        (0x29, false),
        (0x0c, true),
        (0x0d, false),
        (0x28, false),
        (0x2b, false),
        (0x1a, false),
        (0x1b, false),
        (0x1a, true),
        (0x1b, true),
        (0x1a, false),
        (0x1b, false),
    ];
    let sample = KeyboardMap::from_bytes(include_bytes!("../../../map/us101_sample.txt")).unwrap();
    for map in [new_us_101(), new_ax(), sample] {
        let doc = Document::from_bytes(source.as_bytes(), &map).unwrap();
        let cells = &doc.section("かなシフト無し").unwrap().planes[0].cells;
        assert_eq!(cells.len(), expected.len());
        for (cell, (scan, shift)) in cells.iter().zip(expected) {
            let Cell::Sequence(strokes) = &cell.value else {
                panic!("expected kana key sequence at {:?}", cell.position);
            };
            let stroke = strokes.last().unwrap();
            assert_eq!(
                stroke.key,
                KeySpec::Scancode(scan, false),
                "{:?}",
                cell.position
            );
            assert_eq!(stroke.mods.shift, shift, "{:?}", cell.position);
        }
    }
}

#[cfg(windows)]
#[test]
fn bundled_us_layout_keeps_legacy_windows_us_kana_and_pinky_shift_outputs() {
    use kikyo_core::legacy::{KeyStroke, Modifiers, Position};

    let map = new_us_101();
    let doc = Document::load(root().join("layout_p/US.kky"), &map).unwrap();
    let sequence = |key: KeySpec, shift: bool| {
        Cell::Sequence(vec![KeyStroke {
            key,
            mods: Modifiers {
                shift,
                ..Modifiers::default()
            },
        }])
    };
    let base = [
        (Position(0, 0), sequence(KeySpec::DirectString("｀".into()), false)),
        (Position(0, 12), sequence(KeySpec::Scancode(0x1b, false), false)),
        (Position(1, 10), sequence(KeySpec::Scancode(0x1a, false), false)),
        (Position(1, 11), sequence(KeySpec::Scancode(0x2b, false), false)),
        (Position(1, 12), sequence(KeySpec::Scancode(0x0d, false), false)),
    ];
    let pinky = [
        (Position(0, 0), sequence(KeySpec::DirectString("～".into()), false)),
        (Position(0, 12), sequence(KeySpec::VirtualKey(0xDB), true)),
        (Position(1, 10), sequence(KeySpec::VirtualKey(0xDD), true)),
        (Position(1, 11), sequence(KeySpec::VirtualKey(0xBD), true)),
        (Position(1, 12), sequence(KeySpec::VirtualKey(0xBB), true)),
        (Position(2, 10), sequence(KeySpec::VirtualKey(0xC0), false)),
    ];

    for (section, expected) in [
        ("かなシフト無し", base.as_slice()),
        ("かな小指シフト", pinky.as_slice()),
    ] {
        let compiled = doc.compile(section, &map, false).unwrap();
        assert_eq!(
            compiled.layout.definitions().count(),
            expected.len(),
            "{section}"
        );
        for (position, action) in expected {
            let key = map.key_at(*position).unwrap();
            let mut actions = compiled
                .layout
                .definitions()
                .filter(|(definition, _)| definition.keys.as_slice() == [key])
                .map(|(definition, _)| definition.action.clone());
            let actual = actions
                .next()
                .unwrap_or_else(|| panic!("missing {section} {position:?}"));
            assert!(actions.next().is_none(), "duplicate {section} {position:?}");
            assert_eq!(actual, *action, "{section} {position:?}");
        }
    }
}

#[test]
fn jis_kana_corner_brackets_use_shifted_bracket_keys() {
    let source = "[かなシフト無し]\n「,」,［,］\n";
    let doc = Document::from_bytes(source.as_bytes(), &new_jis_106()).unwrap();
    let cells = &doc.section("かなシフト無し").unwrap().planes[0].cells;
    for (cell, expected) in cells.iter().zip(['[', ']', '[', ']']) {
        let Cell::Sequence(strokes) = &cell.value else {
            panic!("expected kana key sequence at {:?}", cell.position);
        };
        assert_eq!(strokes.len(), 1);
        assert_eq!(strokes[0].key, KeySpec::Char(expected));
        assert!(strokes[0].mods.shift);
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/layout/single-key.kky")
}

#[test]
fn only_bundled_us_layout_and_synthetic_fixture_are_present() {
    let map = new_jis_106();
    let bundled = include_str!("../../../scripts/release-assets.txt");
    let bundled_layouts = bundled
        .lines()
        .filter(|path| {
            path.starts_with("layout/")
                || path.starts_with("layout_p/")
                || Path::new(path)
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("kky"))
        })
        .collect::<Vec<_>>();
    assert_eq!(bundled_layouts, ["layout_p/US.kky"]);
    let mut layouts = std::fs::read_dir(fixture().parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("kky"))
        .collect::<Vec<_>>();
    layouts.sort();
    assert_eq!(
        layouts
            .iter()
            .filter_map(|path| path.file_name())
            .collect::<Vec<_>>(),
        [std::ffi::OsStr::new("single-key.kky")]
    );
    let doc = Document::load(fixture(), &map).unwrap();
    doc.compile(ROMAJI, &map, false).unwrap();
    for (filename, builtin) in [
        ("jis106_sample.txt", new_jis_106()),
        ("us101_sample.txt", new_us_101()),
    ] {
        let custom =
            KeyboardMap::from_bytes(&std::fs::read(root().join("map").join(filename)).unwrap())
                .unwrap();
        for name in ["a", "o", ",", "space"] {
            assert_eq!(
                custom.key_named(name),
                builtin.key_named(name),
                "{filename}: {name}"
            );
        }
    }
}

#[test]
fn bundled_us_layout_parses_and_compiles_with_us101() {
    let map = new_us_101();
    let doc = Document::load(root().join("layout_p/US.kky"), &map).unwrap();
    let base = doc.compile("かなシフト無し", &map, false).unwrap();
    assert!(!base.layout.definitions().next().is_none());
    let pinky = doc.compile("かな小指シフト", &map, false).unwrap();
    assert!(!pinky.layout.definitions().next().is_none());
}

#[test]
fn synthetic_layout_maps_a_single_key() {
    let map = new_jis_106();
    let doc = Document::load(fixture(), &map).unwrap();
    let layout = doc.compile(ROMAJI, &map, false).unwrap().layout;
    let key = layout.definition(0).keys[0];
    let mut engine = Engine::new(layout, FIXED, ACTIVE);
    let first = engine.step(0, ACTIVE, Input::Down(key)).unwrap();
    assert!(first.intercept);
    let decisions = first.decisions;
    assert_eq!(decisions.len(), 1);
    assert!(matches!(
        engine.layout().definition(decisions[0].definition).action,
        Cell::Sequence(_)
    ));
}

#[test]
fn blanks_and_explicit_suppression_are_distinct() {
    let map = new_jis_106();
    let source = format!("[{ROMAJI}]\n,無,xx,\"\",\"a,b\"左,V1B");
    let doc = Document::from_bytes(source.as_bytes(), &map).unwrap();
    let plane = &doc.sections[0].planes[0];
    assert!(
        plane.cells[..3]
            .iter()
            .all(|cell| cell.value == Cell::Transparent)
    );
    assert_eq!(plane.cells[3].value, Cell::Suppress);
    assert_eq!(plane.cells[3].position, kikyo_core::legacy::Position(0, 3));
    let Cell::Sequence(seq) = &plane.cells[4].value else {
        panic!("expected mixed sequence")
    };
    assert_eq!(seq[0].key, KeySpec::DirectString("a,b".into()));
}

#[test]
fn errors_point_to_the_source() {
    let map = new_jis_106();
    let invalid = format!("[{ROMAJI}]\n<unknown>\na");
    let doc = Document::from_bytes(invalid.as_bytes(), &map).unwrap();
    assert!(
        matches!(doc.compile(ROMAJI, &map, false), Err(ReadError::Syntax(at, _)) if at.line == 2 && at.column == 1)
    );
    assert!(matches!(
        Document::from_bytes(&[0xef, 0xbb, 0xbf, 0xff], &map),
        Err(ReadError::Encoding)
    ));
}
