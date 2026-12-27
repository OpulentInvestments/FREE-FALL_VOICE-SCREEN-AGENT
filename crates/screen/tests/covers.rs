//! Nothing private is ever in a picture. The screen here is invented: every dot is white, so whatever is black was made black. One test for each
//! reason that the Python app has.
#![cfg(windows)]

use xenode_mind::{
    rows::{EDIT, Rect, Row, TEXT},
    veil::Veil,
    window::Window,
};
use xenode_screen::{
    Seen, Unseen,
    capture::{Capture, Scene},
    picture::{Box4, Picture},
};

const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];

#[derive(Default)]
struct Invented {
    shut: bool,
    blind: bool,
    /// Each window, and where its passwords stand. None: it does not say.
    windows: Vec<(Window, Option<Vec<Rect>>)>,
    guards: Vec<&'static str>,
    /// What the windows tell. None: nothing at all.
    rows: Option<Vec<Row>>,
}

impl Scene for Invented {
    fn shut_out(&self) -> bool {
        self.shut
    }
    fn dots(&self, part: Box4) -> Seen<Picture> {
        if self.blind {
            return Err(Unseen::new("no screen"));
        }
        let (wide, high) = ((part[2] - part[0]) as usize, (part[3] - part[1]) as usize);
        Ok(Picture {
            wide,
            high,
            dots: vec![WHITE; wide * high],
        })
    }
    fn windows(&self) -> Vec<Window> {
        self.windows.iter().map(|one| one.0.clone()).collect()
    }
    fn guarded(&self, win: &Window) -> bool {
        self.guards.contains(&&*win.exe)
    }
    fn masks(&self, win: &Window) -> Seen<Vec<Rect>> {
        let one = self.windows.iter().find(|one| one.0.hwnd == win.hwnd);
        one.and_then(|one| one.1.clone())
            .ok_or_else(|| Unseen::new("Secure field bounds unavailable"))
    }
    fn rows(&self, _: &Window) -> Seen<Vec<Row>> {
        self.rows.clone().ok_or_else(|| Unseen::new("no answer"))
    }
}

fn window(hwnd: isize, title: &str, exe: &str, rect: Box4) -> Window {
    Window {
        hwnd,
        title: title.into(),
        exe: exe.into(),
        cls: "x".into(),
        pid: hwnd as u32,
        rect,
    }
}

const REGION: Box4 = [100, 100, 500, 400];
const LARGE: Box4 = [100, 100, 500, 400];

fn taken(scene: &Invented, camera: &mut Capture) -> Picture {
    camera.image_of(scene, REGION).expect("a picture")
}

/// Every dot of this part of the screen is black, and there is one.
fn black(picture: &Picture, [l, t, r, b]: Box4) -> bool {
    (t..b).all(|y| {
        (l..r)
            .all(|x| picture.dots[(y - 100) as usize * picture.wide + (x - 100) as usize] == BLACK)
    })
}

fn count(picture: &Picture) -> usize {
    picture.dots.iter().filter(|one| **one == BLACK).count()
}

#[test]
fn a_password_field_is_black_and_the_rest_is_not() {
    let scene = Invented {
        windows: vec![(
            window(1, "Shop", "a.exe", LARGE),
            Some(vec![[200, 200, 120, 30]]),
        )],
        ..Invented::default()
    };
    let mut camera = Capture::new(0);
    let picture = taken(&scene, &mut camera);
    assert!(black(&picture, [196, 196, 325, 235]));
    assert_eq!(count(&picture), 129 * 39);
    assert!(!camera.safe_point(200, 200) && !camera.safe_point(324, 234));
    assert!(camera.safe_point(325, 235));
}

#[test]
fn an_app_that_does_not_say_where_its_passwords_are_is_not_shown() {
    let scene = Invented {
        windows: vec![(window(1, "Shop", "a.exe", [150, 150, 300, 250]), None)],
        ..Invented::default()
    };
    let picture = taken(&scene, &mut Capture::new(0));
    assert!(black(&picture, [150, 150, 300, 250]));
    assert_eq!(count(&picture), 159 * 109);
}

