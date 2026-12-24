//! Step 9.2b — optional real KR asset binding (`GOONZU_ASSET_DIR`).
//!
//! The demo scene is built from in-tree fixtures so every headless gate stays
//! reproducible (P5-C1: no gate may read a file that is not committed to the
//! repository). This module is the **operator-only** counterpart: when
//! [`ENV_ASSET_DIR`] points at a real client install, [`load_real_scene`]
//! reads the real `.map`, the real tile sheets, the real palette and the real
//! companion sprite from disk and hands them to the same scene builder. When
//! the variable is unset (or empty) [`resolve_asset_dir`] returns `None` and
//! `window::build_scene` keeps the synthetic path byte for byte, so all five
//! mandatory gates stay green with the variable cleared.
//!
//! # Verified layout of the real assets (probe, 2026-12-23)
//!
//! All four formats decode cleanly through the Step 7.1 decoders — no header
//! or format mismatch. Three findings drove the design:
//!
//! 1. **`draw_info` carries four independent bytes**, not two: `unique` in
//!    bits 24-31 (`Map-Layor.cpp:67-86`, `SetDrawInfo_Unique`), `ref` in
//!    16-23 (`:89-99`), `file` in 8-15 (`:110-120`), `font` in 0-7
//!    (`:132-151`). The in-tree gate fixture already packs exactly this word
//!    (`draw_map.rs`'s `draw_info()` helper), so the production decode is
//!    extended rather than reinvented.
//! 2. **`ref` is a running row index into `TileSetInfo.txt`, and it is stale
//!    in the shipped copy.** `TileSet.cpp:329-355` numbers rows in file order
//!    (`pclTileInfo[index]`) and keeps a separate `siTileRef[unique] = index`.
//!    In `Goonzu_kr_last` the map's own `unique` byte resolves exactly — `53`
//!    -> `Tile_New_Beginner1` (31 sheets, matching the 31 `file` values the
//!    map uses) and `90` -> `Tile_Default2` (1 sheet, matching `file = 0`) —
//!    while the stored `ref` `39` resolves to a 1-sheet tileset that cannot
//!    serve 31 sheets. Resolution therefore prefers `unique` and falls back to
//!    the row index only when `unique` is 0 or unknown.
//! 3. **Real v400 `.mpr` sheets ship `iImageNum = 0` with a fully populated
//!    `ImageInfo[256]` table.** `tile_new_beginner101.mpr` declares
//!    `iImageDataSize = 449940` and its 250 `ImageInfo` entries sum to exactly
//!    that, so `parse_header`'s count-driven slice reports an empty frame
//!    table while legacy indexes `clImgInfo[font].siStartPos` without ever
//!    consulting the count (`Graphic_TSpr.cpp:626-627`). Rather than change
//!    the 7.1 decoder, this module reads the fixed table directly and
//!    re-synthesizes a single-frame file image (`single_frame_file`) that
//!    the existing, fully tested `load_sprite` decodes — frame-exact tiles
//!    with zero change to `spr.rs`.
//!
//! Path convention is legacy's own (`TileSet.cpp:465`):
//! `Tile\<Name>\<Name><NN>.Mpr`, `NN` being the 1-based sheet number.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::draw_map::Tileset;
use super::map::{parse_map, MapFile};
use super::palette::{load_pal, RgbMode, TPal};
use super::spr::{
    load_sprite, parse_header, LoadedSprite, TSprHeader, TSPR_HEADER_LEN, TSPR_IMAGE_INFO_LEN,
    TSPR_IMAGE_NUM_MAX, TSPR_PALETTE_LEN,
};

/// Operator env var: the root of a real client install. Unset or empty keeps
/// the synthetic fixture scene (the gate configuration).
pub const ENV_ASSET_DIR: &str = "GOONZU_ASSET_DIR";

/// Operator env var: which `Map/<name>/<name>.map` to load. Optional.
pub const ENV_MAP_NAME: &str = "GOONZU_MAP_NAME";

/// Map loaded when [`ENV_MAP_NAME`] is unset — the starter map, whose
/// `.map`/`.spr` pair and 31-sheet tileset were probed clean.
pub const DEFAULT_MAP_NAME: &str = "Beginner1";

