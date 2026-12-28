//! HDR10+: how bright each scene is meant to be. ffmpeg does not hand that over when it packs a film again, but x265 takes it from a file.
//! It lies in small packets beside the pictures (SEI, SMPTE ST 2094-40); they are taken out without unpacking the film.
use crate::cut::Tools;
use crate::probe::{beside, Stream};
use crate::run::{run, Broken, Signals};
use std::path::{Path, PathBuf};

/// For one picture. What x265 does not write (how many very bright points there are) is not among it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// In nits; of the monitor that it was made for.
    monitor: u32,
    brightest: [u32; 3],
    average: u32,
    /// Percent, and the brightness there.
    spread: Vec<(u32, u32)>,
    curve: Option<(u32, u32, Vec<u32>)>,
}

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: usize) -> Option<u32> {
        let mut number = 0;
        for _ in 0..count {
            let byte = self.bytes.get(self.at / 8)?;
            number = number << 1 | u32::from(byte >> (7 - self.at % 8) & 1);
            self.at += 1;
        }
        Some(number)
    }

    /// A table that is not needed here: its size, and four bits for each field.
    fn skip_table(&mut self) -> Option<()> {
        if self.take(1)? == 1 {
            let fields = self.take(5)? * self.take(5)?;
            for _ in 0..fields {
                self.take(4)?;
            }
        }
        Some(())
    }
}

/// The content of one message of the kind "registered by ITU-T T.35".
fn data(message: &[u8]) -> Option<Data> {
    // The United States, Samsung (0x3C), 1, 4: HDR10+.
    let rest = message.strip_prefix(&[0xB5, 0x00, 0x3C, 0x00, 0x01, 0x04])?;
    let mut bits = Bits { bytes: rest, at: 8 };
    // (More than one window has never been used.)
    if bits.take(2)? != 1 {
        return None;
    }
    let monitor = bits.take(27)?;
    bits.skip_table()?;
    let brightest = [bits.take(17)?, bits.take(17)?, bits.take(17)?];
    let average = bits.take(17)?;
    let mut spread = Vec::new();
    for _ in 0..bits.take(4)? {
        spread.push((bits.take(7)?, bits.take(17)?));
    }
    bits.take(10)?;
    bits.skip_table()?;
    let mut curve = None;
    if bits.take(1)? == 1 {
        let (x, y) = (bits.take(12)?, bits.take(12)?);
        let count = bits.take(4)?;
        curve = Some((x, y, (0..count).map(|_| bits.take(10)).collect::<Option<Vec<u32>>>()?));
    }
    Some(Data { monitor, brightest, average, spread, curve })
}

/// The packets of one picture, each one behind 00 00 01.
fn in_packets(bytes: &[u8]) -> Option<Data> {
    let mut starts: Vec<usize> =
        (0..bytes.len().saturating_sub(2)).filter(|at| bytes[*at..].starts_with(&[0, 0, 1])).collect();
    starts.push(bytes.len());
    starts.windows(2).find_map(|pair| {
        // (Two bytes tell the kind.)
        let packet = bytes.get(pair[0] + 5..pair[1])?;
        // 00 00 03 stands for 00 00.
        let mut plain = Vec::with_capacity(packet.len());
        for (at, byte) in packet.iter().enumerate() {
            if *byte != 3 || !packet[..at].ends_with(&[0, 0]) {
                plain.push(*byte);
            }
        }
        let mut rest = plain.as_slice();
        while rest.len() > 2 {
            let mut number = || {
                let mut sum = 0;
                loop {
                    let (byte, behind) = rest.split_first()?;
                    rest = behind;
                    sum += usize::from(*byte);
                    if *byte != 255 {
                        return Some(sum);
                    }
                }
            };
            let (kind, size) = (number()?, number()?);
            let message = rest.get(..size)?;
            if let Some(found) = data(message).filter(|_| kind == 4) {
                return Some(found);
            }
            rest = &rest[size..];
        }
        None
    })
}

