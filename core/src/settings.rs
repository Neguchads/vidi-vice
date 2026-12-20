// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

use crate::locate::Game;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static LOADED: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<String> = Mutex::new(String::new());

fn take_player_flags(flags: [&AtomicBool; 4]) -> [bool; 4] {
    flags.map(|flag| flag.swap(false, Ordering::Relaxed))
}

fn saved_bool(value: Option<&str>, default: bool) -> bool {
    match value {
        Some("0") => false,
        Some("1") => true,
        _ => default,
    }
}

fn saved_snow(value: Option<&str>, legacy_value: Option<&str>) -> bool {
    saved_bool(value.or(legacy_value), false)
}

fn saved_spawn_limit(value: Option<&str>) -> u32 {
    value
        .and_then(|text| text.parse::<u32>().ok())
        .unwrap_or(20)
        .clamp(2, 50)
}

fn saved_panel_opacity(value: Option<&str>) -> usize {
    value
        .and_then(|text| text.parse::<usize>().ok())
        .filter(|&opacity| (65..=100).contains(&opacity) && (opacity - 65) % 5 == 0)
        .unwrap_or(85)
}

fn saved_menu_font(value: Option<&str>) -> usize {
    value
        .and_then(|text| text.parse::<usize>().ok())
        .filter(|&font| font < 4)
        .unwrap_or(0)
}

fn current() -> String {
    let b = |f: &AtomicBool| u8::from(f.load(Ordering::Relaxed));
    format!(
        "toggles={:x}\npeople={}\ntraffic={}\ngod={}\nammo={}\nstamina={}\nnever_wanted={}\nmenu_corner={}\nfly_speed={}\nguards={}\nbody_physics={}\nbody_physics2={}\nkey_open={:x}\nkey_act={:x}\nvignette={}\nlang={}\nlang_chosen=1\nkey_fp={:x}\npad_first_person={:x}\nfocus_slow={}\nspawn_inside={}\nremove_tracker_on_spawn={}\nreplace_previous={}\nspawn_limit={}\nweather_fix={}\nweather_let_go={}\nweather_timed_fix={}\nkeep_weather={}\nfreecam_fov={}\n",
        crate::toggles::bits(),
        crate::toggles::LEVEL[0].load(Ordering::Relaxed),
        crate::toggles::LEVEL[1].load(Ordering::Relaxed),
        b(&crate::player::GOD),
        b(&crate::player::AMMO),
        b(&crate::player::STAMINA),
        b(&crate::wanted::NEVER),
        crate::menu::CORNER.load(Ordering::Relaxed),
        crate::toggles::FLY_SPEED.load(Ordering::Relaxed),
        crate::people::GUARD_COUNT.load(Ordering::Relaxed),
        crate::jiggle::LEVEL[0].load(Ordering::Relaxed),
        crate::jiggle::LEVEL[1].load(Ordering::Relaxed),
        crate::menu::KEY_OPEN.load(Ordering::Relaxed),
        crate::menu::KEY_ACT.load(Ordering::Relaxed),
        crate::toggles::VIGNETTE.load(Ordering::Relaxed),
        crate::lang::code(),
        crate::hotkey::KEY_FP.load(Ordering::Relaxed),
        crate::hotkey::PAD_FP.load(Ordering::Relaxed),
        crate::toggles::FOCUS_SLOW.load(Ordering::Relaxed),
        u8::from(crate::spawn::SPAWN_INSIDE.load(Ordering::Relaxed)),
        u8::from(crate::spawn::REMOVE_TRACKER_ON_SPAWN.load(Ordering::Relaxed)),
        u8::from(crate::spawn::REPLACE_PREVIOUS.load(Ordering::Relaxed)),
        crate::spawn::spawn_limit(),
        u8::from(crate::weatherfix::enabled()),
        u8::from(crate::weatherfix::let_go_enabled()),
        u8::from(crate::weatherfix::timed_fix_enabled()),
        u8::from(crate::keep_weather::enabled()),
        crate::toggles::cam_fov(),
    ) + &format!("weather_season={}\n", crate::weatherfix::season_pick())
        + &format!("snow2={}\n", u8::from(crate::holiday::animated()))
        + &format!(
            "menu_opacity={}\nmenu_font={}\n",
            crate::menu::PANEL_OPACITY.load(Ordering::Relaxed),
            crate::menu::MENU_FONT.load(Ordering::Relaxed)
        )
        + &format!("theme={}\n", crate::theme::active_id())
        + &format!("popups={}\n", u8::from(crate::menu::popups()))
        + &reputation()
        + &crate::positions::to_settings()
        + &crate::people::saved_to_settings()
        + &crate::prone::to_settings()
        + &crate::input::to_settings()
        + &crate::gaps::to_settings()
        + &crate::superjump::to_settings()
        + &crate::menu::favorites_settings()
        + &crate::menu::search_history_settings()
        + &crate::car::vehicle_jump_settings()
        + &crate::hotkey::action_settings()
        + &crate::newtags::to_settings()
}

