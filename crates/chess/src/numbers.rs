//! Numbers of `chess.py`, taken over by a script: what a piece is worth and where it stands well, and the first moves that everybody plays.

/// What a piece is worth, by its kind.
pub(crate) const WORTH: [i32; 7] = [0, 100, 325, 340, 500, 975, 20000];

/// How much a piece says about whether the end of the game has come.
pub(crate) const WEIGHT: [i32; 7] = [0, 0, 1, 1, 2, 4, 0];

/// A pawn that nobody can stop any more, by how far it has come.
pub(crate) const GOES: [i32; 8] = [0, 0, 6, 12, 26, 50, 90, 0];

/// What a piece is worth in the middle and at the end of the game.
pub(crate) const VALUE: [[i32; 2]; 7] = [
    [0, 0],
    [88, 104],
    [335, 295],
    [352, 312],
    [480, 525],
    [985, 950],
    [0, 0],
];

/// What it is worth more on each square: from the eighth row down to the first, files a to d. The others are their mirror image.
#[rustfmt::skip]
pub(crate) const PLACE: [[[i32; 32]; 2]; 7] = [
    [[0; 32]; 2],
    [
        [0, 0, 0, 0,  60, 75, 70, 80,  5, 20, 30, 45,  -10, 5, 8, 25,  -18, -2, 6, 24,  -16, 0, 0, 4,  -20, 4, -2, -20,  0, 0, 0, 0,],
        [0, 0, 0, 0,  130, 125, 115, 110,  75, 70, 58, 50,  28, 20, 10, 4,  10, 6, -2, -5,  2, 4, -2, 0,  6, 4, 4, 6,  0, 0, 0, 0,],
    ],
    [
        [-120, -60, -30, -30,  -45, -20, 20, 15,  -15, 22, 35, 45,  -2, 10, 22, 35,  -8, 5, 17, 20,  -18, 0, 12, 17,  -25, -20, -5, 2,  -70, -20, -25, -15,],
        [-55, -35, -20, -20,  -28, -10, -8, -2,  -18, -5, 8, 10,  -12, 4, 14, 20,  -12, 2, 13, 20,  -18, -3, 2, 12,  -30, -12, -8, -3,  -38, -35, -18, -14,],
    ],
    [
        [-20, -10, -25, -25,  -15, 8, -6, -8,  -5, 18, 25, 22,  -2, 8, 18, 32,  -2, 8, 14, 24,  4, 16, 15, 14,  8, 20, 14, 5,  -15, -5, -12, -14,],
        [-12, -10, -8, -6,  -6, -3, 2, -6,  1, 0, 2, 2,  -2, 6, 10, 11,  -5, 3, 10, 13,  -8, -1, 6, 11,  -12, -10, -3, 2,  -16, -8, -12, -3,],
    ],
    [
        [25, 28, 28, 35,  25, 28, 45, 50,  0, 18, 22, 28,  -15, -5, 8, 18,  -25, -15, -8, 2,  -32, -18, -12, -8,  -38, -14, -12, -6,  -14, -10, 4, 14,],
        [12, 10, 13, 12,  10, 11, 9, 6,  6, 6, 5, 4,  4, 4, 6, 2,  3, 3, 4, 2,  -3, -1, -4, -2,  -5, -5, -1, 0,  -8, -2, 1, 0,],
    ],
    [
        [-5, 8, 20, 25,  -8, -25, 0, 5,  -5, -5, 12, 18,  -20, -18, -10, -8,  -12, -15, -8, -8,  -10, 0, -6, -4,  -18, -6, 6, 4,  -10, -14, -8, 5,],
        [-5, 15, 20, 25,  -8, 20, 30, 42,  -10, 10, 25, 42,  8, 25, 30, 45,  -5, 22, 22, 38,  -12, -8, 12, 10,  -22, -22, -20, -14,  -32, -28, -24, -20,],
    ],
    [
        [-60, -50, -60, -70,  -60, -50, -60, -70,  -60, -50, -60, -70,  -60, -50, -60, -70,  -50, -40, -55, -65,  -25, -20, -35, -45,  0, 5, -15, -45,  12, 30, 8, -18,],
        [-60, -30, -18, -15,  -10, 15, 14, 17,  8, 20, 24, 18,  -5, 22, 26, 28,  -15, 2, 20, 25,  -18, 0, 11, 20,  -25, -8, 4, 12,  -45, -28, -15, -20,],
    ],
];

