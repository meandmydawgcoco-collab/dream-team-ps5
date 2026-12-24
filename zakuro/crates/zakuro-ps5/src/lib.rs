//! the PS5 app's Rust half for Mario & Luigi: Dream Team. entry.c calls zakuro_ps5_main, which runs the core's PS5
//! runner w/ the desktop app's Dream Team features added: the smart layout (screens follow the game, giant battles as
//! one wide picture), its controller menu (cheats, display, test spots, save states) and the PS5 app's own settings.
//! The touchpad's click opens and closes the menu, clicking the right stick shows both screens.

#[path = "../../zakuro/src/smart_layout.rs"]
#[allow(dead_code)]
mod smart_layout;
#[path = "../../zakuro/src/pad_panel.rs"]
#[allow(dead_code)]
mod pad_panel;
mod menu;
mod settings;

/// the controller menu's buttons for pad_panel.rs (the desktop app's are gilrs')
#[allow(dead_code)]
mod pad_button {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Button {
        South,
        East,
        West,
        Start,
        DPadUp,
        DPadDown,
        DPadLeft,
        DPadRight,
        LeftTrigger,
        RightTrigger,
    }
}

use std::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use zakuro_core::ps5::{app, button, set_app, Effects, Extras, APP_ROWS};
use zakuro_core::services::hid::{InputState, PadState};
use zakuro_core::System;
use zakuro_gpu::{Overlay, ScreenLayout, ScreenOrientation};

use pad_panel::Row;

/// the game, its update, its PS5 file and the data folder, from entry.c's main
///
/// # Safety
/// game and data_dir are C strings, update and code C strings or null
#[no_mangle]
pub unsafe extern "C" fn zakuro_ps5_main(game: *const c_char, update: *const c_char, code: *const c_char, data_dir: *const c_char) -> c_int {
    let mut extras = DreamTeam::default();
    // test builds only (built w/ ZAKURO_TEST_AUTOPLAY): w/ a folder called test-data in the data folder, that's the
    // data folder instead, so a playtest has its own saves, states and settings and never opens the player's
    let test_dir = option_env!("ZAKURO_TEST_AUTOPLAY").and_then(|_| {
        let dir = Path::new(unsafe { std::ffi::CStr::from_ptr(data_dir) }.to_str().ok()?).join("test-data");
        dir.is_dir().then(|| std::ffi::CString::new(dir.to_str()?).ok()).flatten()
    });
    let data_dir = test_dir.as_ref().map_or(data_dir, |dir| dir.as_ptr());
    unsafe { zakuro_core::ps5::main_with(game, update, code, data_dir, &mut extras) }
}

/// the screens w/ the smart layout off, as the desktop app names them
const LAYOUTS: [(ScreenLayout, &str); 5] = [
    (ScreenLayout::Stacked, "Top over bottom"),
    (ScreenLayout::SideBySide, "Side by side"),
    (ScreenLayout::TopOnly, "Top only"),
    (ScreenLayout::BottomOnly, "Bottom only"),
    (ScreenLayout::LargeTop, "Large top"),
];
/// the top screen's shape: its width at 240 high
const SHAPES: [(f32, &str); 3] = [(400.0, "Console"), (240.0 * 16.0 / 9.0, "16:9"), (560.0, "21:9")];
const SPEEDS: [u32; 3] = [1, 2, 4];

/// the Display tab's settings, kept in <data>/dream-team-ps5.txt, the desktop app's per-game ones
#[derive(Debug, Clone, Copy)]
struct Display {
    smart: bool,
    layout: u8,
    shape: u8,
    wide_3d: bool,
}

impl Default for Display {
    fn default() -> Self {
        Display { smart: true, layout: 0, shape: 1, wide_3d: true }
    }
}

impl Display {
    fn file(data_dir: &Path) -> PathBuf {
        data_dir.join("dream-team-ps5.txt")
    }

    fn load(data_dir: &Path) -> Display {
        let text = std::fs::read_to_string(Display::file(data_dir)).unwrap_or_default();
        let get = |key: &str| text.lines().filter_map(|line| line.split_once('=')).find(|(name, _)| name.trim() == key).and_then(|(_, value)| value.trim().parse::<u8>().ok());
        let default = Display::default();
        Display {
            smart: get("smart_layout").map_or(default.smart, |value| value != 0),
            layout: get("layout").unwrap_or(default.layout).min(LAYOUTS.len() as u8 - 1),
            shape: get("top_shape").unwrap_or(default.shape).min(SHAPES.len() as u8 - 1),
            wide_3d: get("widescreen_3d").map_or(default.wide_3d, |value| value != 0),
        }
    }

