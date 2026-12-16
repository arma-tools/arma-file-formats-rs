//! Tests for the binarized stringtable (`stringtable.bin`) reader and writer.
//!
//! `test-data/stringtable_in/binarize/` holds `stringtable.xml` probes and what Binarize of the
//! Arma 3 Tools made of them (`<name>.xml` -> `<name>.bin`). `cba_xeh.bin` is the
//! `stringtable.bin` of CBA A3's `cba_xeh.pbo`, built by HEMTT: 27 languages, the untranslated
//! ones share the English block.

use std::io::Cursor;

use arma_file_formats::{
    errors::{AffError, StringtableError},
    real_virtuality::stringtable::{STRINGTABLE_SIGNATURE, Stringtable, StringtableLanguage},
};

const INPUT_PATH_PREFIX: &str = "./tests/real_virtuality/test-data/stringtable_in/";

const BINARIZE_PROBES: [&str; 5] = [
    "languages",
    "order",
    "empty",
    "cyrillic_cjk",
    "same_strings",
];

fn input(name: &str) -> Vec<u8> {
    std::fs::read(format!("{INPUT_PATH_PREFIX}{name}")).unwrap()
}

fn read(bytes: &[u8]) -> Result<Stringtable, AffError> {
    Stringtable::from(&mut Cursor::new(bytes))
}

fn write(table: &Stringtable) -> Result<Vec<u8>, AffError> {
    let mut out = Vec::new();
    table.write(&mut out)?;
    Ok(out)
}

fn error(result: Result<impl std::fmt::Debug, AffError>) -> StringtableError {
    match result {
        Err(AffError::StringtableError(e)) => e,
        other => panic!("expected a StringtableError, got {other:?}"),
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&s| s.to_owned()).collect()
}

fn names(table: &Stringtable) -> Vec<&str> {
    table.languages.iter().map(|l| l.name.as_str()).collect()
}

#[test]
fn binarize_probes_round_trip() {
    for name in BINARIZE_PROBES {
        let bytes = input(&format!("binarize/{name}.bin"));
        let table = read(&bytes).unwrap();
        assert_eq!(write(&table).unwrap(), bytes, "{name}");
        // Binarize writes one block per language.
        assert_eq!(table.blocks.len(), table.languages.len(), "{name}");
    }
}

#[test]
fn binarize_languages() {
    let table = read(&input("binarize/languages.bin")).unwrap();
    assert_eq!(table.keys, strings(&["STR_A", "STR_B"]));
    assert_eq!(names(&table), ["Original", "English", "German"]);
    assert_eq!(
        table.strings("Original").unwrap(),
        strings(&["Alpha", "Bravo"])
    );
    assert_eq!(table.get("STR_B", "English"), Some("Bravo EN"));
    assert_eq!(table.get("STR_A", "German"), Some("Alpha DE"));

    // The same table built from scratch gives Binarize's bytes.
    let built = Stringtable::new(
        strings(&["STR_A", "STR_B"]),
        vec![
            ("Original".into(), strings(&["Alpha", "Bravo"])),
            ("English".into(), strings(&["Alpha EN", "Bravo EN"])),
            ("German".into(), strings(&["Alpha DE", "Bravo DE"])),
        ],
    );
    assert_eq!(built, table);
    assert_eq!(write(&built).unwrap(), input("binarize/languages.bin"));
}

#[test]
fn binarize_keeps_xml_order() {
    // Packages and containers are flattened, keys and languages keep their first appearance,
    // case is kept and entities are decoded.
    let table = read(&input("binarize/order.bin")).unwrap();
    assert_eq!(
        table.keys,
        strings(&["str_Zulu", "STR_Alpha", "STR_Mike", "STR_Bravo"])
    );
    assert_eq!(names(&table), ["German", "English"]);
    assert_eq!(table.get("STR_ZULU", "english"), Some("Z & <b> \"q\" "));
    assert_eq!(table.get("STR_Mike", "English"), Some("spaced  newline"));
}

#[test]
fn binarize_utf8() {
    let table = read(&input("binarize/cyrillic_cjk.bin")).unwrap();
    assert_eq!(names(&table), ["Russian", "Chinesesimp"]);
    assert_eq!(table.get("STR_top", "Russian"), Some("Привет"));
    assert_eq!(table.get("STR_top", "Chinesesimp"), Some("你好"));
    assert_eq!(table.get("STR_text", "Chinesesimp"), Some("C"));
}

#[test]
fn binarize_does_not_share_equal_blocks() {
    let table = read(&input("binarize/same_strings.bin")).unwrap();
    assert_eq!(names(&table), ["English", "French", "German"]);
    assert_eq!(
        table.blocks,
        [strings(&["same"]), strings(&["autre"]), strings(&["same"])]
    );
}

#[test]
fn empty() {
    let bytes = input("binarize/empty.bin");
    let mut expected = STRINGTABLE_SIGNATURE.to_vec();
    expected.extend([0; 12]);
    assert_eq!(bytes, expected);

    let table = read(&bytes).unwrap();
    assert_eq!(table, Stringtable::default());
    assert_eq!(write(&Stringtable::default()).unwrap(), bytes);
}