/// The first moves, as everybody plays them.
pub(crate) const LINES: &str = "\
e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7 f1e1 b7b5 a4b3 d7d6\n\
e2e4 e7e5 g1f3 b8c6 f1c4 f8c5 c2c3 g8f6 d2d3 d7d6 e1g1 e8g8\n\
e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 d2d3 f8c5 e1g1 d7d6\n\
e2e4 e7e5 g1f3 b8c6 d2d4 e5d4 f3d4 g8f6 d4c6 b7c6\n\
e2e4 e7e5 g1f3 g8f6 f3e5 d7d6 e5f3 f6e4 d2d4 d6d5\n\
e2e4 e7e5 g1f3 d7d6 d2d4 e5d4 f3d4 g8f6 b1c3 f8e7\n\
e2e4 e7e5 b1c3 g8f6 g1f3 b8c6 f1b5 f8b4\n\
e2e4 e7e5 f2f4 e5f4 g1f3 g7g5\n\
e2e4 e7e5 f1c4 g8f6 d2d3 c7c6\n\
e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6 b1c3 a7a6 c1e3 e7e5 d4b3\n\
e2e4 c7c5 g1f3 b8c6 d2d4 c5d4 f3d4 g8f6 b1c3 d7d6 c1g5 e7e6\n\
e2e4 c7c5 g1f3 e7e6 d2d4 c5d4 f3d4 b8c6 b1c3 d8c7\n\
e2e4 e7e6 d2d4 d7d5 b1c3 g8f6 c1g5 f8e7 e4e5 f6d7\n\
e2e4 e7e6 d2d4 d7d5 e4e5 c7c5 c2c3 b8c6 g1f3 d8b6\n\
e2e4 c7c6 d2d4 d7d5 b1c3 d5e4 c3e4 c8f5 e4g3 f5g6 h2h4 h7h6\n\
e2e4 c7c6 d2d4 d7d5 e4e5 c8f5 g1f3 e7e6 f1e2 c6c5\n\
e2e4 d7d5 e4d5 d8d5 b1c3 d5a5 d2d4 g8f6 g1f3 c7c6\n\
e2e4 d7d6 d2d4 g8f6 b1c3 g7g6 g1f3 f8g7 f1e2 e8g8\n\
e2e4 g7g6 d2d4 f8g7 b1c3 d7d6 g1f3 g8f6\n\
e2e4 g8f6 e4e5 f6d5 d2d4 d7d6 g1f3\n\
e2e4 b8c6 g1f3 e7e5\n\
d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c1g5 f8e7 e2e3 e8g8 g1f3 h7h6 g5h4 b7b6\n\
d2d4 d7d5 c2c4 c7c6 g1f3 g8f6 b1c3 e7e6 e2e3 b8d7 f1d3 d5c4 d3c4 b7b5\n\
d2d4 d7d5 c2c4 d5c4 g1f3 g8f6 e2e3 e7e6 f1c4 c7c5 e1g1 a7a6\n\
d2d4 g8f6 c2c4 e7e6 b1c3 f8b4 e2e3 e8g8 f1d3 d7d5 g1f3 c7c5\n\
d2d4 g8f6 c2c4 e7e6 g1f3 b7b6 g2g3 c8b7 f1g2 f8e7 e1g1 e8g8\n\
d2d4 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6 g1f3 e8g8 f1e2 e7e5 e1g1 b8c6\n\
d2d4 d7d5 g1f3 g8f6 c1f4 c7c5 e2e3 b8c6 c2c3 d8b6\n\
d2d4 d7d5 c1f4 g8f6 e2e3 c7c5 c2c3 b8c6 b1d2 e7e6 g1f3 f8d6\n\
d2d4 e7e6 c2c4 g8f6 b1c3 d7d5\n\
d2d4 f7f5 g2g3 g8f6 f1g2 e7e6 g1f3 f8e7\n\
c2c4 e7e5 b1c3 g8f6 g1f3 b8c6 g2g3 d7d5 c4d5 f6d5\n\
c2c4 g8f6 b1c3 e7e6 e2e4 d7d5\n\
g1f3 d7d5 g2g3 g8f6 f1g2 e7e6 e1g1 f8e7 d2d3 e8g8\n\
g1f3 g8f6 c2c4 g7g6 b1c3 f8g7 e2e4 d7d6 d2d4 e8g8\n\
b2b3 e7e5 c1b2 b8c6 e2e3 d7d5\n\
f2f4 d7d5 g1f3 g8f6 e2e3 g7g6\n\
b1c3 d7d5 e2e4 d5d4 c3e2 e7e5\n\
e2e3 d7d5 d2d4 g8f6 g1f3 e7e6\n\
d2d3 d7d5 g1f3 g8f6 g2g3 c7c5\n\
a2a3 d7d5 d2d4 g8f6\n\
h2h3 e7e5 e2e4 g8f6\n\
g2g3 d7d5 f1g2 g8f6 g1f3 c7c5";
