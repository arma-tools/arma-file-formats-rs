//! Recognizes a file and summarizes it.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Read, Seek, SeekFrom},
};

use anyhow::{Context, Result, bail};
use arma_file_formats::{
    enfusion::{
        anm::Anm,
        edds::RawEdds,
        ent::Ent,
        fnt::Fnt,
        navmesh::{NMN_MAGIC, Nmn, Ntile, NtileV2},
        pak::{Pak, PakCompression},
        rdb::Rdb,
        smap::Smap,
        smd::Smd,
        snd::Snd,
        stars::StarCatalog,
        terr::Terr,
        text,
        topo::Topo,
        ttile::Ttile,
        xob::Xob,
    },
    real_virtuality::{
        fxy::Fxy,
        lip::Lip,
        p3d::{Lod, ODOL, ResolutionEnum, mlod::Mlod},
        paa::Paa,
        pbo::PboReader,
        rap::{Cfg, CfgEntry},
        rtm::RtmFile,
        sign::{PrivateKey, PublicKey, Signature},
        sqfc::Sqfc,
        stringtable::Stringtable,
        texheaders::TexHeaders,
        wrp::{OPRW, WVR8},
        wss::Wss,
    },
};
use serde_json::{Map, Value, json};

use crate::{
    archive::{PBO_MAGIC, is_pak},
    text::{as_text, is_rapified},
};

/// Extensions of Real Virtuality configs, as text or compressed as a whole.
const CONFIG_EXTENSIONS: [&str; 9] = [
    "cpp", "hpp", "inc", "cfg", "ext", "rvmat", "bisurf", "sqm", "bin",
];