fn reputation() -> String {
    use crate::character::{BOND, ORIG, TEMPER};
    let orig = ORIG
        .lock()
        .unwrap()
        .map(|o| o.map_or("-".to_string(), |(v, c)| format!("{v},{c}")));
    format!(
        "bond={}
bond_orig={}
temper={},{}
temper_orig={};{}
",
        BOND.load(Ordering::Relaxed),
        crate::character::BOND_ORIG
            .lock()
            .unwrap()
            .map_or("-".to_string(), |v| v.to_string()),
        TEMPER[0].load(Ordering::Relaxed),
        TEMPER[1].load(Ordering::Relaxed),
        orig[0],
        orig[1]
    )
}

pub fn save() {
    if !LOADED.load(Ordering::Relaxed) {
        return;
    }
    let now = current();
    let mut last = LAST.lock().unwrap();
    if *last != now
        && let Some(p) = crate::log::beside("settings.txt")
    {
        if std::fs::write(&p, &now).is_err() {
            crate::log!("settings: could not write {}", p.display());
        }
        *last = now;
    }
}

pub fn load(g: &Game) {
    let text = crate::log::beside("settings.txt")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
            .map(str::trim)
    };
    let on = |k: &str| get(k) == Some("1");
    crate::menu::load_theme_selection(get("theme"));
    crate::menu::PANEL_OPACITY.store(saved_panel_opacity(get("menu_opacity")), Ordering::Relaxed);
    crate::menu::MENU_FONT.store(saved_menu_font(get("menu_font")), Ordering::Relaxed);
    if let Err(error) = crate::vehicle_build_store::load() {
        crate::log!("vehicle-builds: {error}");
    }
    crate::weatherfix::set_enabled(on("weather_fix"));
    crate::weatherfix::set_let_go_enabled(saved_bool(get("weather_let_go"), true));
    crate::weatherfix::set_timed_fix_enabled(saved_bool(get("weather_timed_fix"), true));
    crate::keep_weather::set_enabled(saved_bool(get("keep_weather"), false));
    crate::weatherfix::set_season_pick(
        get("weather_season")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0),
    );
    let snow = saved_snow(get("snow2"), get("snow"));
    if crate::holiday::animated() != snow {
        crate::holiday::toggle_animation();
    }
    crate::toggles::set_cam_fov(
        get("freecam_fov")
            .and_then(|v| v.parse().ok())
            .unwrap_or(60),
    );
    crate::spawn::SPAWN_INSIDE.store(saved_bool(get("spawn_inside"), true), Ordering::Relaxed);
    crate::spawn::REMOVE_TRACKER_ON_SPAWN.store(
        saved_bool(get("remove_tracker_on_spawn"), true),
        Ordering::Relaxed,
    );
    crate::spawn::REPLACE_PREVIOUS
        .store(saved_bool(get("replace_previous"), true), Ordering::Relaxed);
    crate::spawn::SPAWN_LIMIT.store(saved_spawn_limit(get("spawn_limit")), Ordering::Relaxed);
    let bits = get("toggles")
        .and_then(|v| u64::from_str_radix(v, 16).ok())
        .unwrap_or(0);
    let old_bond = bits >> crate::toggles::BOND & 1 == 1;
    crate::toggles::set_bits(bits & !(1 << crate::toggles::BOND));
    crate::toggles::set_vignette(
        get("vignette")
            .and_then(|v| v.parse().ok())
            .unwrap_or(usize::from(bits >> crate::toggles::VIGNETTE_BIT & 1 == 1)),
    );
    crate::toggles::set_focus_slow(get("focus_slow").and_then(|v| v.parse().ok()).unwrap_or(0));
    if let Some(k) = get("guards").and_then(|v| v.parse::<usize>().ok()) {
        crate::people::GUARD_COUNT.store(k % crate::people::GUARD_SIZES.len(), Ordering::Relaxed);
    }
    {
        use crate::character::{BOND, ORIG, TEMPER};
        let n = |v: &str| v.parse::<usize>().ok().filter(|&k| k <= 4).unwrap_or(0);
        BOND.store(
            if old_bond {
                4
            } else {
                get("bond").map_or(0, n)
            },
            Ordering::Relaxed,
        );
        *crate::character::BOND_ORIG.lock().unwrap() =
            get("bond_orig").and_then(|v| v.parse().ok());
        for (c, v) in get("temper").unwrap_or("").split(',').take(2).enumerate() {
            TEMPER[c].store(n(v), Ordering::Relaxed);
        }
        for (c, v) in get("temper_orig")
            .unwrap_or("")
            .split(';')
            .take(2)
            .enumerate()
        {
            ORIG.lock().unwrap()[c] = v
                .split_once(',')
                .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        }
    }
    for (k, key) in ["people", "traffic"].iter().enumerate() {
        crate::toggles::set_level(k, get(key).and_then(|v| v.parse().ok()).unwrap_or(0));
    }
    crate::toggles::FLY_SPEED.store(
        get("fly_speed")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(2)
            % crate::toggles::FLY.len() as u32,
        Ordering::Relaxed,
    );
    for (p, key) in ["body_physics", "body_physics2"].into_iter().enumerate() {
        crate::jiggle::set(
            g,
            p,
            get(key)
                .and_then(|v| v.parse::<usize>().ok())
                .filter(|&k| k < crate::jiggle::NAMES.len())
                .unwrap_or(2),
        );
    }
    crate::positions::from_settings(&|k| get(k).map(str::to_string));
    crate::people::saved_from_settings(&|k| get(k).map(str::to_string));
    crate::prone::from_settings(&|k| get(k).map(str::to_string));
    crate::input::from_settings(get("menu_input").and_then(|v| v.parse().ok()));
    crate::gaps::from_settings(&|k| get(k).map(str::to_string));
    crate::superjump::from_settings(&|k| get(k).map(str::to_string));
    crate::menu::load_favorites(get("favorites"));
    crate::menu::load_favorite_names(get("favorite_names"));
    crate::menu::load_search_history(get("search_history"));
    let fkey = |k: &str| {
        get(k)
            .and_then(|v| u16::from_str_radix(v, 16).ok())
            .filter(|v| (0x70..=0x7b).contains(v))
    };
    if let (Some(o), Some(a)) = (fkey("key_open"), fkey("key_act"))
        && o != a
    {
        crate::menu::KEY_OPEN.store(o, Ordering::Relaxed);
        crate::menu::KEY_ACT.store(a, Ordering::Relaxed);
    }
    let saved =
        get("lang").filter(|c| get("lang_chosen") == Some("1") || !c.eq_ignore_ascii_case("en"));
    let detected = saved.is_none();
    crate::lang::set_code(saved.unwrap_or_else(|| crate::lang::detect()));
    if let Some(k) = get("key_fp")
        .and_then(|v| u16::from_str_radix(v, 16).ok())
        .filter(|&v| v < 0xff)
    {
        crate::hotkey::KEY_FP.store(k, Ordering::Relaxed);
    }
    crate::car::load_vehicle_jump_settings(get("vehicle_jump_height"), get("vehicle_jump_key"));
    crate::newtags::from_settings(get("new_tags"), get("new_seen"));
    if let Some(p) = get("pad_first_person")
        .and_then(|v| u32::from_str_radix(v, 16).ok())
        .filter(|p| crate::hotkey::PAD_CHOICES.iter().any(|c| c.0 == *p))
    {
        crate::hotkey::PAD_FP.store(p, Ordering::Relaxed);
    }
    crate::hotkey::load_action_settings(
        get("hotkey_waypoint"),
        get("hotkey_undo_teleport"),
        get("hotkey_autodrive_waypoint"),
        get("hotkey_pad_waypoint"),
        get("hotkey_pad_undo_teleport"),
        get("hotkey_pad_autodrive_waypoint"),
        get("hotkey_pad_vehicle_jump"),
    );
    crate::hotkey::load_row_bindings(text.lines().filter_map(|line| {
        let (_, value) = line.split_once('=')?;
        line.starts_with("row_keybind.")
            .then(|| value.trim().to_string())
    }));
    crate::menu::CORNER.store(
        get("menu_corner")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
            % 4,
        Ordering::Relaxed,
    );
    crate::menu::NO_POPUPS.store(get("popups") == Some("0"), Ordering::Relaxed);
    let saved_player_flags = [on("god"), on("ammo"), on("stamina")];
    crate::player::GOD.store(saved_player_flags[0], Ordering::Relaxed);
    crate::player::AMMO.store(saved_player_flags[1], Ordering::Relaxed);
    crate::player::STAMINA.store(saved_player_flags[2], Ordering::Relaxed);
    let ped = crate::game::player_ped(g).ok();
    if let Some(ped) = ped {
        for (active, set) in saved_player_flags.into_iter().zip([
            crate::player::set_god as fn(&Game, u64, bool),
            crate::player::set_ammo,
            crate::player::set_stamina,
        ]) {
            if active {
                set(g, ped, true);
            }
        }
    }
    if on("never_wanted") {
        if let Some(ped) = ped {
            crate::wanted::set_never(g, ped, true);
        } else {
            crate::wanted::defer_never(g);
        }
    }
    *LAST.lock().unwrap() = if detected { String::new() } else { current() };
    LOADED.store(true, Ordering::Relaxed);
    crate::log!(
        "settings: restored ({} toggles on)",
        crate::toggles::bits().count_ones()
    );
}

