//! Only for the user to start: is a password really black in a picture of the real screen?
//!
//! It opens a small window of its own with an invented password, takes one picture of just that window, and looks at the dots. It touches neither
//! mouse nor keyboard, nothing is sent anywhere, and the picture is only kept when a file is named: boxes [FILE.ppm]

#[path = "../tests/common/mod.rs"]
mod common;

use std::io::Write;
use windows::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos};
use xenode_screen::{capture::Capture, tree, windows as wins};

fn main() {
    wins::count_in_pixels();
    let (window, _) = common::window();
    // SAFETY: our own window, that nothing may lie over for this second.
    unsafe {
        _ = SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE,
        )
    };
    let hwnd = window.0 as isize;
    // Another thread asks, as another program would, while this one draws the window
    let asked = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(900));
        let win = wins::info(hwnd).expect("my window");
        let fields = tree::masks(&win).expect("where the password is");
        let picture = Capture::new(0).image(win.rect).expect("a picture");
        (win, fields, picture)
    });
    while !asked.is_finished() {
        common::live(0.02);
    }
    let (win, fields, picture) = asked.join().expect("it was looked at");
    if let Some(path) = std::env::args().nth(1) {
        let mut file = std::fs::File::create(path).expect("the file");
        writeln!(file, "P6 {} {} 255", picture.wide, picture.high).expect("written");
        file.write_all(picture.dots.as_flattened())
            .expect("written");
    }
    let [l, t, ..] = win.rect;
    let dark = |x: i32, y: i32| picture.dots[y as usize * picture.wide + x as usize] == [0; 3];
    let black = picture.dots.iter().filter(|dot| **dot == [0; 3]).count();
    assert_eq!(
        fields.len(),
        1,
        "there is one password field in this window"
    );
    let [x, y, w, h] = fields[0];
    let all = (y - t..y - t + h).all(|y| (x - l..x - l + w).all(|x| dark(x, y)));
    let rest = black as f64 / picture.dots.len() as f64;
    println!("The password field is {w} x {h} dots, and all of them are black: {all}");
    println!("Of the whole window {:.0} % are black", rest * 100.0);
    if all && rest < 0.5 {
        println!("GOOD: the password is hidden, and the rest can be seen.");
    } else {
        println!("NOT GOOD: please tell your Claude these three lines.");
        std::process::exit(1);
    }
}
