//! The pictures the overlay shows (class and Ascendancy portraits, act
//! backgrounds): bundled, never loaded from the internet. Served at
//! /poe2/img/<folder>/<file>. The pictures are © Grinding Gear Games, as
//! loyd.gg uses them (src/loyd/poe2img/QUELLE.md): not under the GPL.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

pub const FILES: [(&str, &[u8]); 36] = [
    ("klassen/druid.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/druid.webp")),
    ("klassen/huntress.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/huntress.webp")),
    ("klassen/mercenary.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/mercenary.webp")),
    ("klassen/monk.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/monk.webp")),
    ("klassen/ranger.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/ranger.webp")),
    ("klassen/sorceress.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/sorceress.webp")),
    ("klassen/warrior.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/warrior.webp")),
    ("klassen/witch.webp", include_bytes!("../../../../src/loyd/poe2img/klassen/witch.webp")),
    ("asc/acolyte-of-chayula.webp", include_bytes!("../../../../src/loyd/poe2img/asc/acolyte-of-chayula.webp")),
    ("asc/amazon.webp", include_bytes!("../../../../src/loyd/poe2img/asc/amazon.webp")),
    ("asc/blood-mage.webp", include_bytes!("../../../../src/loyd/poe2img/asc/blood-mage.webp")),
    ("asc/chronomancer.webp", include_bytes!("../../../../src/loyd/poe2img/asc/chronomancer.webp")),
    ("asc/deadeye.webp", include_bytes!("../../../../src/loyd/poe2img/asc/deadeye.webp")),
    ("asc/disciple-of-varashta.webp", include_bytes!("../../../../src/loyd/poe2img/asc/disciple-of-varashta.webp")),
    ("asc/gemling-legionnaire.webp", include_bytes!("../../../../src/loyd/poe2img/asc/gemling-legionnaire.webp")),
    ("asc/infernalist.webp", include_bytes!("../../../../src/loyd/poe2img/asc/infernalist.webp")),
    ("asc/invoker.webp", include_bytes!("../../../../src/loyd/poe2img/asc/invoker.webp")),
    ("asc/lich.webp", include_bytes!("../../../../src/loyd/poe2img/asc/lich.webp")),
    ("asc/martial-artist.webp", include_bytes!("../../../../src/loyd/poe2img/asc/martial-artist.webp")),
    ("asc/oracle.webp", include_bytes!("../../../../src/loyd/poe2img/asc/oracle.webp")),
    ("asc/pathfinder.webp", include_bytes!("../../../../src/loyd/poe2img/asc/pathfinder.webp")),
    ("asc/ritualist.webp", include_bytes!("../../../../src/loyd/poe2img/asc/ritualist.webp")),
    ("asc/shaman.webp", include_bytes!("../../../../src/loyd/poe2img/asc/shaman.webp")),
    ("asc/smith-of-kitava.webp", include_bytes!("../../../../src/loyd/poe2img/asc/smith-of-kitava.webp")),
    ("asc/spirit-walker.webp", include_bytes!("../../../../src/loyd/poe2img/asc/spirit-walker.webp")),
    ("asc/stormweaver.webp", include_bytes!("../../../../src/loyd/poe2img/asc/stormweaver.webp")),
    ("asc/tactician.webp", include_bytes!("../../../../src/loyd/poe2img/asc/tactician.webp")),
    ("asc/titan.webp", include_bytes!("../../../../src/loyd/poe2img/asc/titan.webp")),
    ("asc/warbringer.webp", include_bytes!("../../../../src/loyd/poe2img/asc/warbringer.webp")),
    ("asc/witchhunter.webp", include_bytes!("../../../../src/loyd/poe2img/asc/witchhunter.webp")),
    ("bg/a1-1280.webp", include_bytes!("../../../../src/loyd/poe2img/bg/a1-1280.webp")),
    ("bg/a2-1280.webp", include_bytes!("../../../../src/loyd/poe2img/bg/a2-1280.webp")),
    ("bg/a3-1280.webp", include_bytes!("../../../../src/loyd/poe2img/bg/a3-1280.webp")),
    ("bg/a4-1280.webp", include_bytes!("../../../../src/loyd/poe2img/bg/a4-1280.webp")),
    ("bg/builds-1280.webp", include_bytes!("../../../../src/loyd/poe2img/bg/builds-1280.webp")),
    ("bg/route-1280.webp", include_bytes!("../../../../src/loyd/poe2img/bg/route-1280.webp")),
];

/// A picture by its path ("asc/infernalist.webp").
pub fn get(path: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(p, _)| *p == path).map(|(_, b)| *b)
}
