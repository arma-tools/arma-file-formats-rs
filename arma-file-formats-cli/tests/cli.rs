mod common;

use std::{
    fs,
    path::Path,
    process::{Command, Output, Stdio},
};

use arma_file_formats::enfusion::smap::{Smap, SoundLayer, SoundMapLayers};
use common::{PROBE_PAK, rapified_config, temp_dir, write_pbo};
use serde_json::{Value, json};

fn aff(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aff"))
        .args(args)
        .output()
        .unwrap()
}

/// Output of a command that has to succeed.
fn ok(args: &[&str]) -> String {
    let output = aff(args);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{args:?}: {error}");
    String::from_utf8(output.stdout).unwrap()
}

/// Message of a command that has to fail.
fn err(args: &[&str]) -> String {
    let output = aff(args);
    assert!(!output.status.success(), "{args:?}");
    String::from_utf8(output.stderr).unwrap()
}

fn str(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn info() {
    let dir = temp_dir("cli_info");
    let pbo = dir.join("a.pbo");
    write_pbo(
        &pbo,
        &[("config.bin", &rapified_config()), ("a.sqf", b"x = 1;\n")],
    );
    let info: Value = serde_json::from_str(&ok(&["info", "--json", str(&pbo)])).unwrap();
    assert_eq!(info["format"], "PBO archive");
    assert_eq!(info["files"], 2);
    assert_eq!(info["properties"]["prefix"], "x\\test");
    assert_eq!(info["extensions"]["sqf"], 1);

    assert_eq!(
        ok(&["info", str(&pbo), "config.bin"]),
        format!(
            "format: rapified config\nsize: {}\nclasses: A\n",
            rapified_config().len()
        )
    );
    assert!(ok(&["info", PROBE_PAK]).starts_with("format: PAK archive\n"));

    let text = dir.join("a.emat");
    fs::write(&text, "MatPBRBasic {\n}\n").unwrap();
    assert!(ok(&["info", str(&text)]).starts_with("format: Enfusion text resource\n"));
    fs::write(&text, "word\n").unwrap();
    assert!(ok(&["info", str(&text)]).starts_with("format: text\n"));

    let config = dir.join("config.cpp");
    fs::write(&config, "class CfgPatches { class my_addon {}; };").unwrap();
    assert!(ok(&["info", str(&config)]).contains("\npatches: my_addon\n"));
    let config = dir.join("a.hpp");
    fs::write(&config, "#include \"b.hpp\"\n").unwrap();
    let info = ok(&["info", str(&config)]);
    assert!(info.starts_with("format: config text\n"), "{info}");
    assert!(info.contains("\nparse_error: "), "{info}");

    let (min, max) = ([0.0, -10.0, 0.0], [4.0, 50.0, 2.0]);
    let sounds = Smap::Layers(SoundMapLayers {
        version: 1,
        min,
        max,
        unknown_24: 1,
        layers: vec![SoundLayer {
            tag: *b"L$10",
            version: 1,
            min,
            max,
            block_size: 2,
            tile_size: 1,
            blocks_x: 2,
            blocks_z: 1,
            blocks: vec![],
        }],
        unknown_chunks: vec![],
    });
    let smap = dir.join("a.smap");
    sounds.write(&mut fs::File::create(&smap).unwrap()).unwrap();
    let info: Value = serde_json::from_str(&ok(&["info", "--json", str(&smap)])).unwrap();
    assert_eq!(info["format"], "sound map (layers)");
    assert_eq!(info["layers"], json!([{"tag": "L$10", "blocks": [2, 1]}]));

    // Only the most frequent extensions are listed
    let names: Vec<_> = (0..32).map(|i| format!("a.x{i}")).collect();
    let files: Vec<_> = names.iter().map(|name| (&**name, &b""[..])).collect();
    write_pbo(&pbo, &files);
    let info: Value = serde_json::from_str(&ok(&["info", "--json", str(&pbo)])).unwrap();
    assert_eq!(info["extensions"].as_object().unwrap().len(), 31);
    assert_eq!(info["extensions"]["(2 others)"], 2);

    // Goes by the contents, not the name
    let unknown = dir.join("unknown.p3d");
    fs::write(&unknown, b"RTM_0101").unwrap();
    assert!(err(&["info", str(&unknown)]).contains("RTM Error"));
    fs::write(&unknown, b"\x01\x00").unwrap();
    assert!(err(&["info", str(&unknown)]).contains("unknown.p3d: "));
    let unknown = dir.join("unknown");
    fs::write(&unknown, b"\x01\x00").unwrap();
    assert!(err(&["info", str(&unknown)]).contains("unknown format, starts with 01 00"));
    fs::write(&unknown, b"FORM\0\0\0\x04ABCD").unwrap();
    assert!(err(&["info", str(&unknown)]).contains("unknown format, starts with 46 4F 52 4D"));
}

/// One file of each format, from the tests of the library.
#[test]
fn info_formats() {
    let check = |path: &str, format: &str, expected: Value| {
        let file = format!(
            "{}/../arma-file-formats/tests/{path}",
            env!("CARGO_MANIFEST_DIR")
        );
        let info: Value = serde_json::from_str(&ok(&["info", "--json", &file])).unwrap();
        assert_eq!(info["format"], format, "{path}");
        assert_eq!(info["size"], fs::metadata(&file).unwrap().len(), "{path}");
        for (key, value) in expected.as_object().unwrap() {
            assert_eq!(info[key], *value, "{path}: {key}");
        }
    };

    let enfusion = |path: &str, format: &str, expected: Value| {
        check(&format!("enfusion/{path}"), format, expected);
    };
    enfusion(
        "anm_probes/p_t.anm",
        "ANM animation",
        json!({"version": "Set7", "frames": 2, "fps": 30, "bones": 1}),
    );
    enfusion(
        "ent_probes/probe.ent",
        "binary world",
        json!({"version": 1, "classes": {"GenericEntity": 6}}),
    );
    enfusion(
        "fnt_probes/roboto_bitmap.fnt",
        "FNT font",
        json!({"name": "roboto_bitmap_3224", "font_size": 24, "glyphs": 96}),
    );
    enfusion(
        "rdb_probes/probe.rdb",
        "resource database",
        json!({"files": 13, "directories": 5, "extensions": {"conf": 11, "gproj": 1, "st": 1}}),
    );
    enfusion(
        "smap_probes/probe.smap",
        "sound map (grid)",
        json!({"cells": [90, 90], "cell_size": 10.0}),
    );
    enfusion(
        "smd_probes/probe.smd",
        "shore map",
        json!({"tile_map": [5, 5], "tiles": 23}),
    );
    enfusion(
        "terr_probes/probe.terr",
        "terrain",
        json!({"size_meters": [384.0, 192.0], "vertices": [257, 129], "tiles": [4, 2]}),
    );
    enfusion(
        "terr_probes/probe_0.ttile",
        "terrain tile",
        json!({"heights": 4225, "blocks": 4, "grass": false}),
    );
    enfusion(
        "topo_probes/hills.topo",
        "map topology",
        json!({"roads": 0, "hills": 6}),
    );
    enfusion(
        "xob_probes/quad.xob",
        "XOB model",
        json!({
            "bounds_max": [1.0, 0.5, 0.0],
            "lods": [{"triangles": 2, "vertices": 4, "sections": 1}],
            "materials": {"QuadMat": "{ABB73AE03B03C7D3}Assets/Probes/Data/QuadMat.emat"},
        }),
    );
    enfusion(
        "test-data/edds_in/5888C09A875F1300_flow.edds",
        "EDDS texture",
        json!({"type": "L8", "width": 4, "height": 108, "mipmaps": 7, "depth": null}),
    );
    enfusion(
        "test-data/navmesh_in/SF-Tutorial.nmn",
        "navmesh",
        json!({"iff_version": 3, "tile_size": [24.0, 24.0], "tiles": 100}),
    );
    enfusion(
        "test-data/navmesh_in/.NavData/LowResCain/navData_630.ntile",
        "navmesh tiles",
        json!({"iff_version": 3, "tiles": 1, "polygons": 1}),
    );
    enfusion(
        "test-data/navmesh_in/.NavData/CTI_Campaign_Arland_vehicles/navData_1159.ntile",
        "navmesh tiles",
        json!({"iff_version": 2, "tiles": 17, "polygons": 17}),
    );
    enfusion(
        "test-data/snd_in/MU_Jingle_Win_01.snd",
        "SND music (Opus)",
        json!({"channels": 2, "sample_rate": 48000, "packets": 47}),
    );
    enfusion(
        "test-data/stars_in/star_database.stars",
        "star catalog",
        json!({"stars": 128_503}),
    );

    let real_virtuality = |path: &str, format: &str, expected: Value| {
        check(
            &format!("real_virtuality/test-data/{path}"),
            format,
            expected,
        );
    };
    real_virtuality(
        "fxy_in/Purista10.fxy",
        "FXY font",
        json!({"version": "0x101", "glyphs": 464, "pages": null}),
    );
    real_virtuality(
        "fxy_in/Purista-Bold10.fxy",
        "FXY font",
        json!({"version": "0x102", "glyphs": 518, "pages": 4}),
    );
    real_virtuality(
        "lip_in/a_m03_50_reinf_dead_MIL_0.lip",
        "lip sync",
        json!({"frame": 0.04, "keys": 0}),
    );
    real_virtuality(
        "mlod_in/o2script_all.p3d",
        "P3D model (MLOD)",
        json!({
            "lods": [
                {"resolution": 1.5, "points": 5, "faces": 2, "selections": 1},
                {"resolution": 1e13, "points": 4, "faces": 1, "selections": 0},
            ],
            "textures": ["a3\\data_f\\white_ca.paa", "tri_co.paa"],
            "named_properties": ["class=house", "map=building"],
        }),
    );
    real_virtuality(
        "p3d_in/WW2_pond_big_w.p3d",
        "P3D model (ODOL)",
        json!({"version": 58, "named_properties": ["class=pond"], "skeleton": null}),
    );
    // 10001 is no known LOD
    real_virtuality(
        "p3d_in/farmwall.p3d",
        "P3D model (ODOL)",
        json!({"version": 40}),
    );
    // Compressed as a whole
    real_virtuality(
        "p3d_in/fbbear.p3d",
        "P3D model (ODOL)",
        json!({"version": 73}),
    );
    real_virtuality(
        "pbo_in/AFF_TEST_KEY.bikey",
        "public key",
        json!({"authority": "RVFF_TEST_KEY"}),
    );
    real_virtuality(
        "pbo_in/AFF_TEST_KEY.biprivatekey",
        "private key",
        json!({"authority": "RVFF_TEST_KEY"}),
    );
    real_virtuality(
        "pbo_in/grad_adminMessages.pbo.AFF_TEST_KEY.bisign",
        "signature",
        json!({"authority": "RVFF_TEST_KEY", "version": 3}),
    );
    real_virtuality(
        "rap_in/roadslib_lzss.cfg",
        "compressed config",
        json!({"classes": ["RoadTypesLibrary"]}),
    );
    real_virtuality(
        "rap_in/define.rvmat",
        "config text",
        json!({"lines": 13, "properties": ["ambient", "diffuse", "forcedDiffuse"]}),
    );
    real_virtuality(
        "rtm_in/catshark_swimcycle_long.rtm",
        "RTM animation",
        json!({"frames": 21, "bones": 4}),
    );
    real_virtuality(
        "rtm_in/binarize/m_dup_out.rtm",
        "RTM animation (binarized)",
        json!({"version": 5, "frames": 5, "bones": 1, "keystones": 4}),
    );
    real_virtuality(
        "sqfc_in/fn_dbSymbolClass.sqfc",
        "compiled script",
        json!({
            "source_files": ["\\A3\\Functions_F\\Database\\fn_dbSymbolClass.sqf"],
            "constants": 3,
            "instructions": 2,
        }),
    );
    real_virtuality(
        "stringtable_in/binarize/empty.bin",
        "binarized stringtable",
        json!({"keys": 0, "languages": []}),
    );
    real_virtuality(
        "texheaders_in/editor_f/texHeaders.bin",
        "texture headers",
        json!({"version": 1, "textures": 1}),
    );
    real_virtuality(
        "texheaders_in/textures/obloha.pac",
        "PAA texture",
        json!({"type": "DXT1", "width": 4, "height": 4, "mipmaps": 1}),
    );
    real_virtuality(
        "wrp_in/Ivachev.wrp",
        "WRP world (OPRW)",
        json!({"version": 25, "land_grid": [16, 16], "models": 112, "objects": 2098}),
    );
    real_virtuality(
        "wrp_in/angel.wrp",
        "WRP world (8WVR)",
        json!({"terrain_grid": [512, 512], "cell_size": 32.0, "objects": 62249}),
    );
    real_virtuality(
        "wss_in/wavtowss/noise_stereo_d8.wss",
        "WSS sound",
        json!({"channels": 2}),
    );
}

#[test]
fn ls() {
    let dir = temp_dir("cli_ls");
    let pbo = dir.join("a.pbo");
    write_pbo(&pbo, &[("ui\\a.paa", b"123"), ("ui\\b\x1b[31m.txt", b"")]);
    assert_eq!(
        ok(&["ls", str(&pbo)]),
        "         3  ui\\a.paa\n         0  ui\\b\\u{1b}[31m.txt\n"
    );
    assert_eq!(
        ok(&["ls", str(&pbo), "UI/*.paa"]),
        "         3  ui\\a.paa\n"
    );
    assert_eq!(ok(&["ls", str(&pbo), "nothing"]), "");

    let entries: Value = serde_json::from_str(&ok(&["ls", "--json", str(&pbo)])).unwrap();
    assert_eq!(entries[0]["path"], "ui\\a.paa");
    assert_eq!(entries[0]["stored_size"], 3);
    assert!(
        entries[0]["timestamp"]
            .as_str()
            .unwrap()
            .starts_with("2023-11-14")
    );

    assert_eq!(ok(&["ls", PROBE_PAK]).lines().count(), 9);
    assert!(err(&["ls", file!()]).contains("cli.rs"));
}

#[test]
fn cat() {
    let dir = temp_dir("cli_cat");
    let pbo = dir.join("a.pbo");
    write_pbo(
        &pbo,
        &[
            ("sub\\config.bin", &rapified_config()),
            ("a.sqf", b"x = 1;\n"),
            ("a.paa", b"\x01\xff\0\0"),
        ],
    );
    let pbo = str(&pbo);
    let source = "class A\n{\n    x = 1;\n};\n";
    for path in [
        "sub\\config.bin",
        "Sub/Config.BIN",
        "/x/test/sub/config.bin",
    ] {
        assert_eq!(ok(&["cat", pbo, path]), source);
    }
    assert_eq!(ok(&["cat", pbo, "a.sqf"]), "x = 1;\n");
    assert!(err(&["cat", pbo, "a.paa"]).contains("not a text file"));
    assert!(err(&["cat", pbo, "b.sqf"]).contains("no file `b.sqf`"));
    let raw = aff(&["cat", "--raw", pbo, "a.paa"]);
    assert_eq!(raw.stdout, b"\x01\xff\0\0");

    let config = dir.join("config.bin");
    fs::write(&config, rapified_config()).unwrap();
    assert_eq!(ok(&["cat", str(&config)]), source);

    assert!(ok(&["cat", PROBE_PAK, "scripts/game/pp_hello.c"]).contains("Hello"));
}

/// Some worlds are LZSS compressed as a whole.
#[test]
fn info_compressed_world() {
    let world = fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../arma-file-formats/tests/real_virtuality/test-data/wrp_in/Ivachev.wrp"
    ))
    .unwrap();
    // Only literals, 8 after each flag byte, and the sum of the bytes at the end
    let mut compressed = Vec::new();
    for literals in world.chunks(8) {
        compressed.push(0xff);
        compressed.extend(literals);
    }
    let sum: u32 = world.iter().map(|byte| u32::from(*byte)).sum();
    compressed.extend(sum.to_le_bytes());

    let file = temp_dir("cli_info_compressed_world").join("a.wrp");
    fs::write(&file, compressed).unwrap();
    let info: Value = serde_json::from_str(&ok(&["info", "--json", str(&file)])).unwrap();
    assert_eq!(info["format"], "WRP world (OPRW)");
    assert_eq!(info["objects"], 2098);
}

