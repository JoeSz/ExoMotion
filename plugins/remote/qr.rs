//! A QR code for a short text: versions 1 to 5 with the lowest correction, which is one block each.

/// Bytes of data, and of correction, by version.
const SIZES: [(usize, usize); 5] = [(19, 7), (34, 10), (55, 15), (80, 20), (108, 26)];

struct Field {
    size: usize,
    dark: Vec<bool>,
    /// Belongs to a pattern, not to the data.
    fixed: Vec<bool>,
}

impl Field {
    fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.dark[y * self.size + x] = dark;
        self.fixed[y * self.size + x] = true;
    }

    fn is_dark(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }
}

/// Multiplies in the field with 256 elements that QR codes use.
fn times(mut a: u8, mut b: u8) -> u8 {
    let mut all = 0;
    while b > 0 {
        if b & 1 == 1 {
            all ^= a;
        }
        a = (a << 1) ^ if a & 0x80 == 0 { 0 } else { 0x1d };
        b >>= 1;
    }
    all
}

/// Reed-Solomon: so many bytes that repair the others.
fn correction(data: &[u8], count: usize) -> Vec<u8> {
    let (mut generator, mut root) = (vec![1_u8], 1);
    for _ in 0..count {
        let mut next = vec![0; generator.len() + 1];
        for (at, one) in generator.iter().enumerate() {
            next[at] ^= *one;
            next[at + 1] ^= times(*one, root);
        }
        (generator, root) = (next, times(root, 2));
    }
    let mut rest = vec![0; count];
    for byte in data {
        let first = byte ^ rest.remove(0);
        rest.push(0);
        for (one, part) in rest.iter_mut().zip(&generator[1..]) {
            *one ^= times(*part, first);
        }
    }
    rest
}

fn bytes(text: &[u8], room: usize) -> Vec<u8> {
    let mut bits: Vec<bool> = Vec::new();
    let mut add = |value: usize, count: usize| bits.extend((0..count).rev().map(|at| value >> at & 1 == 1));
    // Bytes, so many.
    add(4, 4);
    add(text.len(), 8);
    text.iter().for_each(|byte| add(*byte as usize, 8));
    add(0, 4);
    bits.truncate(room * 8);
    while !bits.len().is_multiple_of(8) {
        bits.push(false);
    }
    let mut all: Vec<u8> =
        bits.chunks(8).map(|byte| byte.iter().fold(0, |all, bit| all << 1 | u8::from(*bit))).collect();
    for filling in [0xec, 0x11].into_iter().cycle() {
        if all.len() >= room {
            break;
        }
        all.push(filling);
    }
    all
}

fn patterns(version: usize) -> Field {
    let size = 17 + 4 * version;
    let mut field = Field { size, dark: vec![false; size * size], fixed: vec![false; size * size] };
    for at in 0..size {
        field.set(6, at, at % 2 == 0);
        field.set(at, 6, at % 2 == 0);
    }
    if version > 1 {
        let middle = size - 7;
        for y in 0..5 {
            for x in 0..5 {
                let ring = usize::max(x.max(4 - x), y.max(4 - y)) - 2;
                field.set(middle + x - 2, middle + y - 2, ring != 1);
            }
        }
    }
    for (left, top) in [(0, 0), (size - 7, 0), (0, size - 7)] {
        for y in 0..9 {
            for x in 0..9 {
                // (With the light line around it.)
                let (there_x, there_y) = ((left + x).wrapping_sub(1), (top + y).wrapping_sub(1));
                if there_x < size && there_y < size {
                    let ring = usize::max(x.max(8 - x), y.max(8 - y)) - 4;
                    field.set(there_x, there_y, ring <= 1 || ring == 3);
                }
            }
        }
    }
    // Room for the format; it is written at last.
    write_format(&mut field, 0);
    field
}

/// Which mask, and the correction "L"; twice.
fn write_format(field: &mut Field, mask: usize) {
    let data = 1 << 3 | mask;
    let mut rest = data << 10;
    for at in (10..15).rev() {
        if rest >> at & 1 == 1 {
            rest ^= 0x537 << (at - 10);
        }
    }
    let bits = (data << 10 | rest) ^ 0x5412;
    let size = field.size;
    for at in 0..15 {
        let dark = bits >> at & 1 == 1;
        // Around the upper left corner.
        match at {
            0..=5 => field.set(8, at, dark),
            6 | 7 => field.set(8, at + 1, dark),
            8 => field.set(7, 8, dark),
            _ => field.set(14 - at, 8, dark),
        }
        // Below the upper right one, and beside the lower left one.
        if at < 8 {
            field.set(size - 1 - at, 8, dark);
        } else {
            field.set(8, size - 15 + at, dark);
        }
    }
    field.set(8, size - 8, true);
}