    fn save(&self, data_dir: &Path) {
        let text = format!(
            "smart_layout = {}\nlayout = {}\ntop_shape = {}\nwidescreen_3d = {}\n",
            u8::from(self.smart),
            self.layout,
            self.shape,
            u8::from(self.wide_3d)
        );
        if let Err(error) = std::fs::write(Display::file(data_dir), text) {
            log::warn!("the display settings weren't saved: {error}");
        }
    }

    fn width(&self) -> f32 {
        SHAPES[usize::from(self.shape)].0
    }
}

#[derive(Default)]
struct DreamTeam {
    /// for the log (test builds): when the last 600 frames began, the last frame, the longest one and the slow ones
    timing: Option<(Instant, Instant, f32, u32)>,
    menu: menu::Menu,
    data_dir: Option<PathBuf>,
    program_id: u64,
    display: Display,
    smart: smart_layout::Smart,
    /// the screens' arrangement to send the presenter, when it changed
    view: Option<(ScreenLayout, ScreenOrientation, f32)>,
    /// the plain layout to be put on screen again (a setting changed, or the smart layout went off)
    refresh: bool,
    /// both screens side by side (the right stick's click), the bottom one hidden
    inset: bool,
    bottom_off: bool,
    speed: u32,
    fast_text: bool,
    talking: bool,
    context: pad_panel::Context,
    frame: u64,
    held: u32,
    /// the save state slot the Save here row saves to
    slot: u8,
    fps_count: u32,
    fps_since: Option<Instant>,
    /// for playtesting w/o Remote Play (test builds only), in the data folder: a file called shots saves both screens
    /// as PNGs to shot-pictures every 5 seconds; a file called press is read, deleted and its lines pressed
    /// (`<frames from now> <frames held> <buttons a+b|touch x y|stick x y>`, `repeat <every> <times>`); a file
    /// called tour visits every test spot in turn from the field, each from the same saved moment
    shots: Option<PathBuf>,
    shot_count: u64,
    press_dir: Option<PathBuf>,
    press_steps: Vec<PressStep>,
    press_checked: u64,
    press_last: (String, u64),
    tour: bool,
    /// the tour's next step: 0 saves the moment it starts from, then each spot loads it and jumps
    tour_step: usize,
    tour_at: u64,
}

type PressStep = (u64, u64, PadState, Option<(u16, u16)>, (f32, f32));

/// how many shots are kept, the newest
const SHOTS_KEPT: u64 = 400;
/// frames on each test spot in the tour
const TOUR_STAY: u64 = 1500;

/// a press file's lines as steps from frame start on; a line that can't be read is left out, and said in the log
fn press_steps(text: &str, start: u64) -> Vec<PressStep> {
    let mut steps: Vec<PressStep> = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        let step = || -> Option<Vec<PressStep>> {
            if words.first() == Some(&"repeat") {
                let (every, times): (u64, u64) = (words.get(1)?.parse().ok()?, words.get(2)?.parse().ok()?);
                let last = *steps.last()?;
                return Some((1..=times.min(10_000)).map(|n| (last.0 + every * n, last.1, last.2, last.3, last.4)).collect());
            }
            let (at, held): (u64, u64) = (words.first()?.parse().ok()?, words.get(1)?.parse().ok()?);
            let mut step: PressStep = (start + at, held, PadState::empty(), None, (0.0, 0.0));
            match *words.get(2)? {
                "touch" => step.3 = Some((words.get(3)?.parse().ok()?, words.get(4)?.parse().ok()?)),
                "stick" => step.4 = (words.get(3)?.parse().ok()?, words.get(4)?.parse().ok()?),
                buttons => {
                    for button in buttons.split('+') {
                        step.2 |= PadState::from_name(&button.to_uppercase())?;
                    }
                }
            }
            Some(vec![step])
        };
        match step() {
            Some(more) => steps.extend(more),
            None if words.is_empty() => {}
            None => log::warn!("test: press line not understood: {line}"),
        }
    }
    steps
}

