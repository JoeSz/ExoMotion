//! The buttons below the picture: which there are, which are shown in what order, and which of them fit. Their names and icons are in
//! ui/bar.slint. (As the toolbar of ExoImageViewer, src/toolbar.rs.)

/// A line between two groups; it may be there several times.
pub const LINE: &str = "-";
/// What comes after it lies at the right edge.
pub const GAP: &str = "gap";

/// In the order in which a hidden one is offered: behind the one before it.
pub const ALL: [&str; 28] = [
    "open",
    "address",
    "back",
    "play",
    "forward",
    "stop",
    "previous",
    "next",
    "slower",
    "faster",
    "shuffle",
    "repeat",
    GAP,
    "volume",
    "sound",
    "next-audio",
    "next-subtitle",
    "find-subtitles",
    "picture",
    "save-picture",
    "cut",
    "convert",
    "record",
    "cast",
    "list",
    "only-video",
    "full",
    "settings",
];

const USUAL: [&str; 11] =
    ["back", "play", "forward", "stop", "previous", "next", GAP, "volume", "list", "only-video", "full"];
/// The last ones to go when there is little room.
const NEEDED: [&str; 4] = ["play", GAP, "volume", "full"];

/// One line of the list in the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub shown: bool,
}

fn is_there(id: &str) -> bool {
    // (Not everywhere there is a recorder.)
    ALL.contains(&id) && (cfg!(any(windows, target_os = "linux")) || id != "record")
}

/// The chosen ones. `saved`: from the settings; empty: the usual ones.
pub fn chosen(saved: &[String]) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for id in saved {
        if id == LINE || (is_there(id) && !list.contains(id)) {
            list.push(id.clone());
        }
    }
    if saved.is_empty() {
        USUAL.map(String::from).into()
    } else {
        list
    }
}

/// For the settings: the chosen ones, and the hidden ones where they belong.
pub fn rows(chosen: &[String]) -> Vec<Row> {
    let mut rows: Vec<Row> = chosen.iter().map(|id| Row { id: id.clone(), shown: true }).collect();
    let mut place = 0;
    for id in ALL.into_iter().filter(|id| is_there(id)) {
        match rows.iter().position(|row| row.id == id) {
            Some(found) => place = found + 1,
            None => {
                rows.insert(place, Row { id: id.into(), shown: false });
                place += 1;
            }
        }
    }
    rows
}

/// What is saved: nothing for the usual ones, so that they can become others with a new version.
pub fn saved(rows: &[Row]) -> Vec<String> {
    let list: Vec<String> = rows.iter().filter(|row| row.shown).map(|row| row.id.clone()).collect();
    match list {
        list if list.is_empty() => vec![LINE.into()],
        list if list == USUAL => Vec::new(),
        list => list,
    }
}

fn width(id: &str) -> f32 {
    match id {
        LINE => 13.0,
        GAP => 8.0,
        "volume" => 210.0,
        _ => 40.0,
    }
}

/// Those that fit into this width (logical pixels); without lines at the ends, and never two of them in a row.
pub fn fitting(chosen: &[String], room: f32) -> Vec<String> {
    let mut list = chosen.to_vec();
    while list.iter().map(|id| width(id)).sum::<f32>() > room {
        let last = list.iter().rposition(|id| !NEEDED.contains(&id.as_str()));
        match last.or(list.len().checked_sub(1)) {
            Some(at) => drop(list.remove(at)),
            None => break,
        }
    }
    let mut out: Vec<String> = Vec::new();
    for id in list {
        if id != LINE || out.last().is_some_and(|last| last != LINE && last != GAP) {
            out.push(id);
        }
    }
    while out.last().is_some_and(|last| last == LINE) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn what_is_saved_comes_back() {
        assert_eq!(chosen(&[]), USUAL);
        assert_eq!(chosen(&list("play x - play - cut")), list("play - - cut"));
        let rows = rows(&chosen(&[]));
        assert_eq!(rows.iter().filter(|row| row.shown).count(), USUAL.len());
        assert_eq!(
            rows.len(),
            if cfg!(any(windows, target_os = "linux")) { ALL.len() } else { ALL.len() - 1 }
        );
        assert_eq!(saved(&rows), Vec::<String>::new());
        let none: Vec<Row> = rows.iter().map(|row| Row { shown: false, ..row.clone() }).collect();
        assert_eq!(saved(&none), [LINE]);
        assert_eq!(chosen(&saved(&none)), [LINE]);
    }

    #[test]
    fn hidden_ones_are_where_they_belong() {
        let ids: Vec<String> = rows(&list("full play")).into_iter().map(|row| row.id).collect();
        let at = |id: &str| ids.iter().position(|other| other == id).unwrap();
        assert!(
            at("full") < at("play") && at("forward") == at("play") + 1 && at("settings") == at("full") + 1,
            "{ids:?}"
        );
    }

    #[test]
    fn what_fits() {
        let usual = chosen(&[]);
        assert_eq!(fitting(&usual, 1000.0), usual);
        // The smallest window: play, volume and full screen stay.
        assert_eq!(fitting(&usual, 300.0), list("play gap volume full"));
        assert_eq!(fitting(&list("- play - - gap - full -"), 1000.0), list("play - gap full"));
        assert!(fitting(&usual, 0.0).is_empty());
    }
}
