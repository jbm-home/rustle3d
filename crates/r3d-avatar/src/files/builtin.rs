//! Built into the program.

macro_rules! files {
    ($($name:literal,)*) => {
        const FILES: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../../../../assets/avatars/", $name))),)*
        ];
    };
}

files! {
    "makehuman-body.r3dbody",
    "skins/african-female.jpg",
    "skins/african-male.jpg",
    "skins/asian-female.jpg",
    "skins/asian-male.jpg",
    "skins/caucasian-female.jpg",
    "skins/caucasian-male.jpg",
    "skins/eye.jpg",
    "hair/hair-afro01.png",
    "hair/hair-bob01.png",
    "hair/hair-bob02.png",
    "hair/hair-braid01.png",
    "hair/hair-cortu_short_messy_hair.png",
    "hair/hair-culturalibre_hair_01.png",
    "hair/hair-culturalibre_hair_02.png",
    "hair/hair-culturalibre_hair_05.png",
    "hair/hair-culturalibre_hair_18.png",
    "hair/hair-elvs_50s_updo.png",
    "hair/hair-elvs_adrienne_hair.png",
    "hair/hair-elvs_ashley_may_hair.png",
    "hair/hair-elvs_double_mh_braid.png",
    "hair/hair-elvs_french_braid_variation.png",
    "hair/hair-elvs_hazel_hair.png",
    "hair/hair-elvs_island_princess_hair.png",
    "hair/hair-elvs_katherine_hair.png",
    "hair/hair-elvs_keylth_hair.png",
    "hair/hair-elvs_lady_hippy_hair.png",
    "hair/hair-elvs_maxwell_hair.png",
    "hair/hair-elvs_reverse_french_braid_bun.png",
    "hair/hair-elvs_short_daisy_hair.png",
    "hair/hair-elvs_that_80s_babe_hair.png",
    "hair/hair-elvs_unkempt_french_braid.png",
    "hair/hair-elvs_witchy_lil_bob.png",
    "hair/hair-faydaen_hair_1.png",
    "hair/hair-grinsegold_wig_bun_blonde_braids.png",
    "hair/hair-littleright_bobcut_hair.png",
    "hair/hair-long01.png",
    "hair/hair-ponytail01.png",
    "hair/hair-rehmanpolanski_hair_bun_brown.png",
    "hair/hair-short01.png",
    "hair/hair-short02.png",
    "hair/hair-short03.png",
    "hair/hair-short04.png",
    "hair/hair-sonntag78_blond_with_headband.png",
    "hair/hair-toigo_blunt_bob.png",
    "hair/hair-toigo_blunt_bob_with_bangs.png",
    "hair/hair-toigo_curled_under_bob.png",
    "hair/hair-toigo_curled_under_bob_with_bangs.png",
    "hair/hair-toigo_inverted_bob.png",
    "hair/hair-toigo_inverted_bob_with_bangs.png",
    "hair/eyebrows-feminine.png",
    "hair/eyebrows-masculine.png",
    "hair/eyelashes.png",
    "shoes/shoes-town-relief.jpg",
    "shoes/shoes-boots-relief.jpg",
    "shoes/shoes-town.png",
    "shoes/shoes-plain.png",
    "shoes/shoes-trainers.png",
    "shoes/shoes-flats.png",
    "shoes/shoes-bow-flats.png",
    "shoes/shoes-ankle-boots.png",
    "shoes/shoes-long-toe-boots.png",
}

/// The file `name` of `assets/avatars`.
pub(crate) fn get(name: &str) -> Option<&'static [u8]> {
    FILES.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}