#[test]
fn hemtt_shared_blocks() {
    let bytes = input("cba_xeh.bin");
    let table = read(&bytes).unwrap();
    assert_eq!(write(&table).unwrap(), bytes);

    assert_eq!(table.keys, strings(&["STR_CBA_XEH_Component"]));
    assert_eq!(table.languages.len(), 27);
    assert_eq!(table.languages[0].name, "English");
    assert_eq!(table.languages[26].name, "Latin");
    assert!(table.blocks.len() < table.languages.len());

    // Untranslated languages use the English block.
    let english = table.language("English").unwrap().block;
    assert_eq!(table.language("Latin").unwrap().block, english);
    assert_eq!(
        table.get("STR_CBA_XEH_Component", "Latin"),
        Some("Community Base Addons - Extended Event Handlers")
    );
    assert_ne!(table.language("Czech").unwrap().block, english);

    // Every block is used and they are in the order of first use.
    let mut first_use: Vec<usize> = Vec::new();
    for language in &table.languages {
        if !first_use.contains(&language.block) {
            first_use.push(language.block);
        }
    }
    assert_eq!(first_use, (0..table.blocks.len()).collect::<Vec<_>>());
}

#[test]
fn write_shared_block() {
    let table = Stringtable {
        keys: strings(&["K"]),
        languages: vec![
            StringtableLanguage {
                name: "English".into(),
                block: 0,
            },
            StringtableLanguage {
                name: "Czech".into(),
                block: 0,
            },
        ],
        blocks: vec![strings(&["v"])],
    };
    let bytes = write(&table).unwrap();
    let expected: Vec<u8> = [
        &b"BLMX"[..],
        &2u32.to_le_bytes(),
        b"English\0Czech\0",
        &2u32.to_le_bytes(),
        &40u32.to_le_bytes(),
        &40u32.to_le_bytes(),
        &1u32.to_le_bytes(),
        b"K\0",
        &1u32.to_le_bytes(),
        b"v\0",
    ]
    .concat();
    assert_eq!(bytes, expected);
    assert_eq!(read(&bytes).unwrap(), table);
}

#[test]
fn lookups() {
    let table = Stringtable::new(
        strings(&["STR_Dup", "str_dup", "STR_Other"]),
        vec![("English".into(), strings(&["first", "second", "other"]))],
    );
    assert_eq!(table.key_index("str_DUP"), Some(0));
    assert_eq!(table.get("STR_DUP", "ENGLISH"), Some("first"));
    assert_eq!(table.get("STR_Other", "English"), Some("other"));
    assert_eq!(table.get("STR_Missing", "English"), None);
    assert_eq!(table.get("STR_Other", "German"), None);
    assert_eq!(table.strings("German"), None);
}

#[test]
fn binarize_numeric_entity_is_not_utf8() {
    // Binarize writes `&#228;` as the single byte 0xE4 and cuts the string at `&#x20AC;`.
    let bytes = input("binarize/numeric_entity.bin");
    assert_eq!(error(read(&bytes)), StringtableError::InvalidUtf8(84),);
}

#[test]
fn read_errors() {
    assert_eq!(
        error(read(b"BLMY\0\0\0\0\0\0\0\0\0\0\0\0")),
        StringtableError::UnknownSignature("BLMY".into())
    );

    let bytes = input("binarize/languages.bin");
    for len in 0..bytes.len() {
        assert_eq!(
            error(read(&bytes[..len])),
            StringtableError::Truncated,
            "{len}"
        );
    }

    // Two languages, one offset.
    let mut one_offset = b"BLMX".to_vec();
    one_offset.extend(2u32.to_le_bytes());
    one_offset.extend(b"A\0B\0");
    one_offset.extend(1u32.to_le_bytes());
    one_offset.extend(0u32.to_le_bytes());
    assert_eq!(
        error(read(&one_offset)),
        StringtableError::OffsetCountMismatch {
            languages: 2,
            offsets: 1
        }
    );

    // Original's offset past the end.
    let mut past_end = bytes.clone();
    past_end[0x24..0x28].copy_from_slice(&1000u32.to_le_bytes());
    assert_eq!(error(read(&past_end)), StringtableError::Truncated);

    // Original's offset one byte into its block: a count of 0x4100_0000 strings.
    let mut wrong_offset = bytes.clone();
    wrong_offset[0x24..0x28].copy_from_slice(&0x41u32.to_le_bytes());
    assert_eq!(error(read(&wrong_offset)), StringtableError::Truncated);

    // A block with one string for two keys.
    let short_block: Vec<u8> = [
        &b"BLMX"[..],
        &1u32.to_le_bytes(),
        b"English\0",
        &1u32.to_le_bytes(),
        &0x20u32.to_le_bytes(),
        &2u32.to_le_bytes(),
        b"A\0B\0",
        &1u32.to_le_bytes(),
        b"a\0",
    ]
    .concat();
    assert_eq!(
        error(read(&short_block)),
        StringtableError::StringCountMismatch {
            language: "English".into(),
            keys: 2,
            strings: 1
        }
    );
}

#[test]
fn write_errors() {
    let mut table = Stringtable::new(
        strings(&["A", "B"]),
        vec![("English".into(), strings(&["a"]))],
    );
    assert_eq!(
        error(write(&table)),
        StringtableError::BlockSizeMismatch {
            block: 0,
            keys: 2,
            strings: 1
        }
    );

    table.blocks[0].push("b\0".into());
    assert_eq!(
        error(write(&table)),
        StringtableError::NulInString("b\0".into())
    );

    table.blocks[0][1] = "b".into();
    table.languages[0].block = 1;
    assert_eq!(
        error(write(&table)),
        StringtableError::MissingBlock {
            language: "English".into(),
            block: 1
        }
    );
}