impl Extras for DreamTeam {
    fn start(&mut self, system: &mut System, data_dir: &Path) {
        self.program_id = system.title.as_ref().map_or(0, |title| title.program_id());
        self.data_dir = Some(data_dir.to_path_buf());
        self.display = Display::load(data_dir);
        self.speed = 1;
        self.slot = 1;
        self.refresh = true;
        pad_panel::add_known(system);
        if option_env!("ZAKURO_TEST_AUTOPLAY").is_some() {
            if data_dir.join("shots").is_file() {
                let dir = data_dir.join("shot-pictures");
                let _ = std::fs::create_dir_all(&dir);
                log::info!("test: shots on, both screens saved to {} every 5 seconds", dir.display());
                self.shots = Some(dir);
            }
            self.press_dir = Some(data_dir.to_owned());
            self.tour = data_dir.join("tour").is_file();
            if self.tour {
                log::info!("test: tour on, every test spot in turn once the field's up");
            }
        }
        log::info!(
            "dream team: {} cheats, {} test spots, smart layout {}",
            system.cheats.len(),
            pad_panel::test_spots(self.program_id).len(),
            self.display.smart
        );
    }

    fn input(&mut self, system: &mut System, buttons: u32, input: &mut InputState) {
        if let Some(dir) = &self.press_dir {
            let now = self.frame;
            if now >= self.press_checked + 20 || now < self.press_checked {
                self.press_checked = now;
                let path = dir.join("press");
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let _ = std::fs::remove_file(&path);
                    if self.press_last.0 != text || now >= self.press_last.1 + 180 {
                        self.press_steps = press_steps(&text, now + 2);
                        log::info!("test: press file read at frame {now}, {} steps", self.press_steps.len());
                        self.press_last = (text, now);
                    }
                }
            }
        }
        let pressed = buttons & !self.held;
        self.held = buttons;
        let rows = if self.menu.open { self.rows(system, self.menu.tab).len() } else { 0 };
        let (taken, asked) = self.menu.input(buttons, rows);
        if let Some((tab, row, step)) = asked {
            self.act(system, tab, row, step);
        }
        // the game waits while the menu's open, so its rows are filled here, not on a game frame
        if self.menu.open {
            self.menu.rows = self.rows(system, self.menu.tab);
            self.menu.place = pad_panel::place(system);
        }
        if taken {
            *input = InputState::default();
            return;
        }
        // the right stick's click: both screens side by side in the smart layout, and back
        if pressed & button::R3 != 0 {
            self.inset = !self.inset;
            self.menu.toast(if self.inset { "Both screens" } else { "Screens follow the game" }.to_owned());
        }
        for &(at, held, pressed, touch, stick) in &self.press_steps {
            if self.frame >= at && self.frame < at + held {
                input.buttons |= pressed;
                if touch.is_some() {
                    input.touch = touch;
                }
                if stick != (0.0, 0.0) {
                    (input.circle_x, input.circle_y) = stick;
                }
            }
        }
        // fast text presses A for a couple of frames out of every 8 while people talk on the field
        if self.hurry() && self.frame % 8 < 2 {
            input.buttons |= PadState::A;
        }
    }

    fn paused(&self) -> bool {
        self.menu.open
    }

    fn speed(&self) -> u32 {
        if self.hurry() { self.speed.max(4) } else { self.speed }
    }

    fn view(&mut self) -> Option<(ScreenLayout, ScreenOrientation, f32)> {
        self.view.take()
    }

    fn overlay(&mut self, width: u32, height: u32) -> Option<Overlay> {
        self.menu.overlay(width, height)
    }

    fn frame(&mut self, system: &mut System, frame: u64, effects: &mut Effects) {
        self.frame = frame;
        if let Some(dir) = self.shots.as_ref().filter(|_| frame % 300 == 0) {
            let n = self.shot_count;
            self.shot_count += 1;
            for (screen, name) in [(zakuro_common::Screen::Top, "top"), (zakuro_common::Screen::Bottom, "bottom")] {
                let pixels = system.read_screen(screen);
                let path = dir.join(format!("{n:05}_{name}.png"));
                if let Err(error) = image::save_buffer(&path, &pixels, screen.width(), screen.height(), image::ExtendedColorType::Rgba8) {
                    log::warn!("test: could not save {}: {error}", path.display());
                }
                if n >= SHOTS_KEPT {
                    let _ = std::fs::remove_file(dir.join(format!("{:05}_{name}.png", n - SHOTS_KEPT)));
                }
            }
            log::info!("test: shot {n} at frame {frame}, {}", pad_panel::place(system));
        }
        if self.tour && !self.menu.open {
            self.tour_frame(system, frame);
        }
        // every frame, so a battle cheat never runs a frame into the field after a battle
        self.context = pad_panel::Context::of(system);
        pad_panel::gate(system, self.context);
        if self.fast_text && frame % 3 == 0 {
            self.talking = smart_layout::talking(&system.read_screen(zakuro_common::Screen::Bottom));
        } else if !self.fast_text {
            self.talking = false;
        }
        if self.display.smart {
            if frame % 6 == 0 {
                let modules: Vec<String> = system.cro.modules.iter().map(|module| module.name.clone()).collect();
                let modules: Vec<&str> = modules.iter().map(String::as_str).collect();
                if !smart_layout::giant_loading(&modules) {
                    // a giant battle's view comes from its module alone: reading the screens back there costs a late frame
                    let giant = modules.contains(&"HugeBattle");
                    let (top, bottom) = if giant {
                        (Vec::new(), Vec::new())
                    } else {
                        (system.read_screen(zakuro_common::Screen::Top), system.read_screen(zakuro_common::Screen::Bottom))
                    };
                    let last = self.smart.shown.map(|view| view.name);
                    let view = smart_layout::decide(&modules, &top, &bottom, self.display.width(), self.inset, self.bottom_off, self.display.wide_3d, last);
                    if let Some(view) = self.smart.update(view) {
                        self.apply_view(view);
                    }
                }
            }
        } else if std::mem::take(&mut self.refresh) {
            self.plain_layout();
        }
        if option_env!("ZAKURO_TEST_AUTOPLAY").is_some() {
            let now = Instant::now();
            let (since, last, longest, slow) = self.timing.get_or_insert((now, now, 0.0, 0));
            let took = (now - *last).as_secs_f32() * 1000.0;
            *last = now;
            *longest = longest.max(took);
            *slow += u32::from(took > 34.0);
            if frame % 600 == 0 {
                let seconds = (now - *since).as_secs_f32();
                log::info!("timing: 600 frames in {seconds:.2} s, {:.1} fps, longest {longest:.0} ms, {slow} over 34 ms, {}", 600.0 / seconds, pad_panel::place(system));
                self.timing = Some((now, now, 0.0, 0));
            }
        }
        // frames a second for Show FPS
        self.fps_count += 1;
        let since = self.fps_since.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        if since >= 1.0 {
            self.menu.fps = Some(self.fps_count as f32 / since);
            self.fps_count = 0;
            self.fps_since = Some(Instant::now());
        }
        if self.menu.open {
            self.menu.rows = self.rows(system, self.menu.tab);
            self.menu.place = pad_panel::place(system);
        }
        // the light bar: Luigi's green on the field, red in a battle, purple in a giant one
        let giant = system.cro.modules.iter().any(|module| module.name == "HugeBattle");
        effects.light = Some(match (self.context.battle, giant) {
            (_, true) => [170, 40, 255],
            (true, false) => [255, 40, 30],
            _ => [40, 200, 60],
        });
    }
}