pub fn reset_all(g: &Game) -> String {
    use crate::{car, character, esp, outfit, people, player, toggles, wanted};
    toggles::set_bits(0);
    crate::superjump::reset();
    for k in 0..2 {
        toggles::set_level(k, 0);
    }
    toggles::set_vignette(0);
    toggles::set_focus_slow(0);
    toggles::FLY_SPEED.store(2, Ordering::Relaxed);
    toggles::set_cam_fov(60);
    if toggles::WEATHER.swap(0, Ordering::Relaxed) != 0 {
        toggles::set_weather(0);
    }
    let player_flags = take_player_flags([
        &player::GOD,
        &player::AMMO,
        &player::STAMINA,
        &wanted::NEVER,
    ]);
    let ped = crate::game::player_ped(g).ok();
    if let Some(ped) = ped {
        for (active, set) in player_flags[..3].iter().copied().zip([
            player::set_god as fn(&Game, u64, bool),
            player::set_ammo,
            player::set_stamina,
        ]) {
            if active {
                set(g, ped, false);
            }
        }
        if player_flags[3] {
            wanted::set_never(g, ped, false);
        }
    } else if player_flags[3] {
        wanted::reset_never(g);
    }
    character::pick_bond(0);
    character::pick_temper_for(0, 0);
    character::pick_temper_for(1, 0);
    if people::has_guards() {
        people::dismiss(g);
    }
    if outfit::guards_bare() {
        outfit::toggle_guards(g);
    }
    if outfit::active() {
        outfit::toggle(g);
    }
    if car::AUTOPILOT.load(Ordering::Relaxed) {
        car::autopilot(g);
    }
    if car::HAZARDS.load(Ordering::Relaxed) {
        car::hazards();
    }
    people::reset_picks();
    crate::jiggle::set(g, 0, 2);
    crate::jiggle::set(g, 1, 2);
    crate::body::reset();
    crate::prone::reset();
    crate::input::reset();
    crate::gaps::reset(g);
    crate::spawn::SPAWN_INSIDE.store(true, Ordering::Relaxed);
    crate::spawn::REMOVE_TRACKER_ON_SPAWN.store(true, Ordering::Relaxed);
    crate::spawn::REPLACE_PREVIOUS.store(true, Ordering::Relaxed);
    crate::spawn::SPAWN_LIMIT.store(20, Ordering::Relaxed);
    crate::car::reset_vehicle_jump_settings();
    crate::weatherfix::set_enabled(false);
    crate::keep_weather::set_enabled(false);
    crate::weatherfix::set_let_go_enabled(true);
    crate::weatherfix::set_timed_fix_enabled(true);
    crate::weatherfix::set_season_pick(0);
    crate::theme::reset();
    crate::menu::PANEL_OPACITY.store(85, Ordering::Relaxed);
    crate::menu::MENU_FONT.store(0, Ordering::Relaxed);
    crate::menu::reload_themes();
    if crate::holiday::animated() {
        crate::holiday::toggle_animation();
    }
    crate::hotkey::reset_action_keys();
    crate::newtags::reset();
    esp::MODE.store(0, Ordering::Relaxed);
    esp::RANGE.store(1, Ordering::Relaxed);
    save();
    crate::log!("settings: everything reset");
    "Everything reset to the game's defaults".into()
}

