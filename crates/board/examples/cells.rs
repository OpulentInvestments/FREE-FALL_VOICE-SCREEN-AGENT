//! What is seen on one of the recorded boards: cells GAME PICTURE
use xenode_board::{cells, find};
use xenode_py::number::repr;
use xenode_theatre::{Piece, Theatre};

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .filter_map(|one| one.parse().ok())
        .collect();
    let all: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string("migration/fixtures/boards.json").expect("boards"),
    )
    .expect("boards");
    for pair in args.chunks(2) {
        let piece: Piece = serde_json::from_value(all["games"][pair[0]][pair[1]]["piece"].clone())
            .expect("a piece");
        let [_, _, r, b] = piece.screen;
        let image = Theatre::new(piece)
            .pictured([0, 0, r, b], 0, true)
            .expect("a picture")
            .picture;
        let board = find(&image).expect("a board");
        for (n, cell) in cells(&image.crop(board.area())).iter().enumerate() {
            println!(
                "{}/{} {n} {},{},{}",
                pair[0],
                pair[1],
                repr(cell.part),
                repr(cell.light),
                cell.shape.written()
            );
        }
    }
}
