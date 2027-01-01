//! The buttons below the picture: which there are, which are shown in what order, and which of them fit. Their names and icons are in
//! ui/bar.slint. (As the toolbar of ExoImageViewer, src/toolbar.rs.)

/// A line between two groups; it may be there several times.
pub const LINE: &str = "-";
/// What comes after it lies at the right edge.
pub const GAP: &str = "gap";

/// In the order in which a hidden one is offered: behind the one before it.
pub const ALL: [&str; 31] = [
    "open",
    "address",
    "open-folder",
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
    "information",
    "only-video",
    "full",
    "settings",
    "menu-bar",
];

/// The buttons that play.
pub const CONTROLS: &[&str] =
    &["back", "play", "forward", "stop", "previous", "next", GAP, "volume", "list", "only-video", "full"];
/// The icon bar below the menu.
pub const ICON_BAR: &[&str] = &[
    "open",
    "address",
    "open-folder",
    LINE,
    "cut",
    "convert",
    "record",
    "cast",
    LINE,
    "find-subtitles",
    "sound",
    "picture",
    "save-picture",
    GAP,
    "information",
    "settings",
    "menu-bar",
];
/// The last ones to go when there is little room.
const NEEDED: [&str; 5] = ["play", GAP, "volume", MUTE, "full"];

/// How the slider and the buttons are arranged; the numbers are those of `layout` in ui/layouts.slint.
pub const LAYOUTS: [&str; 8] = ["", "line", "capsules", "centre", "island", "side", "simple", "floating"];
/// What plays: these lie in the middle, always in this order.
const TRANSPORT: [&str; 5] = ["previous", "back", "play", "forward", "next"];
/// Those that lie to the left of it.
const LEFT: [&str; 8] = ["volume", "sound", "next-audio", "stop", "slower", "faster", "shuffle", "repeat"];
/// The volume without its slider, where there is no room for it.
const MUTE: &str = "mute";
/// What goes from the middle, one after the other, when a window is narrow.
const FIRST_TO_GO: [&str; 4] = ["next", "previous", "forward", "back"];

/// The number of a layout; one that is not there (any more) is the usual one.
pub fn layout(name: &str) -> usize {
    LAYOUTS.iter().position(|one| *one == name).unwrap_or(0)
}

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

/// The chosen ones. `saved`: from the settings; empty: the usual ones, `CONTROLS` or `ICON_BAR`.
pub fn chosen(saved: &[String], usual: &[&str]) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for id in saved {
        if id == LINE || (is_there(id) && !list.contains(id)) {
            list.push(id.clone());
        }
    }
    if saved.is_empty() {
        usual.iter().map(|id| (*id).into()).collect()
    } else {
        list
    }
}

/// What is only there while the controls lie over the picture: the button that docks them (not in layouts that are as wide anyway), and the one for their look; before
/// "full", or at the end. (The owner, 2027-01-01.)
pub fn over_picture(mut chosen: Vec<String>, layout: usize, docked: bool) -> Vec<String> {
    let mut own = vec!["bar-look".to_string()];
    if can_dock(layout) {
        own.insert(0, if docked { "undock" } else { "dock" }.into());
    }
    let at = chosen.iter().position(|id| id == "full").unwrap_or(chosen.len());
    chosen.splice(at..at, own);
    chosen
}

pub fn can_dock(layout: usize) -> bool {
    matches!(LAYOUTS.get(layout), Some(&"" | &"centre"))
}