fn masked(mask: usize, x: usize, y: usize) -> bool {
    0 == match mask {
        0 => (x + y) % 2,
        1 => y % 2,
        2 => x % 3,
        3 => (x + y) % 3,
        4 => (x / 3 + y / 2) % 2,
        5 => x * y % 2 + x * y % 3,
        6 => (x * y % 2 + x * y % 3) % 2,
        _ => ((x + y) % 2 + x * y % 3) % 2,
    }
}

/// From the lower right corner up and down in columns of two.
fn fill(field: &mut Field, all: &[u8], mask: usize) {
    let size = field.size;
    let mut bits = all.iter().flat_map(|byte| (0..8).rev().map(move |at| byte >> at & 1 == 1));
    let mut right = size - 1;
    let mut up = true;
    loop {
        for step in 0..size {
            let y = if up { size - 1 - step } else { step };
            for x in [right, right - 1] {
                if !field.fixed[y * size + x] {
                    field.dark[y * size + x] = bits.next().unwrap_or(false) ^ masked(mask, x, y);
                }
            }
        }
        up = !up;
        if right < 2 {
            break;
        }
        // (The column with the dotted line does not count.)
        right -= if right == 8 { 3 } else { 2 };
    }
}

/// How hard it is to read: long lines and blocks of one colour, and too much of one of them.
fn badness(field: &Field) -> usize {
    let size = field.size;
    let mut all = 0;
    for across in [true, false] {
        for line in 0..size {
            let dark = |at: usize| if across { field.is_dark(at, line) } else { field.is_dark(line, at) };
            let mut long = 1;
            for at in 1..=size {
                if at < size && dark(at) == dark(at - 1) {
                    long += 1;
                } else {
                    all += if long >= 5 { long - 2 } else { 0 };
                    long = 1;
                }
            }
            // What looks like one of the three corners.
            let corner = [true, false, true, true, true, false, true, false, false, false, false];
            for from in 0..=size - corner.len() {
                let same =
                    |back: bool| (0..11).all(|at| dark(from + at) == corner[if back { 10 - at } else { at }]);
                all += if same(false) || same(true) { 40 } else { 0 };
            }
        }
    }
    for y in 1..size {
        for x in 1..size {
            let one = field.is_dark(x, y);
            let block =
                [(x - 1, y), (x, y - 1), (x - 1, y - 1)].iter().all(|(x, y)| field.is_dark(*x, *y) == one);
            all += if block { 3 } else { 0 };
        }
    }
    let dark = field.dark.iter().filter(|dark| **dark).count() * 100 / (size * size);
    all + dark.abs_diff(50) / 5 * 10
}

/// The rows of "0" and "1" (dark). `None`: the text is too long.
pub fn code(text: &str) -> Option<Vec<String>> {
    // (4 bits for the kind and 8 for the length.)
    let version = SIZES.iter().position(|(room, _)| text.len() + 2 <= *room)? + 1;
    let (room, more) = SIZES[version - 1];
    let mut all = bytes(text.as_bytes(), room);
    all.extend(correction(&all, more));
    let one = |mask| {
        let mut field = patterns(version);
        fill(&mut field, &all, mask);
        write_format(&mut field, mask);
        field
    };
    let best = (0..8).map(one).min_by_key(badness)?;
    let row = |y| (0..best.size).map(|x| if best.is_dark(x, y) { '1' } else { '0' }).collect();
    Some((0..best.size).map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_the_standard() {
        // The example "HELLO WORLD" of the well-known tutorial, version 1 with the correction M.
        let data = [32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17];
        assert_eq!(correction(&data, 10), [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]);
        assert_eq!(bytes(b"a", 5), [0x40, 0x16, 0x10, 0xec, 0x11]);
        // The format for L and mask 4 is 110011000101111.
        let mut field = patterns(1);
        write_format(&mut field, 4);
        let read: String = (0..15)
            .rev()
            .map(|at| if at < 8 { field.is_dark(20 - at, 8) } else { field.is_dark(8, 6 + at) })
            .map(|dark| if dark { '1' } else { '0' })
            .collect();
        assert_eq!(read, "110011000101111");
    }

    #[test]
    fn sizes() {
        let rows = |length: usize| code(&"x".repeat(length)).map(|rows| rows.len());
        assert_eq!((rows(17), rows(18), rows(106), rows(107)), (Some(21), Some(25), Some(37), None));
        let one = code("http://192.168.178.23:8010/#123456").unwrap();
        assert!(one.iter().all(|row| row.len() == one.len()));
        assert!(one[0].starts_with("1111111") && one[6].starts_with("11111110101"));
    }
}