/// Name of the format and what there is to know about the file.
type Details = Result<(&'static str, Value)>;

/// The first 16 bytes of a file, or all of a shorter one. `input` is at the start afterwards.
pub fn read_head(input: &mut (impl Read + Seek)) -> Result<Vec<u8>> {
    let mut head = Vec::new();
    input.rewind()?;
    input.by_ref().take(16).read_to_end(&mut head)?;
    input.rewind()?;
    Ok(head)
}

/// Summary of the file `name` with the contents `input`: always `format` and `size`, the rest
/// depends on the format. Only the directory of archives is read.
pub fn describe(name: &str, input: &mut (impl Read + Seek)) -> Result<Map<String, Value>> {
    let size = input.seek(SeekFrom::End(0))?;
    let head = read_head(input)?;
    let (format, details) = details(&extension(name).unwrap_or_default(), &head, input)?;

    let mut info = Map::new();
    info.insert("format".to_owned(), json!(format));
    info.insert("size".to_owned(), json!(size));
    let details = details.as_object().cloned().unwrap_or_default();
    info.extend(details.into_iter().filter(|(_, value)| !value.is_null()));
    Ok(info)
}

/// Goes by the magic where a format has one, otherwise by the extension.
fn details(extension: &str, head: &[u8], input: &mut (impl Read + Seek)) -> Details {
    if head.starts_with(PBO_MAGIC) {
        return pbo(input);
    }
    if is_pak(head) {
        return pak(input);
    }
    if is_rapified(head) {
        return rapified(input);
    }
    if head.starts_with(b"FORM") {
        match head.get(8..12).unwrap_or_default() {
            b"RDBC" => return rdb(input),
            b"XOB9" => return xob(input),
            b"ANIM" => return anm(input),
            b"TERR" if extension == "ttile" => return ttile(input),
            b"TERR" => return terr(input),
            b"SMDF" => return smd(input),
            b"SMAP" => return smap(input),
            b"STAR" => return stars(input),
            b"NAVD" => return ntile(input),
            [b'F', b'N', b'T', _] => return fnt(input),
            _ => {}
        }
    }
    if head.starts_with(b"RIFF") && head.get(8..12) == Some(b"OPUS") {
        return snd(input);
    }
    match head.get(..4).unwrap_or_default() {
        b"DDS " => return edds(input),
        b"EBIN" => return ent(input),
        b"TOPO" => return topo(input),
        magic if magic == NMN_MAGIC.to_le_bytes() => return nmn(input),
        b"MLOD" => return mlod(input),
        b"ODOL" => return odol(input),
        b"OPRW" => return oprw(input),
        b"8WVR" => return wvr8(input),
        b"BLMX" => return stringtable(input),
        b"0DHT" => return texheaders(input),
        b"WSS0" => return wss(input),
        b"BIFo" => return fxy(input),
        b"RTM_" | b"BMTR" => return rtm(input),
        _ => {}
    }
    match extension {
        "paa" | "pac" => paa(input),
        // Compressed as a whole, the magic is not at the start
        "p3d" => odol(input),
        "wrp" => oprw(input),
        "sqfc" => sqfc(input),
        "smap" => smap(input),
        "lip" => lip(input),
        "bikey" => {
            let key = PublicKey::from_stream(input)?;
            Ok((
                "public key",
                json!({"authority": key.authority.to_string()}),
            ))
        }
        "biprivatekey" => {
            let key = PrivateKey::from_stream(input)?;
            Ok((
                "private key",
                json!({"authority": key.authority.to_string()}),
            ))
        }
        "bisign" => {
            let signature = Signature::from_stream(input)?;
            Ok((
                "signature",
                json!({
                    "authority": signature.authority.to_string(),
                    "version": signature.version as u32,
                }),
            ))
        }
        _ => {
            let mut data = Vec::new();
            input.read_to_end(&mut data)?;
            other(extension, &data)
        }
    }
}

// Archives

fn pbo(input: &mut (impl Read + Seek)) -> Details {
    let pbo = PboReader::from_stream(input)?.pbo;
    let properties: Map<_, _> = pbo
        .properties
        .iter()
        .map(|(key, value)| (key.clone(), json!(value)))
        .collect();
    let entries = || pbo.entries.values();
    Ok((
        "PBO archive",
        json!({
            "files": entries().count(),
            "unpacked_size": entries().map(|e| u64::from(e.size())).sum::<u64>(),
            "compressed_files": entries().filter(|e| e.size() != e.stored_size()).count(),
            "properties": properties,
            "extensions": extensions(pbo.entries.keys().map(String::as_str)),
        }),
    ))
}

fn pak(input: &mut (impl Read + Seek)) -> Details {
    let pak = Pak::from_stream(input)?;
    let compressed = pak
        .entries
        .iter()
        .filter(|e| matches!(e.compression, PakCompression::Zlib { .. }));
    Ok((
        "PAK archive",
        json!({
            "files": pak.entries.len(),
            "unpacked_size": pak.entries.iter().map(|e| u64::from(e.size)).sum::<u64>(),
            "compressed_files": compressed.count(),
            "extensions": extensions(pak.entries.iter().map(|e| &*e.path)),
        }),
    ))
}

// Real Virtuality

fn rapified(input: &mut (impl Read + Seek)) -> Details {
    Ok(("rapified config", config(&Cfg::read(input)?)))
}

fn config(cfg: &Cfg) -> Value {
    let class_names = |entries: &[CfgEntry]| -> Vec<String> {
        entries
            .iter()
            .filter_map(CfgEntry::as_class)
            .map(|class| class.name)
            .collect()
    };
    let patches = cfg
        .entries
        .iter()
        .filter_map(CfgEntry::as_class)
        .find(|class| class.name.eq_ignore_ascii_case("CfgPatches"))
        .map(|class| class_names(&class.entries));
    let properties: Vec<String> = cfg
        .entries
        .iter()
        .filter_map(CfgEntry::as_property)
        .map(|property| property.name)
        .collect();
    json!({
        "patches": patches,
        "classes": class_names(&cfg.entries),
        "properties": properties,
        "enum_values": (!cfg.enums.is_empty()).then_some(cfg.enums.len()),
    })
}

fn odol(input: &mut (impl Read + Seek)) -> Details {
    let odol = ODOL::from_stream(input)?;
    let model = &odol.model_info;
    let lods: Vec<_> = odol
        .resolutions
        .iter()
        .zip(&odol.lods)
        .map(|(resolution, lod)| {
            let kind = match resolution.res {
                ResolutionEnum::Unknown(_) => "Unknown".to_owned(),
                known => format!("{known:?}"),
            };
            json!({
                "lod": kind,
                "resolution": number(resolution.value),
                "vertices": lod.vertices.len(),
                "faces": lod.faces.len(),
                "sections": lod.sections.len(),
                "selections": lod.named_selection.len(),
            })
        })
        .collect();
    let from_lods = |strings: fn(&Lod) -> Vec<String>| names(odol.lods.iter().flat_map(strings));
    let skeleton = model.skeleton.name.to_string();
    let prefix = odol.p3d_prefix.as_ref().map(ToString::to_string);
    let (min, max) = (&model.bbox_min_pos, &model.bbox_max_pos);
    Ok((
        "P3D model (ODOL)",
        json!({
            "version": odol.version,
            "prefix": prefix.filter(|prefix| !prefix.is_empty()),
            "bounds_min": numbers([min.x, min.y, min.z]),
            "bounds_max": numbers([max.x, max.y, max.z]),
            "mass": number(model.mass),
            "skeleton": (!skeleton.is_empty()).then_some(skeleton),
            "bones": model.skeleton.skeleton_bones.len(),
            "animations": odol.animations.is_some(),
            "lods": lods,
            "textures": from_lods(|lod| lod.textures.iter().map(ToString::to_string).collect()),
            "materials": from_lods(|lod| {
                lod.materials.iter().map(|m| m.material_name.to_string()).collect()
            }),
            "proxies": from_lods(|lod| {
                lod.proxies.iter().map(|p| p.proxy_model.to_string()).collect()
            }),
            "named_properties": from_lods(|lod| {
                lod.named_properties
                    .iter()
                    .map(|p| format!("{}={}", p.property, p.value))
                    .collect()
            }),
        }),
    ))
}

fn mlod(input: &mut (impl Read + Seek)) -> Details {
    let mlod = Mlod::from(input)?;
    let lods: Vec<_> = mlod
        .lods
        .iter()
        .map(|lod| {
            json!({
                "resolution": number(lod.resolution),
                "points": lod.points.len(),
                "faces": lod.faces.len(),
                "selections": lod.named_selections().count(),
            })
        })
        .collect();
    let faces = || mlod.lods.iter().flat_map(|lod| &lod.faces);
    let properties = mlod.lods.iter().flat_map(|lod| lod.properties());
    Ok((
        "P3D model (MLOD)",
        json!({
            "lods": lods,
            "textures": names(faces().map(|face| face.texture.clone())),
            "materials": names(faces().map(|face| face.material.clone())),
            "named_properties": names(properties.map(|(name, value)| format!("{name}={value}"))),
        }),
    ))
}

fn paa(input: &mut (impl Read + Seek)) -> Details {
    // Only the headers, no file has a mipmap with this index
    let paa = Paa::from_reader(input, Some(&[u32::MAX]))?;
    let largest = paa.mipmaps.first();
    Ok((
        "PAA texture",
        json!({
            "type": format!("{:?}", paa.magic_number),
            "width": largest.map(|m| m.width),
            "height": largest.map(|m| m.height),
            "mipmaps": paa.mipmaps.len(),
        }),
    ))
}

fn oprw(input: &mut (impl Read + Seek)) -> Details {
    let world = OPRW::from_read(input)?;
    Ok((
        "WRP world (OPRW)",
        json!({
            "version": world.version,
            "land_grid": world.layer_size_x.zip(world.layer_size_y).map(|(x, y)| [x, y]),
            "terrain_grid": world.map_size_x.zip(world.map_size_y).map(|(x, y)| [x, y]),
            "land_cell_size": world.layer_cell_size.map(number),
            "materials": world.texures.len(),
            "models": world.models.len(),
            "objects": world.objects.len(),
            "mountains": world.mountains.len(),
        }),
    ))
}

fn wvr8(input: &mut (impl Read + Seek)) -> Details {
    let world = WVR8::from_read(input)?;
    let header = &world.header;
    Ok((
        "WRP world (8WVR)",
        json!({
            "texture_grid": [header.texture_grid_size.x, header.texture_grid_size.y],
            "terrain_grid": [header.terrain_grid_size.x, header.terrain_grid_size.y],
            "cell_size": number(header.cell_size),
            "materials": world.rvmat_layer.materials.len(),
            "objects": world.objects.len(),
        }),
    ))
}

fn rtm(input: &mut (impl Read + Seek)) -> Details {
    Ok(match RtmFile::from(input)? {
        RtmFile::Plain(rtm) => (
            "RTM animation",
            json!({
                "frames": rtm.frames.len(),
                "bones": rtm.bones.len(),
                "step": numbers(rtm.step),
            }),
        ),
        RtmFile::Binarized(rtm) => (
            "RTM animation (binarized)",
            json!({
                "version": rtm.version,
                "frames": rtm.frames.len(),
                "bones": rtm.bones.len(),
                "step": numbers(rtm.step),
                "keystones": rtm.keystones.len(),
            }),
        ),
    })
}

fn stringtable(input: &mut (impl Read + Seek)) -> Details {
    let table = Stringtable::from(input)?;
    let languages: Vec<_> = table.languages.iter().map(|l| &l.name).collect();
    Ok((
        "binarized stringtable",
        json!({"keys": table.keys.len(), "languages": languages}),
    ))
}

fn texheaders(input: &mut (impl Read + Seek)) -> Details {
    let headers = TexHeaders::from(input)?;
    Ok((
        "texture headers",
        json!({"version": headers.version, "textures": headers.textures.len()}),
    ))
}

fn wss(input: &mut (impl Read + Seek)) -> Details {
    let wss = Wss::from(input)?;
    Ok((
        "WSS sound",
        json!({
            "compression": format!("{:?}", wss.compression),
            "channels": wss.format.channels,
            "sample_rate": wss.format.sample_rate,
            "bits_per_sample": wss.format.bits_per_sample,
            "seconds": number(wss.duration().as_secs_f32()),
        }),
    ))
}

fn lip(input: &mut (impl Read + Seek)) -> Details {
    let lip = Lip::from(input)?;
    Ok((
        "lip sync",
        json!({"frame": lip.frame, "keys": lip.keys.len(), "end": lip.end}),
    ))
}

fn fxy(input: &mut (impl Read + Seek)) -> Details {
    let fxy = Fxy::from(input)?;
    let (glyphs, pages) = match &fxy {
        Fxy::V1 { cells } => (cells.len(), None),
        Fxy::V2 { pages } => (
            pages.iter().map(|page| page.glyphs.len()).sum(),
            Some(pages.len()),
        ),
    };
    Ok((
        "FXY font",
        json!({"version": format!("{:#x}", fxy.version()), "glyphs": glyphs, "pages": pages}),
    ))
}

fn sqfc(input: &mut (impl Read + Seek)) -> Details {
    let script = Sqfc::from(input)?;
    Ok((
        "compiled script",
        json!({
            "version": script.version,
            "source_files": script.files,
            "constants": script.constants.len(),
            "instructions": script.code().map(|code| code.instructions.len()),
            "compressed": script.compressed,
        }),
    ))
}

// Enfusion

fn rdb(input: &mut (impl Read + Seek)) -> Details {
    let rdb = Rdb::from(input)?;
    let files = || rdb.entries.iter().filter(|entry| !entry.is_directory());
    Ok((
        "resource database",
        json!({
            "version": rdb.version,
            "files": files().count(),
            "directories": rdb.entries.len() - files().count(),
            "tags": rdb.tags,
            "extensions": extensions(files().map(|entry| &*entry.path)),
        }),
    ))
}

fn xob(input: &mut (impl Read + Seek)) -> Details {
    let xob = Xob::from(input)?;
    let lods: Vec<_> = xob
        .head
        .lods
        .iter()
        .map(|lod| {
            let sections = || lod.sections.iter();
            json!({
                "triangles": sections().map(|s| u64::from(s.triangle_count)).sum::<u64>(),
                "vertices": sections().map(|s| u64::from(s.vertex_count)).sum::<u64>(),
                "sections": lod.sections.len(),
            })
        })
        .collect();
    let materials: Map<_, _> = xob
        .head
        .materials
        .iter()
        .map(|material| (material.name.clone(), json!(material.path)))
        .collect();
    let morphs: Vec<_> = xob.head.morphs.iter().map(|morph| &morph.name).collect();
    Ok((
        "XOB model",
        json!({
            "bounds_min": numbers(xob.head.bbox_min),
            "bounds_max": numbers(xob.head.bbox_max),
            "lods": lods,
            "materials": materials,
            "bones": xob.head.bones.len(),
            "colliders": xob.colliders.len(),
            "morphs": morphs,
        }),
    ))
}

fn anm(input: &mut (impl Read + Seek)) -> Details {
    let anm = Anm::from(input)?;
    Ok((
        "ANM animation",
        json!({
            "version": format!("{:?}", anm.version),
            "frames": anm.frames,
            "fps": anm.fps,
            "seconds": number(anm.duration()),
            "bones": anm.bones.len(),
            "events": anm.events.is_some(),
        }),
    ))
}

fn edds(input: &mut (impl Read + Seek)) -> Details {
    let edds = RawEdds::from(input)?;
    let depth = edds.mipmaps.iter().map(|m| m.depth).max();
    Ok((
        "EDDS texture",
        json!({
            "type": format!("{:?}", edds.format),
            "width": edds.header.width,
            "height": edds.header.height,
            "depth": depth.filter(|depth| *depth > 1),
            "mipmaps": edds.mipmaps.len(),
        }),
    ))
}

fn ent(input: &mut (impl Read + Seek)) -> Details {
    let world = Ent::from(input)?;
    let entities = world.entities();
    Ok((
        "binary world",
        json!({
            "version": world.version,
            "parent_world": world.sub_scene_parent().map(|guid| format!("{{{guid:016X}}}")),
            "entities": entities.len(),
            "classes": counts(entities.iter().map(|entity| entity.class.to_owned())),
        }),
    ))
}

fn topo(input: &mut (impl Read + Seek)) -> Details {
    let topo = Topo::from(input)?;
    // The first LOD has the most
    Ok((
        "map topology",
        json!({
            "roads": topo.roads.lods.first().map(Vec::len),
            "buildings": topo.buildings.first().map(|b| b.footprints.len()),
            "water_bodies": topo.water.first().map(Vec::len),
            "power_lines": topo.power_lines.first().map(Vec::len),
            "hills": topo.hills.as_ref().map(Vec::len),
        }),
    ))
}

fn terr(input: &mut (impl Read + Seek)) -> Details {
    let terrain = Terr::from(input)?;
    Ok((
        "terrain",
        json!({
            "version": terrain.version,
            "size_meters": numbers(terrain.head.size_meters()),
            "vertices": [terrain.head.vertices_x, terrain.head.vertices_z],
            "cell_size": number(terrain.head.grid_cell_size),
            "tiles": terrain.head.tiles(),
            "materials": terrain.materials,
        }),
    ))
}

fn ttile(input: &mut (impl Read + Seek)) -> Details {
    let tile = Ttile::from(input)?;
    Ok((
        "terrain tile",
        json!({
            "version": tile.version,
            "heights": tile.heights.len(),
            "blocks": tile.lods.len(),
            "grass": tile.grass.is_some(),
        }),
    ))
}

fn smd(input: &mut (impl Read + Seek)) -> Details {
    let map = Smd::from(input)?;
    Ok((
        "shore map",
        json!({
            "version": map.version,
            "min": numbers(map.head.min),
            "max": numbers(map.head.max),
            "tile_map": [map.tile_map.width, map.tile_map.height],
            "tiles": map.head.tile_count,
        }),
    ))
}

fn smap(input: &mut (impl Read + Seek)) -> Details {
    Ok(match Smap::from(input)? {
        Smap::Grid(grid) => (
            "sound map (grid)",
            json!({
                "cells": [grid.cells_x, grid.cells_z],
                "cell_size": number(grid.cell_size),
                "min": numbers(grid.min),
                "max": numbers(grid.max),
            }),
        ),
        Smap::Layers(map) => {
            let layers: Vec<_> = map
                .layers
                .iter()
                .map(|layer| {
                    json!({
                        "tag": String::from_utf8_lossy(&layer.tag),
                        "blocks": [layer.blocks_x, layer.blocks_z],
                    })
                })
                .collect();
            (
                "sound map (layers)",
                json!({
                    "version": map.version,
                    "min": numbers(map.min),
                    "max": numbers(map.max),
                    "layers": layers,
                }),
            )
        }
    })
}

fn snd(input: &mut (impl Read + Seek)) -> Details {
    let snd = Snd::from(input)?;
    Ok((
        "SND music (Opus)",
        json!({
            "channels": snd.format.channels,
            "sample_rate": snd.format.sample_rate,
            "packets": snd.packets.len(),
            "seconds": number(snd.duration().as_secs_f32()),
        }),
    ))
}

fn stars(input: &mut (impl Read + Seek)) -> Details {
    let catalog = StarCatalog::from(input)?;
    Ok(("star catalog", json!({"stars": catalog.stars.len()})))
}

fn fnt(input: &mut (impl Read + Seek)) -> Details {
    let font = Fnt::from(input)?;
    Ok((
        "FNT font",
        json!({
            "version": font.version,
            "name": font.head.name,
            "font_size": font.head.size,
            "type": font.head.metrics.map(|metrics| format!("{:?}", metrics.font_type)),
            "glyphs": font.glyphs.len(),
            "kerning_pairs": font.kerning.len(),
        }),
    ))
}

fn nmn(input: &mut (impl Read + Seek)) -> Details {
    let mesh = Nmn::from(input)?;
    Ok((
        "navmesh",
        json!({
            "iff_version": mesh.iff_version,
            "path": mesh.path,
            "origin": numbers(mesh.params.origin),
            "tile_size": numbers([mesh.params.tile_width, mesh.params.tile_height]),
            "tiles": mesh.tiles.len(),
        }),
    ))
}

fn ntile(input: &mut (impl Read + Seek)) -> Details {
    let (iff_version, tiles, polygons): (_, _, usize) = match Ntile::from(input) {
        Ok(file) => {
            let tiles: Vec<_> = file.tiles.iter().flatten().collect();
            let polygons = tiles.iter().map(|tile| tile.polys.len()).sum();
            (3, tiles.len(), polygons)
        }
        // The files of older navmeshes have the same header
        Err(error) => {
            input.rewind()?;
            let file = NtileV2::from(input).map_err(|_| error)?;
            let tiles: Vec<_> = file.tiles.iter().flatten().collect();
            let polygons = tiles.iter().map(|tile| tile.polys.len()).sum();
            (2, tiles.len(), polygons)
        }
    };
    Ok((
        "navmesh tiles",
        json!({"iff_version": iff_version, "tiles": tiles, "polygons": polygons}),
    ))
}

// Everything without a magic or an extension of its own

fn other(extension: &str, data: &[u8]) -> Details {
    let is_config = CONFIG_EXTENSIONS.contains(&extension);
    let Ok(text) = as_text(data) else {
        if is_config && let Ok(cfg) = Cfg::read(&mut Cursor::new(data)) {
            return Ok(("compressed config", config(&cfg)));
        }
        let start: Vec<_> = data.iter().take(16).map(|b| format!("{b:02X}")).collect();
        bail!("unknown format, starts with {}", start.join(" "));
    };
    let lines = text.lines().count();

    if is_config {
        let mut details = Map::new();
        details.insert("lines".to_owned(), json!(lines));
        // Configs that include others or need their macros can't be parsed on their own
        match Cfg::parse_config(&text) {
            Ok(cfg) => {
                let config = config(&cfg);
                details.extend(config.as_object().context("no object")?.clone());
            }
            Err(error) => {
                details.insert("parse_error".to_owned(), json!(error.to_string()));
            }
        }
        return Ok(("config text", Value::Object(details)));
    }
    if let Ok(object) = text::Object::parse(text.trim_start_matches('\u{feff}'))
        && object.class.is_some()
        // A single word is an object too
        && text.contains('{')
    {
        return Ok((
            "Enfusion text resource",
            json!({
                "lines": lines,
                "class": object.class,
                "parent": object.parent,
                "id": object.id,
                "entries": names(object.entries.iter().map(|entry| entry.key.clone())),
            }),
        ));
    }
    Ok(("text", json!({"lines": lines})))
}

// Helpers

/// An `f32` with only the digits it has, `null` if it is not finite.
fn number(value: f32) -> Value {
    value
        .to_string()
        .parse::<f64>()
        .map_or(Value::Null, |value| json!(value))
}

fn numbers<const N: usize>(values: [f32; N]) -> Value {
    Value::Array(values.map(number).to_vec())
}

/// Sorted, without duplicates and empty ones.
fn names(names: impl Iterator<Item = String>) -> BTreeSet<String> {
    names.filter(|name| !name.is_empty()).collect()
}

/// How often each of the names appears, only the 30 most frequent ones.
fn counts(names: impl Iterator<Item = String>) -> Value {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for name in names {
        *counts.entry(name).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let rest = counts.split_off(counts.len().min(30));
    let mut result: Map<_, _> = counts
        .into_iter()
        .map(|(name, count)| (name, json!(count)))
        .collect();
    if !rest.is_empty() {
        let sum: usize = rest.iter().map(|(_, count)| count).sum();
        result.insert(format!("({} others)", rest.len()), json!(sum));
    }
    Value::Object(result)
}

fn extension(path: &str) -> Option<String> {
    let name = path.rsplit(['\\', '/']).next()?;
    Some(name.rsplit_once('.')?.1.to_lowercase())
}

fn extensions<'a>(paths: impl Iterator<Item = &'a str>) -> Value {
    counts(paths.map(|path| extension(path).unwrap_or_else(|| "(none)".to_owned())))
}
