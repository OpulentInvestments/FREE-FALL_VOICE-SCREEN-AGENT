//! The bought typeface is taken when its file lies among the things of the user. A process keeps its typeface from the first text on, so this is
//! a test of its own.
#![cfg(windows)]

use xenode_desk::parts;
use xenode_glass::text;

#[test]
fn the_typeface_is_taken_from_the_folder_of_the_user() {
    let folder = std::env::temp_dir().join(format!("xenode-typeface-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("fonts")).expect("a folder");
    xenode_home::live_in(&folder);
    let name = "fonts/SuisseIntl-Regular.ttf";
    assert_eq!(parts::part(name), None);
    // Any other one will do, to see that the file is taken: here the letters are all as wide as each other
    if std::fs::copy(r"C:\Windows\Fonts\cour.ttf", folder.join(name)).is_ok() {
        parts::take_typeface();
        let font = text::face(20.0, 400);
        let (narrow, wide) = (font.advance("iiii"), font.advance("mmmm"));
        assert!((narrow - wide).abs() < 0.01, "{narrow} {wide}");
    }
    _ = std::fs::remove_dir_all(&folder);
}
