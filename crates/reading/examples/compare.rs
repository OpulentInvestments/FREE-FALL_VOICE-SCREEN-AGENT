//! Works on pictures from a file, for migration/reading.py, which holds the results against those of the live Python app:
//!
//!     compare size|parts|texts|digits|lines IN OUT
//!
//! IN holds numbers of 32 bits and pictures of three bytes a dot. For `size`: old width and height, new ones, 0 to 2 for area, linear and cubic,
//! then the dots. For the others: width, height, the dots. OUT gets the new dots, or a line of JSON for each picture.

#[cfg(windows)]
fn main() {
    use serde_json::json;
    use std::{fs, io::Write, time::Instant};
    use xenode_reading::{Picture, boxes, lines, load, parts::parts, size, texts, warm};

    let args: Vec<String> = std::env::args().collect();
    let [_, what, from, to] = &args[..] else {
        panic!("compare size|parts|texts|digits|lines IN OUT")
    };
    let file = fs::read(from).expect("the pictures");
    let mut out = std::io::BufWriter::new(fs::File::create(to).expect("a place for the results"));
    let mut rest = &file[..];
    let number = |rest: &mut &[u8]| {
        let (one, more) = rest.split_first_chunk::<4>().expect("a number");
        *rest = more;
        u32::from_le_bytes(*one) as usize
    };
    if !matches!(&**what, "size" | "parts") {
        let begun = Instant::now();
        load().expect("the networks");
        let loaded = begun.elapsed();
        warm().expect("the networks");
        eprintln!(
            "loaded after {} ms, warm after {} ms",
            loaded.as_millis(),
            begun.elapsed().as_millis()
        );
    }
    let mut took = 0.0;
    while !rest.is_empty() {
        let (wide, high) = (number(&mut rest), number(&mut rest));
        let new =
            (what == "size").then(|| (number(&mut rest), number(&mut rest), number(&mut rest)));
        let (dots, more) = rest.split_at(wide * high * 3);
        rest = more;
        let picture = Picture::new(dots.as_chunks::<3>().0, wide, high, wide);
        let begun = Instant::now();
        if let Some((w, h, how)) = new {
            let how = [size::How::Area, size::How::Linear, size::How::Cubic][how];
            let small = size::sized(picture, w, h, how);
            took += begun.elapsed().as_secs_f64();
            out.write_all(small.as_flattened()).expect("written");
            continue;
        }
        let told = match &**what {
            "parts" => {
                let on: Vec<bool> = dots
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|one| one[0] > 127)
                    .collect();
                let all = parts(&on, wide);
                json!(
                    all.iter()
                        .map(|one| json!([one.place, one.dots]))
                        .collect::<Vec<_>>()
                )
            }
            "lines" => {
                let read = lines(&[picture], false).expect("read");
                json!([read[0].0, read[0].1])
            }
            _ => {
                let all = boxes(picture).expect("found");
                let read = texts(picture, what == "digits").expect("read");
                took += begun.elapsed().as_secs_f64();
                let read = read
                    .iter()
                    .map(|one| json!([one.text, one.place, one.sure]));
                json!([all, read.collect::<Vec<_>>()])
            }
        };
        writeln!(out, "{told}").expect("written");
    }
    eprintln!("{:.1} ms", took * 1000.0);
}

#[cfg(not(windows))]
fn main() {}