/// The names of buttons that do something else now: what leads out of full screen does not say "Full screen".
pub fn now_called(id: &str, full: bool, only_video: bool) -> &str {
    match id {
        "full" if full => "leave-full",
        "only-video" if only_video => "with-bars",
        _ => id,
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
pub fn saved(rows: &[Row], usual: &[&str]) -> Vec<String> {
    let list: Vec<String> = rows.iter().filter(|row| row.shown).map(|row| row.id.clone()).collect();
    match list {
        list if list.is_empty() => vec![LINE.into()],
        list if list == usual => Vec::new(),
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

fn all_of(list: &[String]) -> f32 {
    list.iter().map(|id| width(id)).sum()
}

/// Those that fit into this width (logical pixels); without lines at the ends, and never two of them in a row.
pub fn fitting(chosen: &[String], room: f32) -> Vec<String> {
    tidy(shrunk(chosen, |list| all_of(list) <= room))
}

/// The last ones go until it fits, the needed ones after all others.
fn shrunk(chosen: &[String], fits: impl Fn(&[String]) -> bool) -> Vec<String> {
    let mut list = chosen.to_vec();
    while !list.is_empty() && !fits(&list) {
        let last = list.iter().rposition(|id| !NEEDED.contains(&id.as_str()));
        match last.or(list.len().checked_sub(1)) {
            Some(at) => drop(list.remove(at)),
            None => break,
        }
    }
    list
}

/// Without lines at the ends, and never two of them in a row.
fn tidy(list: Vec<String>) -> Vec<String> {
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

/// The other layouts have a shorter slider for the volume.
fn slim(list: &[String]) -> f32 {
    all_of(list) - if list.iter().any(|id| id == "volume") { 34.0 } else { 0.0 }
}

/// As `fitting`, for the other layouts: where the volume has no room, its button alone stays.
fn slim_fitting(chosen: &[String], fits: impl Fn(&[String]) -> bool) -> Vec<String> {
    let has = |list: &[String], what: &str| list.iter().any(|id| id == what);
    let list = shrunk(chosen, &fits);
    // The slider is worth less than these.
    let needed = ["volume", "full", "back", "forward"];
    if !has(chosen, "volume") || needed.iter().all(|id| has(&list, id) == has(chosen, id)) {
        return list;
    }
    let short = |id: &String| if id == "volume" { MUTE.into() } else { id.clone() };
    shrunk(&chosen.iter().map(short).collect::<Vec<_>>(), &fits)
}

/// Where the buttons lie in one of the other layouts. More than one group at a side: each has a capsule or a row of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    pub left: Vec<Vec<String>>,
    pub middle: Vec<String>,
    pub right: Vec<Vec<String>>,
}

/// `room`: for the buttons alone, without the texts beside them.
pub fn arrange(layout: usize, chosen: &[String], room: f32) -> Places {
    let one = |list: Vec<String>| if list.is_empty() { Vec::new() } else { vec![list] };
    let pick = |ids: &[&str]| -> Vec<String> {
        ids.iter().filter(|id| chosen.iter().any(|other| other == *id)).map(|id| (*id).into()).collect()
    };
    let rest = |but: &[&str]| -> Vec<String> {
        let other = |id: &&String| *id != GAP && *id != LINE && !but.contains(&id.as_str());
        chosen.iter().filter(other).cloned().collect()
    };
    let fit = |list: &[String], room: f32| slim_fitting(list, |list| slim(list) <= room);
    let gone = |list: &[String], id: &str| {
        chosen.iter().any(|one| one == id)
            && !list.iter().any(|one| one == id || (id == "volume" && one == MUTE))
    };
    match LAYOUTS.get(layout).copied().unwrap_or_default() {
        "capsules" => {
            // (Each capsule has a border and stands apart from the next one.)
            let wide = |list: &[String]| {
                let (left, right) = halves(list);
                slim(list) + (capsules(&left).len() + capsules(&right).len()) as f32 * 21.0
            };
            let (left, right) = halves(&slim_fitting(chosen, |list| wide(list) <= room));
            Places { left: capsules(&left), middle: Vec::new(), right: capsules(&right) }
        }
        "centre" | "simple" => {
            let mut middle = pick(&TRANSPORT);
            let each = if LAYOUTS[layout] == "simple" { 58.0 } else { 44.0 };
            // (In the order of the user.)
            let left: Vec<String> = chosen.iter().filter(|id| LEFT.contains(&id.as_str())).cloned().collect();
            let right = rest(&[&TRANSPORT[..], &LEFT[..]].concat());
            loop {
                let side = ((room - middle.len() as f32 * each) / 2.0 - 14.0).max(0.0);
                let (left, right) = (fit(&left, side), fit(&right, side));
                let first = FIRST_TO_GO.iter().find_map(|id| middle.iter().position(|one| one == id));
                match first {
                    Some(at) if gone(&left, "volume") || gone(&right, "full") => drop(middle.remove(at)),
                    _ => return Places { left: one(left), middle, right: one(right) },
                }
            }
        }
        "island" => {
            let below = ["volume", "previous", "back", "play", "forward", "next", "stop", "full"];
            Places {
                left: Vec::new(),
                middle: fit(&pick(&below), room - 72.0),
                // (Beside it stands the name of the film.)
                right: one(fit(&rest(&below), room - 180.0)),
            }
        }
        // (The name of the film lies beside the others.)
        // As in Showtime: in the middle only what plays this film, full screen in the corner above.
        "floating" => Places {
            left: one(pick(&["full"])),
            middle: pick(&TRANSPORT[1..4]),
            right: one(fit(&rest(&["back", "play", "forward", "full"]), room - 170.0)),
        },
        "side" => {
            let mut middle = pick(&TRANSPORT);
            while middle.len() as f32 * 48.0 + 14.0 > room {
                let Some(at) = FIRST_TO_GO.iter().find_map(|id| middle.iter().position(|one| one == id))
                else {
                    break;
                };
                middle.remove(at);
            }
            let row = ((room / 40.0) as usize).max(1);
            let others = rest(&[&TRANSPORT[..], &["volume"]].concat());
            Places {
                left: one(pick(&["volume"])),
                middle,
                right: others.chunks(row).map(<[String]>::to_vec).collect(),
            }
        }
        _ => {
            let (left, right) = halves(&tidy(fit(chosen, room)));
            Places { left: one(left), middle: Vec::new(), right: one(right) }
        }
    }
}

/// Before and after the free space.
fn halves(list: &[String]) -> (Vec<String>, Vec<String>) {
    let at = list.iter().position(|id| id == GAP).unwrap_or(list.len());
    (list[..at].to_vec(), list[(at + 1).min(list.len())..].to_vec())
}

/// Neighbours that belong together: what plays, the volume, everything else. A line also begins a new one.
fn capsules(list: &[String]) -> Vec<Vec<String>> {
    let kind = |id: &str| match id {
        "volume" => 1,
        "stop" | "slower" | "faster" | "shuffle" | "repeat" => 0,
        _ if TRANSPORT.contains(&id) => 0,
        _ => 2,
    };
    let (mut all, mut before): (Vec<Vec<String>>, i32) = (Vec::new(), -1);
    for id in list {
        if id == LINE {
            before = -1;
            continue;
        }
        if kind(id) != before {
            all.push(Vec::new());
        }
        before = kind(id);
        if let Some(last) = all.last_mut() {
            last.push(id.clone());
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn what_is_only_there_over_the_picture() {
        let ids = |list: Vec<String>| list.join(" ");
        assert_eq!(
            ids(over_picture(list("play gap full list"), 0, false)),
            "play gap dock bar-look full list"
        );
        assert_eq!(ids(over_picture(list("play"), 3, true)), "play undock bar-look");
        assert_eq!(ids(over_picture(list("play full"), 7, false)), "play bar-look full");
        assert_eq!(
            (now_called("full", true, false), now_called("full", false, true)),
            ("leave-full", "full")
        );
        // None of them is ever saved.
        assert!(["dock", "undock", "bar-look", "leave-full", "with-bars"].iter().all(|id| !ALL.contains(id)));
    }

    #[test]
    fn what_is_saved_comes_back() {
        assert_eq!(chosen(&[], CONTROLS), CONTROLS);
        assert_eq!(chosen(&list("play x - play - cut"), CONTROLS), list("play - - cut"));
        let rows = rows(&chosen(&[], CONTROLS));
        assert_eq!(rows.iter().filter(|row| row.shown).count(), CONTROLS.len());
        assert_eq!(
            rows.len(),
            if cfg!(any(windows, target_os = "linux")) { ALL.len() } else { ALL.len() - 1 }
        );
        assert_eq!(saved(&rows, CONTROLS), Vec::<String>::new());
        let none: Vec<Row> = rows.iter().map(|row| Row { shown: false, ..row.clone() }).collect();
        assert_eq!(saved(&none, CONTROLS), [LINE]);
        assert_eq!(chosen(&saved(&none, CONTROLS), CONTROLS), [LINE]);
    }

    #[test]
    fn the_icon_bar_is_a_list_of_its_own() {
        let icons = chosen(&[], ICON_BAR);
        assert_eq!(saved(&rows(&icons), ICON_BAR), Vec::<String>::new());
        assert_ne!(saved(&rows(&icons), CONTROLS), Vec::<String>::new());
        assert!(ICON_BAR.iter().chain(CONTROLS).all(|id| *id == LINE || ALL.contains(id)));
        let places = arrange(1, &icons, 1000.0);
        assert_eq!(places.right[0], list("information settings menu-bar"));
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
        let usual = chosen(&[], CONTROLS);
        assert_eq!(fitting(&usual, 1000.0), usual);
        // The smallest window: play, volume and full screen stay.
        assert_eq!(fitting(&usual, 300.0), list("play gap volume full"));
        assert_eq!(fitting(&list("- play - - gap - full -"), 1000.0), list("play - gap full"));
        assert!(fitting(&usual, 0.0).is_empty());
    }

    fn told(places: &Places) -> String {
        let side = |groups: &[Vec<String>]| {
            groups.iter().map(|group| group.join(" ")).collect::<Vec<_>>().join(" | ")
        };
        format!("{} < {} > {}", side(&places.left), places.middle.join(" "), side(&places.right))
    }

    #[test]
    fn the_layouts() {
        assert_eq!((layout("island"), layout(""), layout("gone")), (4, 0, 0));
        let usual = chosen(&[], CONTROLS);
        let place = |name: &str, room: f32| told(&arrange(layout(name), &usual, room));
        assert_eq!(
            place("line", 1000.0),
            "back play forward stop previous next <  > volume list only-video full"
        );
        assert_eq!(
            place("capsules", 1000.0),
            "back play forward stop previous next <  > volume | list only-video full"
        );
        assert_eq!(
            place("centre", 1000.0),
            "stop volume < previous back play forward next > list only-video full"
        );
        assert_eq!(place("simple", 1000.0), place("centre", 1000.0));
        assert_eq!(
            place("island", 1000.0),
            " < volume previous back play forward next stop full > list only-video"
        );
        assert_eq!(
            place("side", 300.0),
            "volume < previous back play forward next > stop list only-video full"
        );
        assert_eq!(
            place("floating", 1000.0),
            "full < back play forward > stop previous next volume list only-video"
        );
        // The smallest window: "play" is always there.
        for name in LAYOUTS {
            assert!(place(name, 330.0).contains("play"), "{name}: {}", place(name, 330.0));
        }
        // A narrow one: volume and full screen go last, the volume without its slider before that.
        assert_eq!(place("line", 354.0), "back play forward <  > volume full");
        assert_eq!(place("capsules", 334.0), "back play forward stop previous <  > mute full");
        assert_eq!(place("centre", 296.0), "mute < previous back play forward > full");
        assert_eq!(place("simple", 1000.0 / 2.0), "stop mute < previous back play forward next > list full");
        assert_eq!(place("side", 209.0), "volume < previous back play forward > stop list only-video full");
    }

    /// Whatever is switched on is there, whatever is off is not, and nothing is there twice.
    #[test]
    fn every_layout_shows_what_was_chosen() {
        let all: Vec<String> = ALL.map(String::from).into();
        let some = list("cast - play gap settings shuffle");
        for name in &LAYOUTS[1..] {
            for chosen in [&all, &some] {
                let places = arrange(layout(name), chosen, 1.0e5);
                let mut there: Vec<String> =
                    [places.left.concat(), places.middle, places.right.concat()].concat();
                let mut wanted: Vec<String> = chosen.clone();
                wanted.retain(|id| id != GAP && id != LINE);
                there.retain(|id| id != LINE);
                there.sort();
                wanted.sort();
                assert_eq!(there, wanted, "{name}");
            }
        }
        // Everything in the side panel: rows that are not too wide.
        assert!(arrange(5, &all, 300.0).right.iter().all(|row| row.len() <= 7));
        assert_eq!(
            told(&arrange(2, &list("play - back cut volume gap"), 1.0e5)),
            "play | back | cut | volume <  > "
        );
    }
}
