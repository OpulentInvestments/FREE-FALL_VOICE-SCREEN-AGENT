//! It paints up to 60 times a second, beside everything else that a PC does. So one picture has to be quick.
#![cfg(windows)]

use std::time::{Duration, Instant};
use xenode_glass::{
    at, colours,
    look::{self, Bloom, Mood},
    paint::Canvas,
    rect, rgb, text,
};

fn best(mut paint: impl FnMut(f64)) -> Duration {
    // The best of many: other programs may be busy
    (0..60)
        .map(|n| {
            let began = Instant::now();
            paint(n as f64 * 0.016);
            began.elapsed()
        })
        .min()
        .unwrap_or_default()
}

#[test]
fn a_picture_is_painted_in_a_moment() {
    let mut canvas = Canvas::new(920, 240).expect("a canvas");
    let all = canvas.whole();
    let pill = best(|now| {
        canvas.paint(all, 2.0, |p| {
            look::frosted(p, rect(120.0, 52.0, 220.0, 28.0), None);
            let font = text::face(13.0, 580);
            look::faded(
                p,
                rect(132.0, 52.0, 170.0, 28.0),
                "Open my calendar and",
                &font,
                rgb(23, 23, 27),
                1.0,
                34.0,
                false,
            );
            look::blossom(
                p,
                at(230.0, 30.0),
                50.0,
                now,
                Bloom::new(Mood::Working, colours::DEFAULT),
            );
        });
    });
    println!("blossom and pill, twice as large: {pill:?}");
    assert!(pill < Duration::from_millis(12), "{pill:?}");
}
