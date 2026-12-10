//! Settings read once from prone-firing.ini. Missing keys keep this plugin's starting values.

use crate::prone;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cfg {
    pub enabled: bool,
    pub key: u16,
    pub pad: usize,
    pub weapons: bool,
    pub straight: bool,
    pub hold_fire: bool,
    pub way_up: usize,
}

impl Default for Cfg {
    fn default() -> Self {
        Self { enabled: true, key: 0x72, pad: 1, weapons: true, straight: true, hold_fire: true, way_up: 1 }
    }
}

pub const DEFAULT_TEXT: &str = "\
; Prone with firing. Read once, when the game starts. Close the game before changing this file.
;
; enabled: 1 runs the mod. 0 leaves the game's code alone.
enabled=1
;
; key: keyboard code, hexadecimal, written the same way as key_prone in the trainer.
; 72 is F3. The H key would be 48.
key=72
;
; pad: which controller buttons lie down.
; 0  off
; 1  Cross (A) together with the left stick. This is the trainer's starting choice.
; 2  Square (X) together with the left stick
; 3  left stick pressed twice
; 4  LB together with RB
; 5  DualSense mute button
; 6  DualSense PS button
pad=1
;
; weapons: 1 = aim and fire while lying down. 0 = lying down only.
weapons=1
;
; straight: 1 lies down from standing without crouching first. 0 crouches first.
; The public build starts on straight.
straight=1
;
; hold_fire: 1 hides aim and fire while lying down or getting up. They come back once that move has settled.
hold_fire=1
;
; way_up: 1 stands the way the game does now. 0 presses the stick forward first, then stands.
way_up=1
";

pub fn load(path: &Path) -> Cfg {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) => {
            let _ = path;
            crate::log!("settings: could not read the settings file ({e}); using the starting values");
            Cfg::default()
        }
    }
}

pub fn apply(c: &Cfg) {
    let key = format!("{:x}", c.key);
    let pad = c.pad.to_string();
    let weapons = if c.weapons { "1" } else { "0" };
    let hold = if c.hold_fire { "1" } else { "0" };
    let down = if c.straight { "0" } else { "1" };
    let up = c.way_up.to_string();
    prone::from_settings(&|k| match k {
        "key_prone" => Some(key.clone()),
        "pad_prone" => Some(pad.clone()),
        "prone_weapons" => Some(weapons.to_string()),
        "hold_fire" => Some(hold.to_string()),
        "prone_list" => Some("9".to_string()),
        "prone9_down" => Some(down.to_string()),
        "prone9_up" => Some(up.clone()),
        _ => None,
    });
}

pub fn parse(text: &str) -> Cfg {
    let map = pairs(text);
    let mut c = Cfg::default();
    if let Some(v) = map.get("enabled") {
        c.enabled = flag(v);
    }
    if let Some(v) = map.get("key").or_else(|| map.get("key_prone"))
        && let Some(k) = hex_key(v)
    {
        c.key = k;
    }
    if let Some(v) = map.get("pad").or_else(|| map.get("pad_prone"))
        && let Ok(n) = v.parse::<usize>()
        && n < 7
    {
        c.pad = n;
    }
    if let Some(v) = map.get("weapons").or_else(|| map.get("prone_weapons")) {
        c.weapons = flag(v);
    }
    if let Some(v) = map.get("hold_fire") {
        c.hold_fire = flag(v);
    }
    if map.get("prone_list").map(String::as_str) == Some("9") {
        if let Some(v) = map.get("prone9_down")
            && let Ok(n) = v.parse::<usize>()
        {
            c.straight = n == 0;
        }
        if let Some(v) = map.get("prone9_up")
            && let Ok(n) = v.parse::<usize>()
            && n < 2
        {
            c.way_up = n;
        }
    } else {
        if let Some(v) = map.get("straight").or_else(|| map.get("prone_straight")) {
            c.straight = flag(v);
        }
        if let Some(v) = map.get("way_up")
            && let Ok(n) = v.parse::<usize>()
            && n < 2
        {
            c.way_up = n;
        }
    }
    c
}

fn pairs(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        map.insert(k.trim().to_string(), v.trim().to_string());
    }
    map
}

fn flag(v: &str) -> bool {
    v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on")
}

fn hex_key(v: &str) -> Option<u16> {
    let v = v.trim().trim_start_matches("0x").trim_start_matches("0X");
    let k = u32::from_str_radix(v, 16).ok()?;
    (k < 0x100).then_some(k as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_uses_the_public_starting_values() {
        assert_eq!(parse(""), Cfg::default());
        assert_eq!(Cfg::default().key, 0x72);
        assert_eq!(Cfg::default().pad, 1);
        assert!(Cfg::default().weapons);
        assert!(Cfg::default().straight);
        assert!(Cfg::default().hold_fire);
        assert_eq!(Cfg::default().way_up, 1);
        assert!(Cfg::default().enabled);
    }

    #[test]
    fn the_written_file_parses_back_to_those_values() {
        assert_eq!(parse(DEFAULT_TEXT), Cfg::default());
    }

    #[test]
    fn trainer_names_are_accepted() {
        let c = parse("key_prone=48\npad_prone=5\nprone_weapons=1\nprone_list=9\nprone9_down=0\nprone9_up=1\nhold_fire=1\nprone_straight=0\n");
        assert_eq!(c.key, 0x48);
        assert_eq!(c.pad, 5);
        assert!(c.weapons);
        assert!(c.straight, "prone9_down=0 is straight; the prone_straight line is not the one lab 10 reads");
        assert_eq!(c.way_up, 1);
    }

    #[test]
    fn straight_without_the_lab_list_follows_the_straight_line() {
        assert!(!parse("straight=0").straight);
        assert!(parse("prone_straight=1").straight);
        assert!(!parse("prone_list=9\nprone9_down=1\nprone_straight=1").straight);
    }
}