/// The lines of `-f framecrc`: "0, dts, pts, duration, size, 0x…" → pts and size. And how long one tick is.
fn times(told: &str) -> (f64, Vec<(i64, usize)>) {
    let mut tick = 0.001;
    let mut all = Vec::new();
    for line in told.lines() {
        if let Some(base) = line.strip_prefix("#tb 0: ") {
            let mut parts = base.split('/').map(|part| part.trim().parse::<f64>().unwrap_or(1.0));
            tick = parts.next().unwrap_or(1.0) / parts.next().unwrap_or(1000.0);
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        if let (false, Some(pts), Some(size)) = (line.starts_with('#'), fields.get(2), fields.get(4)) {
            if let (Ok(pts), Ok(size)) = (pts.parse(), size.parse()) {
                all.push((pts, size));
            }
        }
    }
    (tick, all)
}

/// All pictures of a film with their time in seconds, in the order in which they are seen.
pub struct Film {
    pictures: Vec<(f64, Option<Data>)>,
}

impl Film {
    /// `folder`: for files that are only needed in between.
    pub fn read(
        tools: &Tools,
        path: &Path,
        video: &Stream,
        folder: &Path,
        signals: &Signals,
    ) -> Result<Film, Broken> {
        let name = |end: &str| folder.join(format!(".exomotion-{}-plus.{end}", std::process::id()));
        let (packets, sizes, all) = (name("sei"), name("sizes"), name("times"));
        let map = format!("0:{}", video.index);
        let mut words: Vec<String> = ["-copyts", "-i"].map(String::from).into();
        words.push(path.to_string_lossy().into_owned());
        let only = "hevc_mp4toannexb,filter_units=pass_types=39";
        for (target, form, filter) in
            [(&packets, "rawvideo", only), (&sizes, "framecrc", only), (&all, "framecrc", "null")]
        {
            words.extend(["-map", &map, "-c", "copy", "-bsf:v", filter, "-f", form].map(String::from));
            words.push(target.to_string_lossy().into_owned());
        }
        let done = run(&tools.ffmpeg, &words, signals, &mut |_| {}, &|_| {});
        let read = |path: &PathBuf| std::fs::read(path).unwrap_or_default();
        let (bytes, sizes_told, all_told) = (read(&packets), read(&sizes), read(&all));
        for file in [&packets, &sizes, &all] {
            let _ = std::fs::remove_file(file);
        }
        done?;
        let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
        Ok(Film::new(&bytes, &text(sizes_told), &text(all_told)))
    }

    fn new(packets: &[u8], sizes: &str, all: &str) -> Film {
        let mut found = std::collections::HashMap::new();
        let mut at = 0;
        for (pts, size) in times(sizes).1 {
            if let Some(data) = packets.get(at..at + size).and_then(in_packets) {
                found.insert(pts, data);
            }
            at += size;
        }
        let (tick, mut pictures) = times(all);
        pictures.sort_unstable();
        Film {
            pictures: pictures.into_iter().map(|(pts, _)| (pts as f64 * tick, found.remove(&pts))).collect(),
        }
    }

    /// Of these pictures (from, until; in seconds). A picture without data has those of the one before it. `None`: there are none at all.
    pub fn part(&self, span: Option<(f64, f64)>) -> Option<Vec<Data>> {
        let (from, until) = span.unwrap_or((f64::MIN, f64::MAX));
        let mut last = self.pictures.iter().find_map(|(_, data)| data.clone())?;
        let mut all = Vec::new();
        for (time, data) in &self.pictures {
            if let Some(data) = data {
                last = data.clone();
            }
            if *time >= from && *time < until {
                all.push(last.clone());
            }
        }
        Some(all)
    }
}

/// The film has such data. (Only those of HEVC can be taken out.)
pub fn is_in(ffprobe: &Path, path: &Path, video: &Stream) -> bool {
    video.transfer == "smpte2084" && beside(ffprobe, path).iter().any(|name| name.contains("2094-40"))
}

/// The file for `dhdr10-info` of x265.
pub fn json(all: &[Data]) -> String {
    let (mut scene, mut inside, mut last) = (0, 0, None);
    let scenes = all.iter().enumerate().map(|(number, data)| {
        if last.is_some_and(|last| last != data) {
            (scene, inside) = (scene + 1, 0);
        }
        last = Some(data);
        let (percents, values): (Vec<u32>, Vec<u32>) = data.spread.iter().copied().unzip();
        let mut one = serde_json::json!({
            "LuminanceParameters": {
                "AverageRGB": data.average,
                "LuminanceDistributions": { "DistributionIndex": percents, "DistributionValues": values },
                "MaxScl": data.brightest,
            },
            "NumberOfWindows": 1,
            "TargetedSystemDisplayMaximumLuminance": data.monitor,
            "SceneFrameIndex": inside,
            "SceneId": scene,
            "SequenceFrameIndex": number,
        });
        if let Some((x, y, anchors)) = &data.curve {
            one["BezierCurveData"] =
                serde_json::json!({ "Anchors": anchors, "KneePointX": x, "KneePointY": y });
        }
        inside += 1;
        one
    });
    let scenes: Vec<serde_json::Value> = scenes.collect();
    let profile = if all.iter().any(|data| data.curve.is_some()) { "B" } else { "A" };
    serde_json::json!({ "JSONInfo": { "HDR10plusProfile": profile, "Version": "1.0" }, "SceneInfo": scenes })
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes bits, the other way round than `Bits`.
    fn bits(fields: &[(u32, usize)]) -> Vec<u8> {
        let all: Vec<u8> = fields
            .iter()
            .flat_map(|(number, count)| (0..*count).rev().map(move |bit| (number >> bit & 1) as u8))
            .collect();
        all.chunks(8)
            .map(|eight| eight.iter().enumerate().fold(0, |sum, (at, bit)| sum | bit << (7 - at)))
            .collect()
    }

    fn sample() -> (Data, Vec<u8>) {
        let data = Data {
            monitor: 400,
            brightest: [3340, 2870, 0],
            average: 510,
            spread: vec![(1, 30), (99, 2940)],
            curve: Some((0, 0, vec![102, 922])),
        };
        let mut message = vec![0xB5, 0x00, 0x3C, 0x00, 0x01, 0x04];
        message.extend(bits(&[
            (1, 8),
            (1, 2),
            (400, 27),
            (0, 1),
            (3340, 17),
            (2870, 17),
            (0, 17),
            (510, 17),
            (2, 4),
            (1, 7),
            (30, 17),
            (99, 7),
            (2940, 17),
            (1, 10),
            (0, 1),
            (1, 1),
            (0, 12),
            (0, 12),
            (2, 4),
            (102, 10),
            (922, 10),
            (0, 1),
        ]));
        // Another message before it, then the end.
        let mut plain = vec![137, 2, 9, 9, 4, message.len() as u8];
        plain.extend(message);
        plain.push(0x80);
        let mut packet = vec![0, 0, 0, 1, 0x4E, 1];
        let mut zeros = 0;
        for byte in plain {
            if zeros == 2 && byte <= 3 {
                packet.push(3);
                zeros = 0;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            packet.push(byte);
        }
        (data, packet)
    }

    #[test]
    fn a_packet() {
        let (data, packet) = sample();
        assert!(packet.windows(4).any(|four| four[..3] == [0, 0, 3]), "nothing is escaped: {packet:x?}");
        assert_eq!(in_packets(&packet), Some(data));
        assert_eq!(in_packets(&packet[..30]), None);
        assert_eq!(in_packets(&[0, 0, 1, 0x4E, 1, 5, 200, 1]), None);
    }

    #[test]
    fn pictures_in_the_order_of_seeing() {
        let (data, packet) = sample();
        let size = packet.len();
        // Packed: 0, 3, 1, 2; the one at 1 has no data.
        let sizes = format!(
            "#tb 0: 1/10\n0, 0, 0, 1, {size}, 0x1\n0, 1, 3, 1, {size}, 0x1\n0, 3, 2, 1, {size}, 0x1\n"
        );
        let all = "#tb 0: 1/10\n0, 0, 0, 1, 900, 0x1\n0, 1, 3, 1, 90, 0x1\n0, 2, 1, 1, 9, 0x1\n0, 3, 2, 1, 9, 0x1\n";
        let film = Film::new(&packet.repeat(3), &sizes, all);
        assert_eq!(
            film.pictures.iter().map(|(time, data)| (*time, data.is_some())).collect::<Vec<_>>(),
            [(0.0, true), (0.1, false), (0.2, true), (0.30000000000000004, true)]
        );
        assert_eq!(film.part(None), Some(vec![data.clone(); 4]));
        assert_eq!(film.part(Some((0.05, 0.25))).unwrap().len(), 2);
        assert_eq!(Film::new(&[], "", all).part(None), None);
        let told: serde_json::Value =
            serde_json::from_str(&json(&[data.clone(), Data { average: 1, ..data }])).unwrap();
        assert_eq!(told["SceneInfo"][1]["SceneId"], 1);
        assert_eq!(
            told["SceneInfo"][0]["LuminanceParameters"]["LuminanceDistributions"]["DistributionIndex"][1],
            99
        );
        assert_eq!(told["JSONInfo"]["HDR10plusProfile"], "B");
    }
}
