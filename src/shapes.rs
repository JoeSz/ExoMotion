//! Our icons (paths of SVG) as drawings for mpv, which only knows those of ASS subtitles: "m 1 2 l 3 4 …". Curves become short lines.
//! ASS fills by direction, so holes are turned around.

type Point = (f64, f64);

/// The numbers of a path, one after the other: "1.5-2.3.4", and the flags of arcs, which may stick together: "0016".
struct Numbers<'a> {
    text: &'a [u8],
    at: usize,
}

impl Numbers<'_> {
    fn skip(&mut self) {
        while self.text.get(self.at).is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b',') {
            self.at += 1;
        }
    }

    fn letter(&mut self) -> Option<u8> {
        self.skip();
        let letter = self.text.get(self.at).copied().filter(u8::is_ascii_alphabetic)?;
        self.at += 1;
        Some(letter)
    }

    fn next(&mut self) -> Option<f64> {
        self.skip();
        let begin = self.at;
        let mut point = false;
        while let Some(byte) = self.text.get(self.at) {
            match byte {
                b'-' | b'+' if self.at == begin => {}
                b'.' if !point => point = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            self.at += 1;
        }
        std::str::from_utf8(&self.text[begin..self.at]).ok()?.parse().ok()
    }

    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let flag = *self.text.get(self.at)?;
        self.at += 1;
        Some(flag == b'1')
    }
}

/// An arc as short lines (the formulas of the SVG standard, appendix "Elliptical arc implementation notes"; our icons are not turned).
fn arc(line: &mut Vec<Point>, from: Point, radii: Point, large: bool, sweep: bool, to: Point) {
    let (mut rx, mut ry) = (radii.0.abs(), radii.1.abs());
    let (x, y) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    if rx == 0.0 || ry == 0.0 || (x == 0.0 && y == 0.0) {
        return line.push(to);
    }
    let too_far = (x / rx).powi(2) + (y / ry).powi(2);
    if too_far > 1.0 {
        (rx, ry) = (rx * too_far.sqrt(), ry * too_far.sqrt());
    }
    let below = (rx * y).powi(2) + (ry * x).powi(2);
    let part =
        (((rx * ry).powi(2) - below).max(0.0) / below).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (part * rx * y / ry, -part * ry * x / rx);
    let begin = ((y - cy) / ry).atan2((x - cx) / rx);
    let end = ((-y - cy) / ry).atan2((-x - cx) / rx);
    let mut round = end - begin;
    let whole = std::f64::consts::TAU;
    if sweep && round < 0.0 {
        round += whole;
    } else if !sweep && round > 0.0 {
        round -= whole;
    }
    let middle = (cx + (from.0 + to.0) / 2.0, cy + (from.1 + to.1) / 2.0);
    let steps = (round.abs() / 0.25).ceil().max(1.0) as usize;
    for step in 1..steps {
        let angle = begin + round * step as f64 / steps as f64;
        line.push((middle.0 + rx * angle.cos(), middle.1 + ry * angle.sin()));
    }
    line.push(to);
}

