//! Three woodland and polar companions. Mirrors are centred between columns
//! 11 and 12; the two spare columns on the right make room for a curled tail.
use super::{Face, Mark, Patch, Pet};

/// A little penguin in a knitted mint scarf.
pub(super) const PENGUIN: Pet = Pet {
    half: &[
        ".........000",
        ".......00112",
        "......012211",
        ".....0121111",
        "....01211111",
        "....0111www1",
        "...011wwwwww",
        "...01wwwwwww",
        "...01wwwwwww",
        "...01wwwwwww",
        "...014wwwwwG",
        "....014wwwGO",
        "....01144www",
        "...088888888",
        "...033333333",
        "....08888888",
        "....01wwwwww",
        "....01wwwwww",
        "....014wwwww",
        "....0144wwww",
        ".....0114444",
        "......000000",
        ".....kGGGGk.",
        ".....kkkkkk.",
    ],
    patches: &[(14, 15, &["w3338", ".8338", ".8338", ".8388", ".8888"])],
    step: &[(21, 5, &["kGGGGk", "kkkkkk", "      "])],
    face: penguin_face,
    pose: penguin_wings,
};

fn penguin_wings(face: Face, step: bool) -> &'static [Patch] {
    const LEFT: &[&str] = &["..0110", ".01210", "01210.", "0110..", ".00..."];
    const RIGHT: &[&str] = &["0110..", "01210.", ".01210", "..0110", "...00."];
    const WAVE: &[&str] = &[".00...", "0120..", "01110.", ".01110", "..0110"];
    match (face, step) {
        (Face::Happy, false) => &[(12, 0, WAVE), (15, 18, RIGHT)],
        (Face::Happy, true) => &[(11, 0, WAVE), (15, 18, RIGHT)],
        (_, false) => &[(15, 0, LEFT), (15, 18, RIGHT)],
        (_, true) => &[(14, 0, LEFT), (16, 18, RIGHT)],
    }
}

fn penguin_face(face: Face) -> (&'static [Mark], &'static [Mark]) {
    match face {
        Face::Neutral => (
            &[
                (7, 7, b'0'),
                (7, 8, b'0'),
                (8, 7, b'0'),
                (8, 8, b'0'),
                (9, 7, b'0'),
                (9, 8, b'0'),
                (10, 6, b'p'),
                (10, 7, b'p'),
            ],
            &[],
        ),
        Face::Happy => (
            &[
                (8, 7, b'0'),
                (8, 8, b'0'),
                (9, 6, b'0'),
                (9, 9, b'0'),
                (10, 6, b'p'),
                (10, 7, b'p'),
                (11, 11, b'm'),
            ],
            &[],
        ),
        Face::Love => (&HEARTS, &[]),
        Face::Sad => (
            &[(8, 6, b'0'), (9, 7, b'0'), (9, 8, b'0'), (8, 9, b'0')],
            &TEAR,
        ),
        Face::Sleep => (
            &[(9, 6, b'0'), (9, 7, b'0'), (9, 8, b'0'), (9, 9, b'0')],
            &[],
        ),
    }
}

/// A red panda with cheek tufts, a dark bib and a ringed tail.
pub(super) const RED_PANDA: Pet = Pet {
    half: &[
        "...kkkk.....",
        "..kwwwwkk...",
        "..kw55wwkkkk",
        "..kw555w7777",
        ".kww55777777",
        "..k66777cc77",
        "..k6777cccc7",
        "..k776cccccc",
        ".k7766cccccc",
        ".kcc66cccccc",
        "kccc66ccccce",
        ".kcccccccccc",
        "kccccccccccc",
        ".kkcccwwwwww",
        "...kkccwwwww",
        "....k5555555",
        "....k5555555",
        "....k5555555",
        "....k5555555",
        ".....k555555",
        ".....k555555",
        ".....k55kkkk",
        ".....k55k...",
        ".....kkkk...",
    ],
    patches: &[
        (3, 9, &["hht", "t.."]),
        (
            13,
            18,
            &[
                "....kkk.", "...k777k", "..k7777k", "..k6666k", "..k6666k", "..k7777k", ".k7777k.",
                "k66777k.", "k666kk..", "k66k....", ".kk.....",
            ],
        ),
    ],
    step: &[(21, 5, &["k55k", "kkkk", "    "])],
    face: panda_face,
    pose: panda_paws,
};

fn panda_paws(face: Face, step: bool) -> &'static [Patch] {
    const PAW: &[&str] = &[".kkk.", "k555k", "k5L5k", ".kkk."];
    match (face, step) {
        (Face::Happy, false) => &[(13, 1, PAW), (16, 15, PAW)],
        (Face::Happy, true) => &[(12, 1, PAW), (16, 15, PAW)],
        (Face::Love, false) => &[(15, 7, PAW), (15, 12, PAW)],
        (Face::Love, true) => &[(16, 7, PAW), (16, 12, PAW)],
        (_, false) => &[(16, 4, PAW), (16, 15, PAW)],
        (_, true) => &[(15, 4, PAW), (17, 15, PAW)],
    }
}

