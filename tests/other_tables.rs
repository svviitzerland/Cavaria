//! This game with the tables of a later server (sim/pack.rs). A program of its own, since the
//! tables count for all of it.
#![cfg(feature = "client")]
use cavaria::gfx::atlas::{Atlas, Spr};
use cavaria::sim::db::{db, item_def, tables};
use cavaria::sim::game::Game;
use cavaria::sim::{pack, save};

#[test]
fn a_world_with_things_of_a_later_version_can_be_shown_and_left_again() {
    let (mark, tiles, items) = (pack::mark(), db().tiles.len(), db().items.len());
    // Our own tables come back from a pack as they were.
    pack::adopt(pack::pack()).unwrap();
    assert_eq!((tables(), pack::mark()), (0, mark));
    let later = pack::of_tomorrow();
    pack::adopt(&later).unwrap();
    assert_ne!(pack::mark(), mark);
    assert_eq!(pack::pack(), later, "handed on as it came");
    let used = tables();
    // Every tile, item and creature has a picture.
    let a = Atlas::build();
    let nothing = Spr::default();
    assert_eq!((a.items.len(), a.mobs.len()), (db().items.len(), db().creatures.len()));
    assert!(a.items.iter().all(|s| *s != nothing));
    assert!(a.sheets[tiles] != nothing && !a.objects[tiles + 1].is_empty());
    // A world holding them survives the way to a player, and words and lists know them.
    let mut g = Game::new(3);
    let (hx, hy) = g.world.hearth;
    let sky = tiles as u8;
    g.world.set(hx + 3, hy, sky);
    g.stores.add(items as u16, 4);
    let mut g = save::decode(&save::encode(&g)).unwrap();
    assert_eq!((g.world.get(hx + 3, hy), g.stores.get(items as u16)), (sky, 4));
    for _ in 0..600 {
        g.step(&cavaria::sim::player::Input::default());
        g.fx.clear();
    }
    for i in 0..db().items.len() as u16 {
        assert!(
            !cavaria::ui::lore::sources(cavaria::ui::lang::Lang::ENGLISH, i).is_empty()
                || !item_def(i).label.is_empty()
        );
    }
    // Back and forth without making anything twice.
    pack::own();
    assert_eq!((db().tiles.len(), pack::mark()), (tiles, mark));
    pack::adopt(&later).unwrap();
    assert_eq!(tables(), used);
    // Nonsense changes nothing.
    assert!(pack::adopt(b"nonsense").is_err());
    assert_eq!(tables(), used);
    pack::own();
}