impl DreamTeam {
    /// the test tour (test builds only): once the field's up, its moment is saved; then each test spot in turn is
    /// jumped to from that same moment (loaded first, so a giant battle or a story scene never stops the next)
    fn tour_frame(&mut self, system: &mut System, frame: u64) {
        let spots = pad_panel::test_spots(self.program_id);
        let Some(base) = self.states_dir().map(|dir| dir.join("tour-start.state")) else { return };
        if self.tour_step == 0 {
            // a tour-start.state put there before (one from normal play) is used as it is, once the game's started
            if base.is_file() && frame >= 1500 {
                log::info!("test: tour starts at frame {frame} from the tour-start state given, {} spots", spots.len());
                self.tour_step = 1;
                self.tour_at = frame;
                return;
            }
            let context = pad_panel::Context::of(system);
            if context.gameplay && !context.battle && frame >= 900 {
                self.save_state(system, base, "the tour's start");
                log::info!("test: tour starts at frame {frame}, {} spots, at {}", spots.len(), pad_panel::place(system));
                self.tour_step = 1;
                self.tour_at = frame + 120;
            }
            return;
        }
        if frame < self.tour_at {
            return;
        }
        let index = (self.tour_step - 1) / 2;
        let Some(spot) = spots.get(index) else {
            log::info!("test: tour done, {} spots", spots.len());
            self.tour = false;
            return;
        };
        if self.tour_step % 2 == 1 {
            self.load_state(system, base, "The tour's start");
            self.tour_at = frame + 60;
        } else {
            let text = match pad_panel::go(system, spot) {
                Ok(()) => "going".to_owned(),
                Err(error) => error,
            };
            log::info!("test: tour spot {} of {} {}: {text}", index + 1, spots.len(), spot.name);
            self.tour_at = frame + TOUR_STAY;
        }
        self.tour_step += 1;
    }