#[cfg(test)]
mod tests {
    use super::{
        current, saved_bool, saved_menu_font, saved_panel_opacity, saved_snow, saved_spawn_limit,
        take_player_flags,
    };
    use std::sync::atomic::AtomicBool;

    #[test]
    fn reset_takes_every_saved_player_flag_even_without_a_player() {
        let flags = [
            AtomicBool::new(true),
            AtomicBool::new(false),
            AtomicBool::new(true),
            AtomicBool::new(true),
        ];
        let refs = [&flags[0], &flags[1], &flags[2], &flags[3]];
        assert_eq!(take_player_flags(refs), [true, false, true, true]);
        assert!(
            flags
                .iter()
                .all(|flag| !flag.load(std::sync::atomic::Ordering::Relaxed))
        );
        assert_eq!(take_player_flags(refs), [false; 4]);
    }

    #[test]
    fn saved_spawn_preferences_default_on_and_reject_invalid_values() {
        assert!(saved_bool(None, true));
        assert!(saved_bool(Some("1"), false));
        assert!(!saved_bool(Some("0"), true));
        assert!(saved_bool(Some("invalid"), true));
        assert!(!saved_bool(Some("invalid"), false));
    }

    #[test]
    fn saved_snow_defaults_off_and_accepts_the_legacy_key() {
        assert!(!saved_snow(None, None));
        assert!(saved_snow(Some("1"), Some("0")));
        assert!(!saved_snow(Some("0"), Some("1")));
        assert!(saved_snow(None, Some("1")));
        assert!(!saved_snow(None, Some("invalid")));
    }