/// Legacy loads `Data/TileSetInfo.txt` (`TileSet.cpp:294-298`), which is
/// absent from the probed install; the editor copy under `Tile/` is the one
/// that ships with the assets, so that is the file bound here.
pub const TILE_SET_INFO_NAME: &str = "TileSetInfo.txt";

/// Offset of `TSprHeader::iImageDataSize` — the 7th `SI32` of `TSpr.h:35-41`.
const I_IMAGE_DATA_SIZE_OFF: usize = 6 * 4;

/// Offset of `TSprHeader::ImageInfo[0]` — `7 * 4 + 8 * 4 + 4 = 64`
/// (`TSpr.h:43-46`), i.e. the fixed header minus the fixed array.
const IMAGE_INFO_OFF: usize = TSPR_HEADER_LEN - TSPR_IMAGE_NUM_MAX * TSPR_IMAGE_INFO_LEN;

/// Reads [`ENV_ASSET_DIR`] into a path, treating "unset" and "empty" the same
/// so a stray empty variable cannot half-configure the scene.
///
/// Split from [`load_real_scene`] so the decision is unit-testable without
/// touching the process environment (no gate mutates env vars).
#[must_use]
pub fn resolve_asset_dir(value: Option<OsString>) -> Option<PathBuf> {
    value
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

/// Reads [`ENV_MAP_NAME`], falling back to [`DEFAULT_MAP_NAME`] when unset or
/// empty. Same env-free seam as [`resolve_asset_dir`].
#[must_use]
pub fn resolve_map_name(value: Option<OsString>) -> String {
    value
        .filter(|name| !name.is_empty())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| DEFAULT_MAP_NAME.to_string())
}

/// One data row of `TileSetInfo.txt` — `Unique`, `ImageFileNum`, `Name`
/// (`TileSet.cpp:316-325` reads six fields; the other three are not needed to
/// bind a sheet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileSetInfoRow {
    /// `Unique` — the stable tileset key a map's `draw_info` high byte carries.
    pub unique: u32,
    /// `ImageFileNum` — how many `NN` sheets the directory holds.
    pub image_file_num: i32,
    /// `Name` — the `Tile/<Name>/` directory and file-name stem.
    pub name: String,
}

/// Parses `TileSetInfo.txt` into its data rows, **keeping every parseable row
/// in file order** — the row position *is* legacy's `pclTileInfo[]` index
/// (`TileSet.cpp:329-355`), so dropping a row would shift every later `ref`.
///
/// The title/header lines and any malformed line are skipped: the column
/// header starts with `Unique`, which cannot parse as the leading `INT32`.
#[must_use]
pub fn parse_tile_set_info(bytes: &[u8]) -> Vec<TileSetInfoRow> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let unique: u32 = fields.next()?.trim().parse().ok()?;
            let _atb = fields.next()?;
            let image_file_num: i32 = fields.next()?.trim().parse().ok()?;
            let _parent = fields.next()?;
            let name = fields.next()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            Some(TileSetInfoRow {
                unique,
                image_file_num,
                name,
            })
        })
        .collect()
}

/// `Tile\<Name>\<Name><NN>.Mpr` — the exact file legacy opens for sheet `NN`
/// (`TileSet.cpp:465`). Windows matching is case-insensitive, so the on-disk
/// lower-case names (`tile_new_beginner101.mpr`) resolve unchanged.
#[must_use]
pub fn sheet_path(root: &Path, name: &str, sheet_1based: i32) -> PathBuf {
    root.join("Tile")
        .join(name)
        .join(format!("{name}{sheet_1based:02}.mpr"))
}

/// Resolves one `draw_info` word to a `TileSetInfo` row: by `unique` first
/// (the stable key — see finding 2 in the module docs), then by the stored
/// `ref` as a file-order row index, which is what legacy itself does.
fn resolve_row(rows: &[TileSetInfoRow], unique: u8, ref_index: u8) -> Option<usize> {
    let by_unique = if unique == 0 {
        None
    } else {
        rows.iter().position(|row| row.unique == u32::from(unique))
    };
    by_unique.or_else(|| {
        let index = usize::from(ref_index);
        (index < rows.len()).then_some(index)
    })
}

