//! Exercise the Windows OCR adapter on synthetic pixels, including a cropped view.
#![cfg(windows)]
use xenode_hands::{real::Real, world::World};
use xenode_reflex::{dots::Dots, warm};

#[test]
fn the_task_reader_accepts_a_cropped_blank_picture_after_warmup() {
    let Some(reader) = Real::new().reader() else {
        assert!(
            std::env::var_os("XENODE_READING").is_none(),
            "requested OCR assets are missing"
        );
        return;
    };
    warm().expect("local OCR warmup");
    let white = Dots::new(176, 72, [255; 4]);
    let view = white.view().cut([13, 4, 133, 44]);
    assert!(reader.texts(view, false).expect("blank picture").is_empty());
    assert_eq!(
        reader.lines(&[view, view], true).expect("two lines").len(),
        2
    );
}
