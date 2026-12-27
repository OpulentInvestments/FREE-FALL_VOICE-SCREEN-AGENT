//! Pictures that the Python app has made of itself, and ours beside them.
//!
//! All of them lie in one PNG. A list says where each one is, and how it came about. With `XENODE_SHOW_IN` set to a folder, both and the
//! difference are written there to look at. With `XENODE_PICTURES` set to a folder, its pictures are taken instead of the kept ones.

use serde_json::Value;
use std::{fs::File, io::BufReader, path::PathBuf};

/// A pixel whose parts are off by more than this, of 255, counts as another one.
const CLEARLY: u8 = 16;

/// Red, green, blue and alpha, already multiplied with their alpha, as they are painted.
pub type Dot = [u8; 4];

pub struct Pictures {
    name: String,
    pub scenes: Vec<Value>,
    wide: usize,
    there: Vec<Dot>,
    mine: Vec<Dot>,
    gap: Vec<Dot>,
    lines: Vec<String>,
    wrong: Vec<String>,
}

impl Pictures {
    pub fn open(name: &str) -> Pictures {
        let folder = std::env::var("XENODE_PICTURES").unwrap_or_else(|_| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../migration/fixtures").to_owned()
        });
        let list = std::fs::read_to_string(format!("{folder}/{name}.json"))
            .expect("the list of the pictures");
        let (wide, there) = read(&format!("{folder}/{name}.png"));
        Pictures {
            name: name.to_owned(),
            scenes: serde_json::from_str(&list).expect("JSON"),
            wide,
            mine: vec![[0; 4]; there.len()],
            gap: vec![[0, 0, 0, 255]; there.len()],
            there,
            lines: Vec::new(),
            wrong: Vec::new(),
        }
    }

    /// How large the picture of this scene is.
    pub fn size(scene: &Value) -> (i32, i32) {
        let n = |n: usize| scene["cell"][n].as_i64().unwrap_or(0) as i32;
        (n(2), n(3))
    }

    /// Hold ours against theirs. `dots`: line after line, blue in the lowest bits. `allowed`: how far each part of a pixel may be off on
    /// average, of 255.
    pub fn check(&mut self, scene: &Value, dots: &[u32], allowed: f64) {
        let n = |n: usize| scene["cell"][n].as_u64().unwrap_or(0) as usize;
        let (left, top, wide, high) = (n(0), n(1), n(2), n(3));
        assert_eq!(dots.len(), wide * high, "{}: another size", scene["name"]);
        let (mut sum, mut most, mut seen, mut off) = (0u64, 0u8, 0u64, 0u64);
        for y in 0..high {
            for x in 0..wide {
                let dot = dots[y * wide + x];
                let made = [
                    (dot >> 16) as u8,
                    (dot >> 8) as u8,
                    dot as u8,
                    (dot >> 24) as u8,
                ];
                let place = (top + y) * self.wide + left + x;
                let real = self.there[place];
                self.mine[place] = made;
                let far: [u8; 4] = std::array::from_fn(|n| made[n].abs_diff(real[n]));
                sum += far.iter().map(|one| *one as u64).sum::<u64>();
                let worst = far.into_iter().max().unwrap_or(0);
                most = most.max(worst);
                off += (worst > CLEARLY) as u64;
                // Only where something is painted
                seen += (real[3] > 0 || made[3] > 0) as u64;
                for part in 0..3 {
                    self.gap[place][part] = (far[part].max(far[3]) as u32 * 4).min(255) as u8;
                }
            }
        }
        let mean = sum as f64 / (seen.max(1) * 4) as f64;
        let name = scene["name"].as_str().unwrap_or("");
        let share = 100.0 * off as f64 / seen.max(1) as f64;
        self.lines
            .push(format!("{mean:7.3} {most:4} {share:7.3} %  {name}"));
        if mean > allowed {
            self.wrong.push(format!("{name}: {mean:.2}"));
        }
    }

    pub fn over(self) {
        if let Some(folder) = std::env::var_os("XENODE_SHOW_IN").map(PathBuf::from) {
            for (kind, dots) in [
                ("mine", &self.mine),
                ("there", &self.there),
                ("gap", &self.gap),
            ] {
                write(
                    folder.join(format!("{}-{kind}.png", self.name)),
                    self.wide,
                    dots,
                );
            }
            println!("{}", self.lines.join("\n"));
        }
        assert!(
            self.wrong.is_empty(),
            "not the same: {}",
            self.wrong.join(", ")
        );
    }
}

/// What is painted, with a colour behind it.
pub fn on_ground(dots: &[u32], ground: [u32; 3]) -> Vec<Dot> {
    dots.iter()
        .map(|dot| {
            let left = 255 - (dot >> 24);
            let part = |n: usize| {
                let own = dot >> (16 - 8 * n) & 255;
                (own + (ground[n] * left + 127) / 255).min(255) as u8
            };
            [part(0), part(1), part(2), 255]
        })
        .collect()
}

/// How far two pictures are from each other.
pub fn far(mine: &[Dot], theirs: &[Dot]) -> u64 {
    mine.iter()
        .zip(theirs)
        .map(|(a, b)| (0..3).map(|n| a[n].abs_diff(b[n]) as u64).sum::<u64>())
        .sum()
}

/// How wide a picture is, and its dots.
pub fn read(file: &str) -> (usize, Vec<Dot>) {
    let mut decoder = png::Decoder::new(BufReader::new(File::open(file).expect("the pictures")));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().expect("a PNG");
    let mut bytes = vec![0; reader.output_buffer_size().expect("a size")];
    let info = reader.next_frame(&mut bytes).expect("a picture");
    let many = info.color_type.samples();
    let dots = bytes[..info.buffer_size()]
        .chunks_exact(many)
        .map(|one| {
            let a = if many == 4 { one[3] } else { 255 };
            let part = |n: usize| ((one[n] as u32 * a as u32 + 127) / 255) as u8;
            [part(0), part(1), part(2), a]
        })
        .collect();
    (info.width as usize, dots)
}

pub fn write(file: PathBuf, wide: usize, dots: &[Dot]) {
    let place = File::create(file).expect("a place to write to");
    let mut encoder = png::Encoder::new(place, wide as u32, (dots.len() / wide) as u32);
    encoder.set_color(png::ColorType::Rgba);
    let plain: Vec<u8> = dots
        .iter()
        .flat_map(|[r, g, b, a]| {
            let back = |one: u8| (one as u32 * 255 / (*a).max(1) as u32).min(255) as u8;
            [back(*r), back(*g), back(*b), *a]
        })
        .collect();
    encoder
        .write_header()
        .and_then(|mut one| one.write_image_data(&plain))
        .expect("written");
}