/// The outlines of a path. What is not understood ends it there.
fn outlines(path: &str) -> Vec<Vec<Point>> {
    let mut numbers = Numbers { text: path.as_bytes(), at: 0 };
    let (mut all, mut line): (Vec<Vec<Point>>, Vec<Point>) = (Vec::new(), Vec::new());
    let (mut now, mut begin, mut order) = ((0.0, 0.0), (0.0, 0.0), 0_u8);
    loop {
        match numbers.letter() {
            Some(letter) => order = letter,
            None if numbers.at >= numbers.text.len() => break,
            // Once more the same; after a move come lines.
            None if order == b'M' => order = b'L',
            None if order == b'm' => order = b'l',
            None => {}
        }
        let base = if order.is_ascii_lowercase() { now } else { (0.0, 0.0) };
        let point = |numbers: &mut Numbers| Some((base.0 + numbers.next()?, base.1 + numbers.next()?));
        let done = match order.to_ascii_uppercase() {
            b'M' => point(&mut numbers).map(|to| {
                if line.len() > 2 {
                    all.push(std::mem::take(&mut line));
                }
                (now, begin) = (to, to);
                line = vec![to];
            }),
            b'L' => point(&mut numbers).map(|to| {
                now = to;
                line.push(to);
            }),
            b'H' => numbers.next().map(|x| {
                now.0 = base.0 + x;
                line.push(now);
            }),
            b'V' => numbers.next().map(|y| {
                now.1 = base.1 + y;
                line.push(now);
            }),
            b'C' => (|| {
                let (a, b, to) = (point(&mut numbers)?, point(&mut numbers)?, point(&mut numbers)?);
                for step in 1..=8 {
                    let t = f64::from(step) / 8.0;
                    let of = |p: f64, a: f64, b: f64, q: f64| {
                        let s = 1.0 - t;
                        s * s * s * p + 3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t * q
                    };
                    line.push((of(now.0, a.0, b.0, to.0), of(now.1, a.1, b.1, to.1)));
                }
                now = to;
                Some(())
            })(),
            b'A' => (|| {
                let radii = (numbers.next()?, numbers.next()?);
                numbers.next()?;
                let (large, sweep) = (numbers.flag()?, numbers.flag()?);
                let to = point(&mut numbers)?;
                arc(&mut line, now, radii, large, sweep, to);
                now = to;
                Some(())
            })(),
            b'Z' => {
                now = begin;
                if line.len() > 2 {
                    all.push(std::mem::take(&mut line));
                }
                line = vec![now];
                Some(())
            }
            _ => None,
        };
        if done.is_none() {
            break;
        }
    }
    if line.len() > 2 {
        all.push(line);
    }
    all
}

fn is_inside(point: Point, line: &[Point]) -> bool {
    let mut inside = false;
    for (at, a) in line.iter().enumerate() {
        let b = line[(at + 1) % line.len()];
        if (a.1 > point.1) != (b.1 > point.1) && point.0 < (b.0 - a.0) * (point.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

/// The text of an SVG file with one path → the drawing, `size` wide and high, its corner at (x, y).
pub fn drawing(svg: &str, (x, y): Point, size: f64) -> String {
    let path = svg.split(" d=\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_default();
    let all = outlines(path);
    let mut out = String::new();
    for (at, line) in all.iter().enumerate() {
        let around =
            all.iter().enumerate().filter(|(other, one)| *other != at && is_inside(line[0], one)).count();
        let area: f64 =
            line.iter().zip(line.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
        let mut line = line.clone();
        if (area > 0.0) == (around % 2 == 1) {
            line.reverse();
        }
        for (number, (px, py)) in line.iter().enumerate() {
            let order = ["m", "l", ""][number.min(2)];
            out += &format!("{order} {:.1} {:.1} ", x + px * size / 24.0, y + py * size / 24.0);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle() {
        let svg = r#"<svg><path d="M7 4.5v15l12-7.5z"/></svg>"#;
        assert_eq!(drawing(svg, (100.0, 0.0), 48.0).trim(), "m 138.0 24.0 l 114.0 39.0  114.0 9.0");
    }

    #[test]
    fn a_hole_goes_the_other_way() {
        let all = outlines("M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 5v14a7 7 0 0 1 0-14z");
        assert_eq!(all.len(), 2);
        // The circle reaches from 3 to 21 on both sides.
        let ends = |of: fn(&Point) -> f64| {
            let numbers = all[0].iter().map(of);
            (numbers.clone().fold(99.0, f64::min).round(), numbers.fold(0.0, f64::max).round())
        };
        assert_eq!((ends(|p| p.0), ends(|p| p.1)), ((3.0, 21.0), (3.0, 21.0)));
        assert!(is_inside(all[1][0], &all[0]) && !is_inside(all[0][0], &all[1]));
    }

    #[test]
    fn numbers_without_space() {
        assert_eq!(outlines("M1-2.5.5 3l.5.5z"), [vec![(1.0, -2.5), (0.5, 3.0), (1.0, 3.5)]]);
        assert!(outlines("M1 1 x 2").is_empty());
    }
}
