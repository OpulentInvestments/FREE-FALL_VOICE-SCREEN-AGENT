//! The recogniser of Windows with phrases that the voice of Windows has written into memory. Nothing is played. Where one of the two is missing,
//! there is nothing to look at.
#![cfg(windows)]

mod common;

use xenode_mind::called::Called;
use xenode_sound::windows::{CALLS, Kind, LETTERS, Windows};

#[test]
fn it_hears_its_name_a_stop_and_what_is_spelled() {
    let ear = Windows::new(&Called::new("Leo"));
    if !ear.there() {
        eprintln!("this Windows has no recogniser for English");
        return;
    }
    let all = [
        (Kind::Call, "Freefall", "freefall", CALLS),
        (Kind::Call, "Hey Leo", "hey leo", CALLS),
        (Kind::Call, "stop", "stop", CALLS),
        (Kind::Spell, "tango seven dot", "tango seven dot", LETTERS),
        (Kind::Spell, "start over", "start over", LETTERS),
    ];
    for (kind, said, wanted, least) in all {
        let Some(pcm) = common::say("Zira", 0, said) else {
            eprintln!("this Windows has no such voice");
            return;
        };
        let (text, sure) = ear.heard(kind, &pcm);
        assert_eq!(text, wanted);
        assert!(sure >= least, "{said}: {sure}");
    }
    let (text, sure) = ear.heard(Kind::Call, &[0; 32000]);
    assert_eq!((text.as_str(), sure), ("", 0.0));
}