/// `ImageInfo[frame]` read straight out of the fixed header region — the
/// 256-entry array is always on disk (`TSpr.h:46`), so it is read whether or
/// not `iImageNum` counts it. Real v400 MPRs ship `iImageNum = 0` with the
/// table fully populated (finding 3), which is why this does not go through
/// `parse_header`'s count-driven slice.
///
/// Returns `(siStartPos, iSize)` in image-stream bytes, or `None` when the
/// frame is out of range, the entry is empty/negative, or it runs past the
/// declared stream.
fn image_info_at(sheet: &[u8], header: &TSprHeader, frame: usize) -> Option<(usize, usize)> {
    if frame >= TSPR_IMAGE_NUM_MAX {
        return None;
    }
    let offset = IMAGE_INFO_OFF + frame * TSPR_IMAGE_INFO_LEN;
    let entry: [u8; TSPR_IMAGE_INFO_LEN] = sheet
        .get(offset..offset + TSPR_IMAGE_INFO_LEN)?
        .try_into()
        .ok()?;
    let start = i32::from_le_bytes(entry[4..8].try_into().ok()?);
    let size = i32::from_le_bytes(entry[8..12].try_into().ok()?);
    if start < 0 || size <= 0 {
        return None;
    }
    let start = usize::try_from(start).ok()?;
    let size = usize::try_from(size).ok()?;
    let declared = usize::try_from(header.i_image_data_size).ok()?;
    if start.checked_add(size)? > declared {
        return None;
    }
    if TSPR_HEADER_LEN.checked_add(start)?.checked_add(size)? > sheet.len() {
        return None;
    }
    Some((start, size))
}

/// Rebuilds a **single-frame file image** for `start..start + size`: the
/// fixed header with `iImageDataSize` narrowed to that frame, the frame's own
/// bytes in the stream slot, and the v400 palette that trails the whole
/// declared stream — exactly the byte layout `load_sprite` expects, so the
/// tested 7.1 decoder runs unmodified.
fn single_frame_file(sheet: &[u8], header: &TSprHeader, start: usize, size: usize) -> Vec<u8> {
    let declared = usize::try_from(header.i_image_data_size).unwrap_or(0);
    let mut out = Vec::with_capacity(TSPR_HEADER_LEN + size + TSPR_PALETTE_LEN);
    out.extend_from_slice(&sheet[..TSPR_HEADER_LEN]);
    out[I_IMAGE_DATA_SIZE_OFF..I_IMAGE_DATA_SIZE_OFF + 4]
        .copy_from_slice(&i32::try_from(size).unwrap_or(i32::MAX).to_le_bytes());
    out.extend_from_slice(&sheet[TSPR_HEADER_LEN + start..TSPR_HEADER_LEN + start + size]);
    let palette_at = TSPR_HEADER_LEN + declared;
    if sheet.len() >= palette_at + TSPR_PALETTE_LEN {
        out.extend_from_slice(&sheet[palette_at..palette_at + TSPR_PALETTE_LEN]);
    }
    out
}

/// Real KR tileset: one decoded sprite per `(row, sheet, frame)` the map
/// actually draws.
///
/// Only referenced frames are decoded (Beginner1 references 7569 of its
/// tileset's 7750), so cost tracks the map rather than the whole install.
/// Eager by design: [`Tileset::tile`] hands out `&LoadedSprite`, so the
/// sprites must already own their memory.
#[derive(Debug, Default)]
pub struct RealTileset {
    /// `TileSetInfo` rows, kept so a `draw_info` word can be re-resolved at
    /// draw time exactly as it was at load time.
    rows: Vec<TileSetInfoRow>,
    /// `(row, sheet, frame)` -> decoded sprite.
    frames: HashMap<(usize, u8, u8), LoadedSprite>,
}

impl Tileset for RealTileset {
    fn tile(&self, unique: u8, ref_index: u8, file: u8, font: u8) -> Option<&LoadedSprite> {
        let row = resolve_row(&self.rows, unique, ref_index)?;
        self.frames.get(&(row, file, font))
    }
}

