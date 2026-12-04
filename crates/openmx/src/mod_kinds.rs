//! B51: every kind of mod the front end lists, read off the mods folder by one function, which the
//! front end's start-up and Reload Mods (P293, a removal and the Mods row too) both call: the track
//! and world mods with their games and categories, the music packs, the trick packs, and the machine
//! packs' fliers (the biplane's and the Kiowa's skins) and other machines. A kind read anywhere else
//! at start-up alone would need an app restart after a store install; read here, Reload lists it.
//!
//! What is not here is read when it is used, so it needs no reload: a ride's texture packs
//! (`textures.rs`) and a bike's saved handling mods (`phy_editor.rs`). The music packs' songs go to
//! the sound, not the menu: read whatever the Mods row says (`start_sound`), so the front end reads
//! them again beside [`reload`] on a Reload alone, not on the row's turn.

use super::*;
use std::path::{Path, PathBuf};

/// The two mods folders the kinds are read from.
pub(super) struct Folders {
    /// The track and world mods' and the music packs': none while the Mods row is off.
    pub listed: Option<PathBuf>,
    /// The trick and machine packs': read with the Mods row off too, as their rows grey.
    pub all: Option<PathBuf>,
}

impl Folders {
    /// `--mods`' folder if it was given (`off` is none), else the one beside the settings in `dir`;
    /// with the Mods row `on` for the tracks and music.
    pub fn of(args: &Args, dir: &Path, on: bool) -> Folders {
        Folders { listed: mods_folder(args, dir, on), all: mods_folder(args, dir, true) }
    }
}

/// Every kind off `folders` into `menu`, `stunts` the rider's own for each trick pack's count of
/// extras. The track and world mods listed, `(id, name)`, for their pictures.
pub(super) fn read(menu: &mut menu::Menu, folders: &Folders, stunts: &Set) -> Vec<(String, String)> {
    let (listed_in, all) = (folders.listed.as_deref(), folders.all.as_deref());
    let listed = mod_tracks(listed_in);
    menu.set_mod_games(mod_games(listed_in, &listed));
    menu.set_mod_categories(mod_categories(listed_in, &listed));
    menu.set_mod_tracks(listed.clone());
    menu.set_music_packs(music_packs(listed_in));
    menu.set_trick_packs(trick_pack_rows(all, stunts));
    menu.set_fliers(flier_offer_rows(all));
    menu.set_machines(machine_offer_rows(all));
    listed
}

/// What the front end does on Reload Mods ([`menu::StoreAsk::Reload`]), a removal or the Mods row's
/// turn: nothing waits any more, and every kind is [`read`] again.
pub(super) fn reload(menu: &mut menu::Menu, folders: &Folders, stunts: &Set) -> Vec<(String, String)> {
    menu.mods_reloaded();
    read(menu, folders, stunts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One file of a pack, its folders made.
    fn put(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// B51: a map pack, a biplane skin pack and a trick pack put in the mods folder after start-up
    /// all list after the reload: the track in the pick, the skin in the biplane's skin list and the
    /// pack in the Ride tab's trick list.
    #[test]
    fn a_reload_lists_a_map_a_biplane_skin_and_a_trick_pack_put_in_after_start_up() {
        let mods = std::env::temp_dir().join(format!("openmx-b51-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mods);
        std::fs::create_dir_all(&mods).unwrap();
        let folders = Folders { listed: Some(mods.clone()), all: Some(mods.clone()) };
        let mut menu = menu::Menu::new(menu::Settings::default(), menu::Controls::default());
        let in_pick = |m: &menu::Menu, id: &str| (menu::DISC_PICK..menu::DISC_PICK + 8).any(|i| m.track_at(i).0 == id);
        let skin = |m: &menu::Menu| m.fliers().iter().any(|f| f.pack == "b51_fliers" && f.machine == "biplane" && f.skin == "biplane_b51");
        let tricks = |m: &menu::Menu| m.trick_packs().iter().any(|p| p.id == "b51_tricks");

        // start-up: an empty folder
        assert!(read(&mut menu, &folders, &Set::default()).is_empty());
        assert!(!in_pick(&menu, "b51_track") && !skin(&menu) && !tricks(&menu));

        // the store puts the three in
        put(
            mods.join("tracks/b51_track/mod.json"),
            r#"{"standard": 1, "kind": "track", "id": "b51_track", "name": "B51 track", "source": {"game": "Made by me"}, "version": "1.0.0", "author": "me", "permission": "public-domain", "todo": []}"#,
        );
        put(
            mods.join(machine_packs::MACHINES_DIR).join("b51_fliers/mod.json"),
            r#"{"kind": "machine", "id": "b51_fliers", "name": "B51 fliers", "machine": "biplane", "source": {"game": "Test Game"},
                "skins": [{"machine": "biplane", "skin": "biplane_b51", "name": "B51 Biplane", "model": 1}],
                "fliers": {"biplane": {"phy": "Veh/biplane.phy"}}}"#,
        );
        let trick = mods.join(trick_packs::TRICKS_DIR).join("b51_tricks");
        put(trick.join("mod.json"), r#"{"kind": "tricks", "id": "b51_tricks", "name": "B51 tricks", "riders": [{"rider": "MX", "table": "stunts.ini"}]}"#);
        put(trick.join("stunts.ini"), "[Stunt01]\nName=threesixtyL\n");

        // the batch is in: the main menu's Reload Mods button (Select) asks the shell to reload,
        // and the shell's answer to that ask is `reload`
        menu.open(menu::Screen::Main);
        menu.store_installed("b51", true);
        assert!(menu.mods_waiting() && menu.reload_button(), "no Reload Mods button");
        menu.step(menu::Press { select: true, ..menu::Press::default() });
        assert!(menu.take_store_asks().iter().any(|a| matches!(a, menu::StoreAsk::Reload)), "Reload Mods asked no reload");
        let listed = reload(&mut menu, &folders, &Set::default());
        assert!(!menu.mods_waiting(), "the reload left the mods waiting");
        std::fs::remove_dir_all(&mods).ok();
        assert_eq!(listed, [("b51_track".to_string(), "B51 track".to_string())]);
        assert!(in_pick(&menu, "b51_track"), "the map pack is not in the pick");
        assert!(skin(&menu), "the biplane skin is not in the biplane's skins: {:?}", menu.fliers().iter().map(|f| (&f.pack, &f.skin)).collect::<Vec<_>>());
        let f = menu.fliers().iter().find(|f| f.skin == "biplane_b51").unwrap();
        assert_eq!((f.name.as_str(), f.why.as_deref()), ("B51 Biplane", None));
        assert!(tricks(&menu), "the trick pack is not in the trick list");
        assert_eq!(menu.trick_packs()[0].name, "B51 tricks");
    }
}
