//! Whether a model sees pictures, and how it counts places in them. It gets a plain picture with one red spot, and says where that is. So nobody
//! has to know each model.

use crate::{
    client::{Client, Meters, Question},
    error::Trouble,
};
use serde_json::{Value, json};
use std::time::Instant;
use xenode_py::re;

const WIDE: usize = 1280;
const HIGH: usize = 720;

/// A picture as JPEG: red, green, blue.
pub fn jpeg(dots: &[u8], wide: usize, high: usize, quality: u8) -> Option<Vec<u8>> {
    use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, quality);
    encoder.set_sampling_factor(SamplingFactor::F_2_2);
    encoder
        .encode(
            dots,
            u16::try_from(wide).ok()?,
            u16::try_from(high).ok()?,
            ColorType::Rgb,
        )
        .ok()?;
    Some(out)
}

fn spot(x: f64, y: f64) -> Vec<u8> {
    let mut dots = [0xf2, 0xf2, 0xf4].repeat(WIDE * HIGH);
    for (n, dot) in dots.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (a, b) = ((n % WIDE) as f64 - x, (n / WIDE) as f64 - y);
        if a * a + b * b <= 26.5 * 26.5 {
            dot.copy_from_slice(&[0xe0, 0x10, 0x30]);
        }
    }
    dots
}

/// A number from `from` up to `to`, by chance.
fn between(from: u32, to: u32) -> f64 {
    let mut some = [0u8; 4];
    _ = getrandom::fill(&mut some);
    (from + u32::from_le_bytes(some) % (to - from)) as f64
}

/// `{"sight": "pixels", "norm1000" (0 to 1000 across and down) or "none", "ms": …, "usage": …}`
pub fn eyesight(client: &Client, model: &str) -> Result<Value, Trouble> {
    let mut spent = Meters::new();
    let mut took = 0.0;
    let result = |sight: &str, took: f64, usage: Meters| json!({"sight": sight, "ms": (took * 1000.0).round(), "usage": usage});
    for _ in 0..2 {
        let (x, y) = (between(840, 1180), between(90, 260)); // here the two ways to count are far apart
        let picture = jpeg(&spot(x, y), WIDE, HIGH, 80);
        let question = Question {
            model,
            instruction: "You look at a picture and say where something is. Reply only with two numbers: X,Y",
            text: "The picture is 1280 x 720 pixels. Where is the middle of the red spot? Reply only: X,Y",
            jpeg: picture.as_deref(),
            ..Question::default()
        };
        let began = Instant::now();
        let (answer, usage) = match client.generate(&question, &mut |_| {}) {
            Ok(one) => one,
            Err(trouble)
                if matches!(trouble.http, Some(400 | 404 | 415 | 422))
                    || matches!(trouble.code, "empty_answer" | "refused")
                        && trouble.text.to_lowercase().contains("image") =>
            {
                // Does it work without pictures?
                let question = Question {
                    model,
                    instruction: "Reply with one word.",
                    text: "Reply with the single word Ready.",
                    ..Question::default()
                };
                let (_, usage) = client.generate(&question, &mut |_| {})?;
                return Ok(result("none", began.elapsed().as_secs_f64(), usage));
            }
            Err(trouble) => return Err(trouble),
        };
        took = began.elapsed().as_secs_f64();
        for (name, value) in usage {
            let sum = spent.get(&name).and_then(Value::as_f64).unwrap_or(0.0)
                + value.as_f64().unwrap_or(0.0);
            spent.insert(
                name,
                if sum.fract() == 0.0 {
                    json!(sum as i64)
                } else {
                    json!(sum)
                },
            );
        }
        let said = re!(r"-?\d+(?:\.\d+)?").all(&answer);
        let said: Vec<f64> = said
            .iter()
            .take(2)
            .filter_map(|one| one.parse().ok())
            .collect();
        let &[mut a, mut b] = said.as_slice() else {
            continue;
        };
        if a.max(b) <= 1.0 {
            (a, b) = (a * 1000.0, b * 1000.0);
        }
        let ways = [
            ("pixels", x, y),
            (
                "norm1000",
                x / WIDE as f64 * 1000.0,
                y / HIGH as f64 * 1000.0,
            ),
        ];
        for (way, u, v) in ways {
            if (a - u).abs() < 45.0 && (b - v).abs() < 45.0 {
                return Ok(result(way, took, spent));
            }
        }
    }
    Ok(result("none", took, spent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_a_jpeg() {
        let made = jpeg(&spot(900.0, 100.0), WIDE, HIGH, 80).expect("a picture");
        assert!(
            made.starts_with(b"\xff\xd8") && made.ends_with(b"\xff\xd9") && made.len() < 40_000,
            "{}",
            made.len()
        );
    }
}