    /// fast text's hurry: people talking on the field
    fn hurry(&self) -> bool {
        self.fast_text && self.talking && self.context.gameplay && !self.context.battle
    }

    /// the smart layout's view on screen, the way the desktop app shows it
    fn apply_view(&mut self, view: smart_layout::View) {
        log::info!("smart layout: {}", view.name);
        zakuro_gpu::set_bottom_piece(view.piece);
        zakuro_gpu::set_backdrop(view.backdrop);
        zakuro_gpu::widescreen::set_giant(view.layout == ScreenLayout::Giant);
        let width = if view.wide { self.display.width() } else { zakuro_gpu::backend::TOP_WIDTH };
        let aspect = if view.wide && self.display.wide_3d { self.display.width() / 240.0 } else { 0.0 };
        zakuro_gpu::widescreen::set_aspect(aspect);
        self.view = Some((view.layout, view.orientation.screen_orientation(), width));
    }

    /// the layout picked by hand, w/ the smart layout off
    fn plain_layout(&mut self) {
        zakuro_gpu::set_bottom_piece(None);
        zakuro_gpu::set_backdrop(false);
        zakuro_gpu::widescreen::set_giant(false);
        let width = self.display.width();
        zakuro_gpu::widescreen::set_aspect(if self.display.wide_3d && width > 400.0 { width / 240.0 } else { 0.0 });
        let layout = LAYOUTS[usize::from(self.display.layout)].0;
        log::info!("screens: {layout:?}, {}", SHAPES[usize::from(self.display.shape)].1);
        self.view = Some((layout, ScreenOrientation::North, width));
    }

    fn states_dir(&self) -> Option<PathBuf> {
        Some(self.data_dir.as_ref()?.join("states").join(format!("{:016X}", self.program_id)))
    }

    fn state_path(&self, slot: u8) -> Option<PathBuf> {
        Some(self.states_dir()?.join(format!("slot{slot}.state")))
    }

    /// the save state taken right b4 a jump to a test spot
    fn back_path(&self) -> Option<PathBuf> {
        Some(self.states_dir()?.join("before-test-spot.state"))
    }

    fn save_state(&mut self, system: &mut System, path: PathBuf, slot: &str) {
        let saved = system.save_state().and_then(|bytes| {
            std::fs::create_dir_all(path.parent().expect("a state's file is in a folder")).map_err(|error| error.to_string())?;
            let partial = path.with_extension("state.new");
            std::fs::write(&partial, &bytes).and_then(|()| std::fs::rename(&partial, &path)).map_err(|error| error.to_string())
        });
        let text = match saved {
            Ok(()) => {
                let _ = std::fs::write(path.with_extension("txt"), pad_panel::place(system));
                format!("Saved to {slot}")
            }
            Err(error) => format!("The state could not be saved, {error}"),
        };
        log::info!("save state: {text}");
        self.menu.toast(text);
    }