#[test]
fn a_window_that_guards_passwords_is_not_shown() {
    let scene = Invented {
        windows: vec![(
            window(1, "My vault", "keepass.exe", [150, 150, 300, 250]),
            Some(vec![]),
        )],
        guards: vec!["keepass.exe"],
        ..Invented::default()
    };
    assert!(black(
        &taken(&scene, &mut Capture::new(0)),
        [150, 150, 300, 250]
    ));
}

#[test]
fn a_page_to_sign_in_is_not_shown_unless_the_user_works_there() {
    let field = [200, 200, 120, 30];
    let scene = Invented {
        windows: vec![(
            window(1, "Sign in to your account", "msedge.exe", LARGE),
            Some(vec![field]),
        )],
        ..Invented::default()
    };
    let mut camera = Capture::new(0);
    assert_eq!(count(&taken(&scene, &mut camera)), 400 * 300);
    camera.sign_in = true;
    let picture = taken(&scene, &mut camera);
    assert!(black(&picture, [200, 200, 320, 230]));
    assert_eq!(count(&picture), 129 * 39);
}

#[test]
fn only_what_can_be_seen_of_a_window_is_black() {
    // The one in front lies over most of the vault, and has nothing to hide
    let scene = Invented {
        windows: vec![
            (
                window(1, "Notes", "a.exe", [100, 100, 400, 400]),
                Some(vec![]),
            ),
            (window(2, "My vault", "keepass.exe", LARGE), Some(vec![])),
            (window(3, "Behind all of them", "b.exe", LARGE), None),
        ],
        guards: vec!["keepass.exe"],
        ..Invented::default()
    };
    let picture = taken(&scene, &mut Capture::new(0));
    assert!(black(&picture, [400, 100, 500, 400]));
    // The third window lies below the first one as well, and says nothing: so it is covered where the vault was
    assert_eq!(count(&picture), 104 * 300);
}

#[test]
fn a_field_of_a_window_below_is_covered_as_well() {
    let scene = Invented {
        windows: vec![
            (
                window(1, "Notes", "a.exe", [100, 100, 250, 400]),
                Some(vec![]),
            ),
            (
                window(2, "Shop", "b.exe", LARGE),
                Some(vec![[240, 200, 60, 20]]),
            ),
        ],
        ..Invented::default()
    };
    assert!(black(
        &taken(&scene, &mut Capture::new(0)),
        [240, 200, 300, 220]
    ));
}

#[test]
fn a_password_that_was_said_is_black_also_where_everybody_can_read_it() {
    let row = |title: &str, value: &str, kind, rect| Row {
        title: title.into(),
        value: Some(value.into()),
        kind,
        rect,
        ..Row::default()
    };
    let mut scene = Invented {
        windows: vec![(window(1, "Shop", "a.exe", LARGE), Some(vec![]))],
        rows: Some(vec![
            row("Name", "Mira", EDIT, [200, 150, 120, 30]),
            row("Message", "marigold-77", EDIT, [200, 200, 120, 30]),
            row(
                "Your password is Marigold-77",
                "",
                TEXT,
                [200, 300, 120, 30],
            ),
        ]),
        ..Invented::default()
    };
    let mut camera = Capture::new(0);
    assert_eq!(count(&taken(&scene, &mut camera)), 0);
    let mut veil = Veil::default();
    veil.hide("marigold-77");
    camera.veil = veil;
    let picture = taken(&scene, &mut camera);
    assert!(black(&picture, [196, 196, 325, 235]) && black(&picture, [196, 296, 325, 335]));
    assert_eq!(count(&picture), 2 * 129 * 39);
    // A window that does not tell its texts now could show it
    scene.rows = None;
    assert_eq!(count(&taken(&scene, &mut camera)), 400 * 300);
}

#[test]
fn our_own_windows_are_left_out_by_windows_itself() {
    let scene = Invented {
        windows: vec![(window(7, "Sign in", "own.exe", LARGE), None)],
        ..Invented::default()
    };
    assert_eq!(count(&taken(&scene, &mut Capture::new(7))), 0);
}

#[test]
fn there_is_no_picture_when_nobody_may_look() {
    let shut = Invented {
        shut: true,
        ..Invented::default()
    };
    assert!(Capture::new(0).image_of(&shut, REGION).is_err());
    let blind = Invented {
        blind: true,
        ..Invented::default()
    };
    assert!(Capture::new(0).image_of(&blind, REGION).is_err());
}