/// Everything [`load_real_scene`] read from a real install.
#[derive(Debug)]
pub struct RealScene {
    /// The real `.map`, already parsed by the Step 7.1 `map` decoder.
    pub map: MapFile,
    /// The real tile frames this map references.
    pub tileset: RealTileset,
    /// The real `pal/Monarch.pal`.
    pub pal: TPal,
    /// The map's companion `Map/<name>/<name>.spr`, when the install ships
    /// one; `None` leaves the demo's fixture overlay in place.
    pub overlay: Option<LoadedSprite>,
}

/// Loads a real scene from `root` — an install containing `Map/`, `Tile/`
/// and `pal/`.
///
/// # Errors
///
/// When the map, `TileSetInfo.txt` or the palette is missing or refused by the
/// 7.1 decoders: a configured-but-broken binding is reported, never silently
/// downgraded to fixtures. Individual tile sheets that are missing or
/// undecodable become holes instead, mirroring legacy's `pSpr[i] = NULL`
/// (`TileSet.cpp:467-471`); if **no** frame loads at all the binding is
/// treated as broken and reported.
pub fn load_real_scene(root: &Path, map_name: &str) -> Result<RealScene, String> {
    let map_path = root
        .join("Map")
        .join(map_name)
        .join(format!("{map_name}.map"));
    let map_bytes = std::fs::read(&map_path).map_err(|e| format!("{}: {e}", map_path.display()))?;
    let map = parse_map(&map_bytes).map_err(|e| format!("{}: {e}", map_path.display()))?;

    let info_path = root.join("Tile").join(TILE_SET_INFO_NAME);
    let info_bytes =
        std::fs::read(&info_path).map_err(|e| format!("{}: {e}", info_path.display()))?;
    let rows = parse_tile_set_info(&info_bytes);
    if rows.is_empty() {
        return Err(format!("{}: no TileSetInfo data rows", info_path.display()));
    }

    // Which (row, sheet, frame) does this map actually draw?
    let mut wanted: HashMap<usize, HashMap<u8, BTreeSet<u8>>> = HashMap::new();
    for layer in &map.layers {
        for &draw_info in &layer.draw_info {
            let unique = ((draw_info >> 24) & 0xFF) as u8;
            let ref_index = ((draw_info >> 16) & 0xFF) as u8;
            let file = ((draw_info >> 8) & 0xFF) as u8;
            let font = (draw_info & 0xFF) as u8;
            let Some(row) = resolve_row(&rows, unique, ref_index) else {
                continue;
            };
            wanted
                .entry(row)
                .or_default()
                .entry(file)
                .or_default()
                .insert(font);
        }
    }

    let mut frames: HashMap<(usize, u8, u8), LoadedSprite> = HashMap::new();
    let mut decoded = 0usize;
    for (&row_index, sheets) in &wanted {
        let row = &rows[row_index];
        for sheet_1based in 1..=row.image_file_num.max(0) {
            let Ok(file) = u8::try_from(sheet_1based - 1) else {
                break;
            };
            let Some(fonts) = sheets.get(&file) else {
                continue;
            };
            let path = sheet_path(root, &row.name, sheet_1based);
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Ok(header) = parse_header(&bytes) else {
                continue;
            };
            for &font in fonts {
                let Some((start, size)) = image_info_at(&bytes, &header, usize::from(font)) else {
                    continue;
                };
                let frame = single_frame_file(&bytes, &header, start, size);
                let Ok(sprite) = load_sprite(&frame, RgbMode::Rgb565) else {
                    continue;
                };
                if frames.insert((row_index, file, font), sprite).is_none() {
                    decoded += 1;
                }
            }
        }
    }
    if decoded == 0 {
        return Err(format!(
            "{}: no tile frame decoded under {}/Tile",
            map_path.display(),
            root.display()
        ));
    }

    let pal_path = root.join("pal").join("Monarch.pal");
    let pal_bytes = std::fs::read(&pal_path).map_err(|e| format!("{}: {e}", pal_path.display()))?;
    let pal = load_pal(&pal_bytes, "Monarch.pal", RgbMode::Rgb565)
        .map_err(|e| format!("{}: {e}", pal_path.display()))?;

    let spr_path = root
        .join("Map")
        .join(map_name)
        .join(format!("{map_name}.spr"));
    let overlay = if spr_path.exists() {
        let bytes = std::fs::read(&spr_path).map_err(|e| format!("{}: {e}", spr_path.display()))?;
        Some(
            load_sprite(&bytes, RgbMode::Rgb565)
                .map_err(|e| format!("{}: {e}", spr_path.display()))?,
        )
    } else {
        None
    };

    Ok(RealScene {
        map,
        tileset: RealTileset { rows, frames },
        pal,
        overlay,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::blit::synthetic_sprite;

    /// Minimal v400 MPR image: a fixed header with `iImageDataSize`, two
    /// `ImageInfo` entries, the declared stream and a trailing v400 palette.
    fn fake_sheet(starts_sizes: &[(i32, i32)], declared: i32) -> Vec<u8> {
        let mut sheet = vec![0u8; TSPR_HEADER_LEN];
        sheet[0..4].copy_from_slice(&400i32.to_le_bytes()); // iVersion
        sheet[4..8].copy_from_slice(&1i32.to_le_bytes()); // iEncodeType = MPR
        sheet[8..12].copy_from_slice(&80i32.to_le_bytes()); // iXSize
        sheet[12..16].copy_from_slice(&40i32.to_le_bytes()); // iYSize
        sheet[I_IMAGE_DATA_SIZE_OFF..I_IMAGE_DATA_SIZE_OFF + 4]
            .copy_from_slice(&declared.to_le_bytes());
        for (n, (start, size)) in starts_sizes.iter().enumerate() {
            let offset = IMAGE_INFO_OFF + n * TSPR_IMAGE_INFO_LEN;
            sheet[offset + 4..offset + 8].copy_from_slice(&start.to_le_bytes());
            sheet[offset + 8..offset + 12].copy_from_slice(&size.to_le_bytes());
        }
        sheet.resize(TSPR_HEADER_LEN + declared as usize, 0xA5);
        sheet.extend_from_slice(&[0x11u8; TSPR_PALETTE_LEN]);
        sheet
    }

    #[test]
    fn unset_or_empty_asset_dir_falls_back_to_fixtures() {
        assert_eq!(resolve_asset_dir(None), None);
        assert_eq!(resolve_asset_dir(Some(OsString::new())), None);
        assert_eq!(
            resolve_asset_dir(Some(OsString::from("C:\\Goonzu"))),
            Some(PathBuf::from("C:\\Goonzu"))
        );
    }

    #[test]
    fn map_name_defaults_to_the_starter_map() {
        assert_eq!(resolve_map_name(None), DEFAULT_MAP_NAME);
        assert_eq!(resolve_map_name(Some(OsString::new())), DEFAULT_MAP_NAME);
        assert_eq!(resolve_map_name(Some(OsString::from("Castle1"))), "Castle1");
    }

    #[test]
    fn tile_set_info_rows_keep_file_order_and_skip_the_header() {
        let text = "\u{feff}TileSetInfo\r\n2004-08-10\r\nV1.0\r\n\r\n\
                    Unique\tAtb\tImageFileNum\tParent\tName\tColor\r\n\
                    1\tTILEATB_BASE\t1\tNULL\tTile_Default1\t92\r\n\
                    53\tTILEATB_BASE\t31\tNULL\tTile_New_Beginner1\t100\r\n\
                    not-a-row\ttoo\tfew\r\n\
                    90\tTILEATB_BASE\t1\tNULL\t\t100\r\n";
        let rows = parse_tile_set_info(text.as_bytes());
        assert_eq!(
            rows,
            vec![
                TileSetInfoRow {
                    unique: 1,
                    image_file_num: 1,
                    name: "Tile_Default1".to_string(),
                },
                TileSetInfoRow {
                    unique: 53,
                    image_file_num: 31,
                    name: "Tile_New_Beginner1".to_string(),
                },
            ],
            "the row position is the legacy pclTileInfo[] index and must not shift"
        );
    }

    #[test]
    fn sheet_path_follows_the_legacy_print_format() {
        let root = Path::new("C:\\Goonzu");
        assert_eq!(
            sheet_path(root, "Tile_New_Beginner1", 7),
            Path::new("C:\\Goonzu\\Tile\\Tile_New_Beginner1\\Tile_New_Beginner107.mpr")
        );
        assert_eq!(
            sheet_path(root, "Tile_Default2", 1).file_name().unwrap(),
            "Tile_Default201.mpr"
        );
    }

    #[test]
    fn unique_resolves_before_the_stale_row_index() {
        let rows = parse_tile_set_info(
            b"1\tA\t1\tNULL\tOne\t0\n2\tB\t1\tNULL\tTwo\t0\n53\tC\t31\tNULL\tBeginner\t0\n",
        );
        // The shipped copy stores ref 39 for a tileset whose unique is 53:
        // `unique` must win, `ref` only fills in when `unique` is 0/unknown.
        assert_eq!(resolve_row(&rows, 53, 1), Some(2));
        assert_eq!(resolve_row(&rows, 0, 1), Some(1));
        assert_eq!(resolve_row(&rows, 0, 99), None);
        assert_eq!(resolve_row(&rows, 200, 0), Some(0));
    }

    #[test]
    fn image_info_reads_the_array_the_count_does_not_advertise() {
        let sheet = fake_sheet(&[(0, 1780), (1780, 1800)], 3580);
        let header = parse_header(&sheet).expect("header parses");
        assert_eq!(header.i_image_num, 0, "real v400 MPRs advertise no frames");
        assert_eq!(image_info_at(&sheet, &header, 0), Some((0, 1780)));
        assert_eq!(image_info_at(&sheet, &header, 1), Some((1780, 1800)));
        assert_eq!(image_info_at(&sheet, &header, 2), None, "empty entry");
        assert_eq!(
            image_info_at(&sheet, &header, 256),
            None,
            "past ImageInfo[256]"
        );
    }

    #[test]
    fn image_info_refuses_a_frame_that_runs_past_the_stream() {
        let sheet = fake_sheet(&[(0, 4000)], 3580);
        let header = parse_header(&sheet).expect("header parses");
        assert_eq!(image_info_at(&sheet, &header, 0), None);
    }

    #[test]
    fn single_frame_file_is_a_load_sprite_shaped_image() {
        let sheet = fake_sheet(&[(0, 1780), (1780, 1800)], 3580);
        let header = parse_header(&sheet).expect("header parses");
        let (start, size) = image_info_at(&sheet, &header, 1).expect("frame 1 exists");

        let frame = single_frame_file(&sheet, &header, start, size);
        assert_eq!(frame.len(), TSPR_HEADER_LEN + size + TSPR_PALETTE_LEN);
        assert_eq!(
            i32::from_le_bytes(
                frame[I_IMAGE_DATA_SIZE_OFF..I_IMAGE_DATA_SIZE_OFF + 4]
                    .try_into()
                    .unwrap()
            ),
            size as i32,
            "iImageDataSize is narrowed to the frame"
        );
        assert_eq!(
            &frame[TSPR_HEADER_LEN..TSPR_HEADER_LEN + size],
            &sheet[TSPR_HEADER_LEN + start..TSPR_HEADER_LEN + start + size],
            "the frame lands in the stream slot"
        );
        assert_eq!(
            &frame[TSPR_HEADER_LEN + size..],
            &sheet[TSPR_HEADER_LEN + 3580..TSPR_HEADER_LEN + 3580 + TSPR_PALETTE_LEN],
            "the v400 palette still trails the stream"
        );
    }

    #[test]
    fn tileset_lookup_is_an_exact_draw_info_match() {
        let mut tileset = RealTileset {
            rows: parse_tile_set_info(b"53\tA\t1\tNULL\tBeginner\t0\n"),
            ..RealTileset::default()
        };
        let sprite = synthetic_sprite(2, 2, vec![Some(1); 4]);
        tileset.frames.insert((0, 3, 7), sprite);

        assert!(
            tileset.tile(53, 39, 3, 7).is_some(),
            "unique resolves to row 0"
        );
        assert!(tileset.tile(0, 0, 3, 7).is_some(), "row index fallback");
        assert!(
            tileset.tile(53, 39, 3, 8).is_none(),
            "wrong frame is a hole"
        );
        assert!(
            tileset.tile(53, 39, 4, 7).is_none(),
            "wrong sheet is a hole"
        );
        assert!(
            tileset.tile(99, 39, 3, 7).is_none(),
            "unknown unique, stale ref"
        );
    }
}