/// As in `aff cat x.txt | head`: the reader is gone before everything is written.
#[test]
fn closed_pipe() {
    let dir = temp_dir("cli_closed_pipe");
    let text = dir.join("a.txt");
    // More than fits into a pipe
    fs::write(&text, "line\n".repeat(1_000_000)).unwrap();
    let mut aff = Command::new(env!("CARGO_BIN_EXE_aff"))
        .args(["cat", str(&text)])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(aff.stdout.take());
    let output = aff.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

#[test]
fn extract() {
    let dir = temp_dir("cli_extract");
    let pbo = dir.join("a.pbo");
    write_pbo(&pbo, &[("a\\b.txt", b"1"), ("c.sqf", b"22")]);
    let out = dir.join("out");
    let (pbo, out_arg) = (str(&pbo), str(&out));

    assert!(ok(&["extract", pbo, out_arg, "*.txt"]).starts_with("1 files, 1 bytes"));
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"1");
    assert!(!out.join("c.sqf").exists());

    // Nothing is written when one of the files exists
    fs::write(out.join("a/b.txt"), "mine").unwrap();
    assert!(err(&["extract", pbo, out_arg]).contains("1 of 2 files exist already"));
    assert!(!out.join("c.sqf").exists());
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"mine");
    ok(&["extract", "--force", pbo, out_arg]);
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"1");
    assert_eq!(fs::read(out.join("c.sqf")).unwrap(), b"22");

    assert!(err(&["extract", pbo, out_arg, "nothing"]).contains("no files match"));
    let text = out.join("a/b.txt");
    assert!(err(&["extract", str(&text), out_arg]).contains("not a PBO or PAK archive"));

    // The other files are still written when one fails
    let out = dir.join("blocked");
    fs::create_dir_all(out.join("c.sqf")).unwrap();
    let output = aff(&["extract", "--force", pbo, str(&out)]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("1 files, 1 bytes"));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("error: c.sqf: "));
    assert_eq!(fs::read(out.join("a/b.txt")).unwrap(), b"1");

    let out = dir.join("pak");
    assert!(ok(&["extract", PROBE_PAK, str(&out)]).starts_with("9 files, 158010 bytes"));
    let big = fs::read(out.join("Scripts/Game/Deep/Nested/Dir/PP_Big.c")).unwrap();
    assert_eq!(big.len(), 157_893);
}

#[test]
fn extract_hostile_paths() {
    let dir = temp_dir("cli_extract_hostile");
    let pbo = dir.join("a.pbo");
    write_pbo(
        &pbo,
        &[
            ("..\\..\\up.txt", b"1"),
            ("c:\\drive.txt", b"2"),
            ("/root.txt", b"3"),
            ("nul", b"4"),
            ("same/file.txt", b"5"),
            ("same\\file.txt", b"6"),
            ("..", b"7"),
        ],
    );
    let out = dir.join("in/out");
    let output = aff(&["extract", str(&pbo), str(&out)]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("5 files, 5 bytes"));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(errors.lines().count(), 2, "{errors}");
    assert!(errors.contains("same\\file.txt: would be written to the same file"));
    assert!(errors.contains("..: the path has no file name"));

    for (path, data) in [
        ("up.txt", "1"),
        ("c_/drive.txt", "2"),
        ("root.txt", "3"),
        ("_nul", "4"),
        ("same/file.txt", "5"),
    ] {
        assert_eq!(fs::read_to_string(out.join(path)).unwrap(), data, "{path}");
    }
    // Next to the PBO there is only the folder it was extracted to
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    assert_eq!(fs::read_dir(dir.join("in")).unwrap().count(), 1);
}