fn panda_face(face: Face) -> (&'static [Mark], &'static [Mark]) {
    match face {
        Face::Neutral => (
            &[
                (7, 7, b'e'),
                (7, 8, b'e'),
                (8, 7, b'e'),
                (8, 8, b'e'),
                (9, 7, b'e'),
                (9, 8, b'e'),
                (11, 11, b'e'),
                (12, 10, b'e'),
            ],
            &[],
        ),
        Face::Happy => (
            &[
                (8, 7, b'e'),
                (8, 8, b'e'),
                (9, 6, b'e'),
                (9, 9, b'e'),
                (10, 6, b'n'),
                (10, 7, b'n'),
                (11, 11, b'e'),
                (12, 11, b'm'),
            ],
            &[],
        ),
        Face::Love => (
            &HEARTS,
            &[
                (11, 11, b'e'),
                (12, 10, b'e'),
                (11, 12, b'e'),
                (12, 13, b'e'),
            ],
        ),
        Face::Sad => (
            &[
                (8, 6, b'e'),
                (9, 7, b'e'),
                (9, 8, b'e'),
                (8, 9, b'e'),
                (11, 11, b'e'),
                (12, 10, b'e'),
            ],
            &TEAR,
        ),
        Face::Sleep => (
            &[
                (9, 6, b'e'),
                (9, 7, b'e'),
                (9, 8, b'e'),
                (9, 9, b'e'),
                (12, 11, b'm'),
            ],
            &[],
        ),
    }
}

/// A twilight owl with a gold beak and soft lilac breast feathers.
pub(super) const OWL: Pet = Pet {
    half: &[
        "..00........",
        "..0P00...000",
        "..0QP1000PPP",
        "..0PPX1PPPPP",
        "..01XXPPPPPP",
        "..0XX1111PPX",
        "..0119999111",
        "..019wwww911",
        "..019wwww911",
        "..019wwww911",
        "..019wwww91G",
        "..011999911O",
        "..01X1111XPG",
        "..01XXPPPPPP",
        "..01XQQVVVVV",
        "...0XQVVQQVV",
        "...0XQVVVQVV",
        "...0XQVVVVVQ",
        "...01PQVVVVV",
        "....01PQQVVV",
        ".....0000000",
        ".....0GGGG0.",
        ".....000000.",
    ],
    patches: &[(2, 5, &["Q.", ".Q"])],
    step: &[(20, 5, &["0GGGG0", "000000", "      "])],
    face: owl_face,
    pose: owl_wings,
};

fn owl_wings(face: Face, step: bool) -> &'static [Patch] {
    const LEFT: &[&str] = &[
        "...00..", "..0XP0.", ".01XXP0", "01X1XX0", "01X1X0.", "00110..", "..00...",
    ];
    const RIGHT: &[&str] = &[
        "..00...", ".0PX0..", "0PXX10.", "0XX1X10", ".0X1X10", "..01100", "...00..",
    ];
    match (face, step) {
        (Face::Happy | Face::Love, false) => &[(11, 0, LEFT), (11, 17, RIGHT)],
        (Face::Happy | Face::Love, true) => &[(10, 0, LEFT), (10, 17, RIGHT)],
        (_, false) => &[(13, 0, LEFT), (13, 17, RIGHT)],
        (_, true) => &[(12, 0, LEFT), (13, 17, RIGHT)],
    }
}

fn owl_face(face: Face) -> (&'static [Mark], &'static [Mark]) {
    match face {
        Face::Neutral => (
            &[
                (7, 6, b'0'),
                (7, 7, b'0'),
                (7, 8, b'0'),
                (7, 9, b'0'),
                (8, 6, b'0'),
                (8, 8, b'0'),
                (8, 9, b'0'),
                (9, 6, b'0'),
                (9, 7, b'0'),
                (9, 8, b'0'),
                (9, 9, b'0'),
                (10, 7, b'0'),
                (10, 8, b'0'),
            ],
            &[],
        ),
        Face::Happy => (
            &[
                (8, 7, b'0'),
                (8, 8, b'0'),
                (9, 6, b'0'),
                (9, 9, b'0'),
                (11, 6, b'n'),
                (11, 7, b'n'),
            ],
            &[],
        ),
        Face::Love => (&HEARTS, &[]),
        Face::Sad => (
            &[(8, 6, b'0'), (9, 7, b'0'), (9, 8, b'0'), (8, 9, b'0')],
            &TEAR,
        ),
        Face::Sleep => (
            &[(9, 6, b'0'), (10, 7, b'0'), (10, 8, b'0'), (9, 9, b'0')],
            &[],
        ),
    }
}

const HEARTS: [Mark; 12] = [
    (7, 6, b'r'),
    (7, 9, b'r'),
    (8, 6, b'r'),
    (8, 7, b'R'),
    (8, 8, b'r'),
    (8, 9, b'r'),
    (9, 6, b'r'),
    (9, 7, b'r'),
    (9, 8, b'r'),
    (9, 9, b'r'),
    (10, 7, b'r'),
    (10, 8, b'r'),
];

const TEAR: [Mark; 3] = [(10, 6, b'b'), (11, 6, b'b'), (11, 7, b'B')];