    #[test]
    fn saved_spawn_limit_defaults_and_clamps_to_upstream_bounds() {
        assert_eq!(saved_spawn_limit(None), 20);
        assert_eq!(saved_spawn_limit(Some("invalid")), 20);
        assert_eq!(saved_spawn_limit(Some("1")), 2);
        assert_eq!(saved_spawn_limit(Some("20")), 20);
        assert_eq!(saved_spawn_limit(Some("51")), 50);
    }

    #[test]
    fn saved_menu_appearance_values_default_and_reject_out_of_range_values() {
        assert_eq!(saved_panel_opacity(None), 85);
        assert_eq!(saved_panel_opacity(Some("65")), 65);
        assert_eq!(saved_panel_opacity(Some("100")), 100);
        assert_eq!(saved_panel_opacity(Some("66")), 85);
        assert_eq!(saved_panel_opacity(Some("120")), 85);
        assert_eq!(saved_menu_font(None), 0);
        assert_eq!(saved_menu_font(Some("3")), 3);
        assert_eq!(saved_menu_font(Some("4")), 0);
        assert_eq!(saved_menu_font(Some("invalid")), 0);
    }

    #[test]
    fn current_settings_serializes_spawn_preferences_and_limit() {
        let text = current();
        assert!(text.lines().any(|line| line.starts_with("spawn_inside=")));
        assert!(
            text.lines()
                .any(|line| line.starts_with("remove_tracker_on_spawn="))
        );
        assert!(
            text.lines()
                .any(|line| line.starts_with("replace_previous="))
        );
        assert!(text.lines().any(|line| line.starts_with("spawn_limit=")));
        assert!(text.contains("weather_fix=0\n"));
        assert!(text.contains("weather_let_go=1\n"));
        assert!(text.contains("weather_timed_fix=1\n"));
        assert!(text.contains("keep_weather=0\n"));
        assert!(text.contains("weather_season=0\n"));
        assert!(text.lines().any(|line| line.starts_with("snow2=")));
        assert!(text.lines().any(|line| line.starts_with("theme=")));
        assert!(text.lines().any(|line| line.starts_with("menu_opacity=")));
        assert!(text.lines().any(|line| line.starts_with("menu_font=")));
        assert!(
            text.lines()
                .any(|line| line.starts_with("hotkey_waypoint="))
        );
        assert!(
            text.lines()
                .any(|line| line.starts_with("hotkey_undo_teleport="))
        );
        assert!(
            text.lines()
                .any(|line| line.starts_with("hotkey_autodrive_waypoint="))
        );
        assert!(text.lines().any(|line| line.starts_with("new_tags=")));
        assert!(text.lines().any(|line| line.starts_with("new_seen=")));
    }
}
