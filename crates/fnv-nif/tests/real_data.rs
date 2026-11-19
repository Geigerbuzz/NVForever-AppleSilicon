//! Checks against the owner's installed mods (read-only). They run when the NVForever
//! mods folder is found at `NVFOREVER_MODS` (or, on macOS, in the home's Application
//! Support) and pass as skipped otherwise:
//!
//! ```text
//! NVFOREVER_MODS="$HOME/Library/Application Support/NVForever/mods" \
//!   cargo test -p fnv-nif --test real_data -- --nocapture
//! ```

use fnv_nif::{NifFile, Schema};
use std::path::{Path, PathBuf};

fn schema() -> Schema {
    Schema::load_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/nif")).unwrap()
}

/// The mods folder of the owner's install; `NVFOREVER_MODS` names it on another machine,
/// and the macOS home is the default.
fn mods_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("NVFOREVER_MODS")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/NVForever/mods")))?;
    dir.is_dir().then_some(dir)
}

/// Parse, decode every block and rewrite byte-for-byte.
fn assert_loads(s: &Schema, label: &str, data: &[u8]) {
    let f = NifFile::parse(data, Some(s)).unwrap_or_else(|e| panic!("{label}: {e}"));
    assert_eq!(f.footer.roots, vec![0], "{label}");
    assert_eq!(f.rewrite(data), data, "{label}");
    for i in 0..f.blocks.len() {
        assert!(f.decode_block(s, data, i).is_ok(), "{label}: block {i} ({}) does not decode", f.blocks[i].type_name);
    }
}

/// The Old Mormon Fort set stores block sizes that stop before the last
/// `NiTriStripsData`'s points: the engine read the footer out of those points and drew
/// error markers all over Freeside (`footer claims 65536 roots`). The files must parse,
/// decode every block and rewrite byte-for-byte. Real game/mod data, so skipped when it
/// is not installed.
#[test]
fn meshes_whose_block_sizes_stop_short_of_the_footer_load() {
    let Some(mods) = mods_dir() else {
        eprintln!("meshes_whose_block_sizes_stop_short_of_the_footer_load: skipped (no NVForever mods folder: set NVFOREVER_MODS)");
        return;
    };
    let files = [
        "Add2_OldMormonFortOpen/Meshes/building/novegas_mormonfortbeam01.nif",
        "Add2_OldMormonFortOpen/Meshes/building/novegas_mormonfortgate01.nif",
        "Add2_OldMormonFortOpen/Meshes/building/novegas_mormonfortshortwall01.nif",
        "Add2_OldMormonFortOpen/Meshes/building/novegas_mormonforttower01.nif",
    ];
    let s = schema();
    let mut seen = 0;
    for rel in files {
        let path = mods.join(rel);
        if !path.is_file() {
            eprintln!("skipped (not installed): {}", path.display());
            continue;
        }
        seen += 1;
        assert_loads(&s, &path.display().to_string(), &std::fs::read(&path).unwrap());
    }
    if seen == 0 {
        eprintln!("meshes_whose_block_sizes_stop_short_of_the_footer_load: skipped (the mod is not installed)");
    }
}

/// The two Freeside meshes that showed red markers in the same malformed form, inside
/// DM's Freeside archive. Skipped when that mod is not installed.
#[test]
fn dm_freeside_meshes_in_their_bsa_load() {
    let Some(mods) = mods_dir() else {
        eprintln!("dm_freeside_meshes_in_their_bsa_load: skipped (no NVForever mods folder: set NVFOREVER_MODS)");
        return;
    };
    let bsa = mods.join("Add2_FreesideWYWHmerged/DM's Freeside - Wish You Were Here.bsa");
    if !bsa.is_file() {
        eprintln!("dm_freeside_meshes_in_their_bsa_load: skipped (DM's Freeside is not installed)");
        return;
    }
    let mut archive = fnv_bsa::Archive::open(&bsa).unwrap();
    let s = schema();
    for name in ["meshes\\clutter\\novegas_fallenstreetlight01.nif", "meshes\\buildings\\novegas_bldgcorner02.nif"] {
        let (fi, ri) = archive.find(name).unwrap_or_else(|| panic!("{name} is not in {}", bsa.display()));
        let record = archive.folders[fi].files[ri].clone();
        let data = archive.extract(&record).unwrap();
        assert_loads(&s, name, &data);
    }
}