    fn load_state(&mut self, system: &mut System, path: PathBuf, slot: &str) {
        let loaded = std::fs::read(&path)
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => format!("{slot} has no state saved."),
                _ => format!("The state could not be read, {error}"),
            })
            .and_then(|bytes| system.load_state(&bytes).map_err(|error| format!("The state could not be loaded, {error}.")));
        let text = match loaded {
            Ok(()) => {
                self.menu.open = false;
                self.smart = smart_layout::Smart::default();
                format!("Loaded {}", slot.to_lowercase())
            }
            Err(error) => error,
        };
        log::info!("load state: {text}");
        self.menu.toast(text);
    }

    /// the player's cheats, by their place in the game's list
    fn cheats(system: &System) -> Vec<usize> {
        system.cheats.iter().enumerate().filter(|(_, cheat)| !cheat.builtin).map(|(index, _)| index).collect()
    }

    /// a tab's rows, the desktop app's controller menu's, and the PS5 app's settings
    fn rows(&self, system: &System, tab: usize) -> Vec<Row> {
        let on = |yes: bool| Some(if yes { "On" } else { "Off" }.to_owned());
        match tab {
            menu::CHEATS => [
                Row::new("Game speed", Some(format!("{}x", self.speed)), "Everything runs faster, sound off while it does. Left and right change it."),
                Row::new("Fast text", on(self.fast_text), "Presses A for you and runs at 4x while people talk or subtitles show. Picks the first answer in questions."),
            ]
            .into_iter()
            .chain(DreamTeam::cheats(system).into_iter().map(|index| &system.cheats[index]).map(|cheat| {
                let state = match (cheat.enabled, cheat.paused) {
                    (true, true) => "On, next battle",
                    (true, false) => "On",
                    _ => "Off",
                };
                Row::new(cheat.name.clone(), Some(state.to_owned()), cheat.notes.join(" "))
            }))
            .collect(),
            menu::DISPLAY => vec![
                Row::new("Smart layout", on(self.display.smart), "Screens follow the game: map, subtitles, battles, giant battles."),
                Row::new("Layout", Some(LAYOUTS[usize::from(self.display.layout)].1.to_owned()), "Used when the smart layout is off."),
                Row::new("Top screen shape", Some(SHAPES[usize::from(self.display.shape)].1.to_owned()), "16:9 fills the TV."),
                Row::new("Widescreen 3D", on(self.display.wide_3d), "The game's 3D drawn wide instead of stretched, giant battles as one 16:9 picture."),
                Row::new("Bottom screen", on(!self.bottom_off), "Off hides it in the smart layout."),
                Row::new("Both screens", on(self.inset), "Side by side in the smart layout. Same as clicking the right stick."),
                Row::new("Show FPS", on(app("show_fps") == 1), ""),
                Row::new("Filter", Some(["Smooth", "Sharp", "Pixels"][usize::from(app("filter")).min(2)].to_owned()), "Smooth, sharper edges, or the 3DS's own pixels as squares."),
            ],
            menu::TEST_SPOTS => {
                let spots = pad_panel::test_spots(self.program_id);
                if spots.is_empty() {
                    return Vec::new();
                }
                let back = self.back_path().and_then(|path| std::fs::metadata(path).ok()?.modified().ok()).map(ago);
                let mut rows = vec![Row::new("Back to before the last jump", Some(back.unwrap_or_else(|| "none yet".to_owned())), "Every jump saves the moment before it first.")];
                rows.extend(spots.iter().map(|spot| Row::new(spot.name, None, spot.note)));
                rows
            }
            menu::SAVE_STATES => {
                let mut rows = vec![Row::new("Save here", Some(format!("slot {}", self.slot)), "Left and right pick the slot, the confirm button saves.")];
                for slot in 1..=9u8 {
                    let about = self.state_path(slot).and_then(|path| {
                        let when = std::fs::metadata(&path).ok()?.modified().ok().map(ago)?;
                        let place = std::fs::read_to_string(path.with_extension("txt")).unwrap_or_default();
                        Some(if place.is_empty() { when } else { format!("{place}, {when}") })
                    });
                    rows.push(Row::new(format!("Load slot {slot}"), Some(about.unwrap_or_else(|| "empty".to_owned())), ""));
                }
                rows
            }
            _ => app_rows()
                .map(|row| Row::new(row.label, Some(row.choices[usize::from(app(row.key)).min(row.choices.len() - 1)].to_owned()), row.note))
                .collect(),
        }
    }

    /// does what the menu was asked: confirm on a row (step 0) or left and right on it
    fn act(&mut self, system: &mut System, tab: usize, row: usize, step: i32) {
        let cycle = |at: usize, count: usize| ((at as i32 + if step == 0 { 1 } else { step }).rem_euclid(count as i32)) as usize;
        match tab {
            menu::CHEATS if row == 0 => {
                let at = SPEEDS.iter().position(|&speed| speed == self.speed).unwrap_or(0);
                self.speed = SPEEDS[cycle(at, SPEEDS.len())];
                self.menu.toast(format!("Game speed {}x", self.speed));
            }
            menu::CHEATS if row == 1 => {
                self.fast_text = !self.fast_text;
                self.menu.toast(format!("Fast text {}", if self.fast_text { "on" } else { "off" }));
            }
            menu::CHEATS => {
                let Some(&index) = DreamTeam::cheats(system).get(row - 2) else { return };
                let cheat = &mut system.cheats[index];
                cheat.enabled = !cheat.enabled;
                let text = format!("{} {}", cheat.name, if cheat.enabled { "on" } else { "off" });
                log::info!("cheat {text}");
                self.menu.toast(text);
                if let Some(data_dir) = &self.data_dir {
                    if let Err(error) = zakuro_core::cheats::save(&zakuro_core::cheats::path(data_dir, self.program_id), &system.cheats) {
                        self.menu.toast(format!("The cheats can't be saved: {error}"));
                    }
                }
            }
            menu::DISPLAY => {
                match row {
                    0 => {
                        self.display.smart = !self.display.smart;
                        self.smart = smart_layout::Smart::default();
                    }
                    1 => self.display.layout = cycle(usize::from(self.display.layout), LAYOUTS.len()) as u8,
                    2 => self.display.shape = cycle(usize::from(self.display.shape), SHAPES.len()) as u8,
                    3 => self.display.wide_3d = !self.display.wide_3d,
                    4 => self.bottom_off = !self.bottom_off,
                    5 => self.inset = !self.inset,
                    6 => set_app("show_fps", u8::from(app("show_fps") == 0)),
                    7 => set_app("filter", cycle(usize::from(app("filter")), 3) as u8),
                    _ => return,
                }
                if let Some(data_dir) = &self.data_dir {
                    self.display.save(data_dir);
                }
                // the view drawn again w/ what changed
                match self.smart.shown.filter(|_| self.display.smart) {
                    Some(view) => self.apply_view(view),
                    None => self.refresh = true,
                }
            }
            menu::TEST_SPOTS => {
                if step != 0 {
                    return;
                }
                if row == 0 {
                    let Some(path) = self.back_path() else { return };
                    self.load_state(system, path, "The moment before the last jump");
                    return;
                }
                let Some(spot) = pad_panel::test_spots(self.program_id).get(row - 1) else { return };
                if let Some(path) = self.back_path() {
                    self.save_state(system, path, "the moment before the jump");
                }
                let text = match pad_panel::go(system, spot) {
                    Ok(()) => {
                        self.menu.open = false;
                        format!("Going to {}", spot.name)
                    }
                    Err(error) => error,
                };
                log::info!("test spot {}: {text}", spot.name);
                self.menu.toast(text);
            }
            menu::SAVE_STATES => match (row, step) {
                (0, 0) => {
                    let slot = self.slot;
                    if let Some(path) = self.state_path(slot) {
                        self.save_state(system, path, &format!("slot {slot}"));
                    }
                }
                (0, step) => self.slot = ((i32::from(self.slot) - 1 + step).rem_euclid(9) + 1) as u8,
                (slot, 0) => {
                    self.slot = slot as u8;
                    if let Some(path) = self.state_path(slot as u8) {
                        self.load_state(system, path, &format!("Slot {slot}"));
                    }
                }
                _ => {}
            },
            _ => {
                let Some(entry) = app_rows().nth(row) else { return };
                let count = entry.choices.len();
                set_app(entry.key, cycle(usize::from(app(entry.key)), count) as u8);
            }
        }
    }
}

/// the PS5 app's settings this game's App settings tab shows: the screens are the Display tab's here
fn app_rows() -> impl Iterator<Item = &'static zakuro_core::ps5::AppRow> {
    APP_ROWS.iter().filter(|row| !matches!(row.key, "layout" | "filter" | "show_fps"))
}

/// how long ago a file was written, in words
fn ago(when: SystemTime) -> String {
    let seconds = SystemTime::now().duration_since(when).map_or(0, |since| since.as_secs());
    match seconds {
        0..=59 => "just now".to_owned(),
        60..=3599 => format!("{} min ago", seconds / 60),
        3600..=86_399 => format!("{} h ago", seconds / 3600),
        _ => format!("{} days ago", seconds / 86_400),
    }
}
