//! AIQ's icon next to the Windows clock (design `docs/design/presence.md`, Imran 2026-12-04 "Build both"). It shows at
//! a glance that AIQ is here and getting prompts, turns amber when the prompt check finds a gap, and its menu opens
//! Home, runs the check and pauses tips.
//!
//! It lives in the core (`aiq.exe core`), the one AIQ process that runs all day, so no new file ships (Defender
//! judges new unsigned files; signing is ruled out) and the update script, which already stops and restarts the
//! core around a swap, needs no change. A tray in AIQ home would have held `aiq-home.exe` open all day and made
//! AIQ never "idle" for an update.
//!
//! This crate holds what can be tested anywhere (the pictures as pixels, the words, the menu) and, on Windows, the
//! Win32 loop (`run`). It depends on no other AIQ crate: the core builds the [`View`] and acts on an [`Action`].

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::run;

/// Windows keeps at most 127 characters of a tray tooltip.
pub const MAX_TIP_CHARS: usize = 127;

/// The icon's look. Each differs by shape as well as colour (WCAG 1.4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
    /// Teal square, white rungs.
    Connected,
    /// Teal, plus the yellow dot (yellow stays tips-only).
    TipWaiting,
    /// Amber, with a big "!" in place of the rungs: some prompts didn't arrive.
    Gap,
    /// Grey square, white rungs: paused.
    Paused,
}

/// What a menu item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    OpenHome,
    RunCheck,
    Pause,
    Resume,
    Hide,
    /// Stop AIQ until sign-in or AIQ home, after [`quit_confirm`] (Imran 2026-12-08, "Stop until sign-in or Home").
    Quit,
    /// Open the install page's "If Windows Security stops AIQ" answers ([`SECURITY_URL`]) in the browser: AIQ home
    /// may be the file Windows stopped, so the explanation can't rely on it (Imran 2026-12-15).
    AboutSecurity,
}

/// Where the tray's Windows Security explanation is: the same answers as README and AIQ home's explanation.
pub const SECURITY_URL: &str = "https://imransargusingh.github.io/AIQ/#windows-security";

impl Action {
    pub const ALL: [Action; 7] = [
        Action::OpenHome,
        Action::RunCheck,
        Action::Pause,
        Action::Resume,
        Action::Hide,
        Action::Quit,
        Action::AboutSecurity,
    ];
    /// The menu command id (never 0: TrackPopupMenu returns 0 for "dismissed").
    pub fn id(self) -> u16 {
        Action::ALL.iter().position(|a| *a == self).map_or(0, |i| i as u16 + 1)
    }
    pub fn from_id(id: u16) -> Option<Action> {
        Action::ALL.get((id as usize).checked_sub(1)?).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// A line of state, greyed out.
    Note(String),
    Act {
        label: String,
        action: Action,
        default: bool,
    },
    Separator,
}

/// Everything the icon shows at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// False when the person turned the icon off (Settings): it is removed until turned back on.
    pub visible: bool,
    pub look: Look,
    pub tip: String,
    pub menu: Vec<Item>,
}

/// A notification the icon shows once (the check's result).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub title: String,
    pub body: String,
    /// What a click on the notification does; None does nothing.
    pub click: Option<Action>,
}

/// The facts the core reads for the icon.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub version: String,
    /// Tools whose prompts reach AIQ, by their own names ("Claude Code", "Copilot").
    pub connected: Vec<String>,
    /// "2 min ago", or None before the first prompt.
    pub last_prompt: Option<String>,
    pub tip_waiting: bool,
    /// "some prompts from Copilot didn't arrive, latest 10:42", from the prompt check, fresh only.
    pub gap: Option<String>,
    pub paused: bool,
    /// A downloaded update waiting to install ("0.1.82").
    pub update: Option<String>,
    pub hidden: bool,
    /// Windows Security stopped or flagged AIQ in the last 7 days: the menu offers the explanation.
    pub security: bool,
}

fn first_upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn cut(s: String, max: usize) -> String {
    if s.chars().count() <= max { s } else { format!("{}…", s.chars().take(max - 1).collect::<String>()) }
}

/// The icon's look, tooltip and menu from the facts. Most important state first: a gap, then paused, then a tip.
pub fn view(f: &Facts) -> View {
    let look = if f.gap.is_some() {
        Look::Gap
    } else if f.paused {
        Look::Paused
    } else if f.tip_waiting {
        Look::TipWaiting
    } else {
        Look::Connected
    };
    let connected = if f.connected.is_empty() {
        "No tools connected yet".to_owned()
    } else {
        format!("Connected: {}", f.connected.join(", "))
    };
    let last = f.last_prompt.as_ref().map(|w| format!("Last prompt {w}"));
    let tip = match look {
        Look::Gap => {
            format!("AIQ · {}\nRight-click to run the check", first_upper(f.gap.as_deref().unwrap_or_default()))
        }
        Look::Paused => "AIQ · paused, no tips or prompts kept\nRight-click to turn it back on".to_owned(),
        Look::TipWaiting => "AIQ · 1 tip waiting\nClick to see the next step in AIQ Home".to_owned(),
        Look::Connected => {
            let mut t = format!("AIQ\n{connected}");
            if let Some(l) = &last {
                t += &format!("\n{l}");
            }
            t
        }
    };
    let mut menu = vec![Item::Note(format!("AIQ {}", f.version))];
    match &f.gap {
        Some(g) => menu.push(Item::Note(format!("⚠ {}", first_upper(g)))),
        None => menu.push(Item::Note(connected)),
    }
    if let Some(l) = last {
        menu.push(Item::Note(l));
    }
    menu.push(Item::Separator);
    let act = |label: &str, action, default| Item::Act { label: label.to_owned(), action, default };
    if f.gap.is_some() {
        menu.push(act("Run the check now", Action::RunCheck, true));
        menu.push(act("Open AIQ Home", Action::OpenHome, false));
    } else {
        menu.push(act("Open AIQ Home", Action::OpenHome, true));
        menu.push(act("Is AIQ getting your prompts?", Action::RunCheck, false));
    }
    if f.tip_waiting {
        menu.push(act("See today's tip", Action::OpenHome, false));
    }
    match &f.update {
        Some(v) => menu.push(act(&format!("Update {v} ready · install in AIQ Home"), Action::OpenHome, false)),
        None => menu.push(act("Check for updates", Action::OpenHome, false)),
    }
    if f.security {
        menu.push(act("About the Windows Security message", Action::AboutSecurity, false));
    }
    menu.push(Item::Separator);
    if f.paused {
        menu.push(act("Turn tips back on", Action::Resume, false));
    } else {
        menu.push(act("Pause tips", Action::Pause, false));
    }
    menu.push(act("Hide this icon (AIQ keeps running)", Action::Hide, false));
    menu.push(Item::Separator);
    menu.push(act("Quit AIQ", Action::Quit, false));
    View { visible: !f.hidden, look, tip: cut(tip, MAX_TIP_CHARS), menu }
}

/// What `aiq quit` prints once AIQ has stopped.
pub const QUIT_DONE: &str =
    "AIQ has stopped. It starts again when you sign in to Windows or open AIQ Home. Your prompts are still kept.";

/// The question before Quit AIQ: what stops, how AIQ comes back, and that nothing is lost.
pub fn quit_confirm() -> Note {
    Note {
        title: "Quit AIQ?".into(),
        body: "Tips and analysis stop until you sign in to Windows or open AIQ Home.\n\nYour prompts are still kept, \
               so nothing is lost."
            .into(),
        click: None,
    }
}

/// Windows Security flagged AIQ home as unwanted software, so AIQ home can't open to say so (alpha user, 2026-12-01:
/// it never opened again and only the update log said why; DC-216). The rest of AIQ keeps saving prompts. A click
/// opens the explanation. Nothing to do: no IT follow-up is asked (Imran 2026-12-15).
pub fn security_note() -> Note {
    Note {
        title: "Windows Security stopped AIQ Home".into(),
        body: "It flagged the new AIQ Home file as unwanted software. AIQ is still saving your prompts. Click to see \
               what this means."
            .into(),
        click: Some(Action::AboutSecurity),
    }
}

/// The check's result as a notification: one line, the one thing to do.
pub fn check_note(missing: &[(String, u32)]) -> Note {
    let gone: Vec<String> =
        missing.iter().filter(|(_, n)| *n > 0).map(|(tool, n)| format!("{n} from {tool}")).collect();
    if gone.is_empty() {
        Note {
            title: "AIQ is getting your prompts".into(),
            body: "Every prompt from the last 7 days arrived.".into(),
            click: None,
        }
    } else {
        Note {
            title: "Some prompts didn't reach AIQ".into(),
            body: format!("{} in the last 7 days. Open AIQ Home to fix it in one click.", gone.join(", ")),
            click: Some(Action::OpenHome),
        }
    }
}

/// The icon at `size`×`size` pixels, as straight (not premultiplied) BGRA rows, top row first: what a 32-bit
/// top-down DIB for `CreateIconIndirect` takes. Drawn from the 16-unit design (mockup `tray-mockup.html`) with
/// 4×4 samples a pixel, so it stays crisp at every display scale.
pub fn pixels(look: Look, size: u32) -> Vec<u8> {
    const TEAL: [f32; 3] = [11.0, 107.0, 107.0];
    const AMBER: [f32; 3] = [194.0, 122.0, 10.0];
    const GREY: [f32; 3] = [122.0, 129.0, 132.0];
    const YELLOW: [f32; 3] = [242.0, 194.0, 0.0];
    const WHITE: [f32; 3] = [255.0, 255.0, 255.0];
    let base = match look {
        Look::Connected | Look::TipWaiting => TEAL,
        Look::Gap => AMBER,
        Look::Paused => GREY,
    };
    let n = 4;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let scale = 16.0 / size as f32;
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4]; // premultiplied r, g, b, a
            for sy in 0..n {
                for sx in 0..n {
                    let x = (px as f32 + (sx as f32 + 0.5) / n as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / n as f32) * scale;
                    let (c, a) = sample(look, base, x, y, YELLOW, WHITE);
                    for i in 0..3 {
                        acc[i] += c[i] * a;
                    }
                    acc[3] += a;
                }
            }
            let k = (n * n) as f32;
            let a = acc[3] / k;
            let col = |i: usize| if a > 0.0 { (acc[i] / k / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
            out.extend_from_slice(&[col(2), col(1), col(0), (a * 255.0).round() as u8]);
        }
    }
    out
}

fn in_round_rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return false;
    }
    let cx = x.clamp(x0 + r, x1 - r);
    let cy = y.clamp(y0 + r, y1 - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// One sample's colour and coverage, painting from the back: square, rungs, then the badge.
fn sample(look: Look, base: [f32; 3], x: f32, y: f32, yellow: [f32; 3], white: [f32; 3]) -> ([f32; 3], f32) {
    let mut c = [0.0; 3];
    let mut a = 0.0;
    let mut paint = |col: [f32; 3], alpha: f32| {
        for i in 0..3 {
            c[i] = col[i] * alpha + c[i] * (1.0 - alpha);
        }
        a = alpha + a * (1.0 - alpha);
    };
    if in_round_rect(x, y, 0.5, 0.5, 15.5, 15.5, 3.5) {
        paint(base, 1.0);
        let bars = [(3.0, 9.5, 3.5), (6.7, 6.5, 6.5), (10.4, 3.0, 10.0)];
        if look != Look::Gap && bars.iter().any(|&(bx, by, h)| in_round_rect(x, y, bx, by, bx + 2.6, by + h, 0.6)) {
            paint(white, 1.0);
        }
    }
    match look {
        Look::TipWaiting => {
            let d = ((x - 13.0).powi(2) + (y - 3.0).powi(2)).sqrt();
            if d <= 3.95 {
                paint(white, 1.0);
            }
            if d <= 3.4 {
                paint(yellow, 1.0);
            }
        }
        // One big "!" instead of the rungs: at 16 px a small warning badge blurs into the rungs.
        Look::Gap
            if in_round_rect(x, y, 6.6, 2.8, 9.4, 10.6, 1.2)
                || (x - 8.0).powi(2) + (y - 13.2).powi(2) <= 1.6f32.powi(2) =>
        {
            paint(white, 1.0);
        }
        _ => {}
    }
    (c, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            version: "0.1.82".into(),
            connected: vec!["Claude Code".into(), "Copilot".into()],
            last_prompt: Some("2 min ago".into()),
            ..Default::default()
        }
    }

    fn labels(v: &View) -> Vec<String> {
        v.menu
            .iter()
            .map(|i| match i {
                Item::Note(s) => s.clone(),
                Item::Act { label, default: true, .. } => format!("*{label}"),
                Item::Act { label, .. } => label.clone(),
                Item::Separator => "-".into(),
            })
            .collect()
    }

    #[test]
    fn connected_says_which_tools_and_when_in_the_tooltip_and_menu() {
        let v = view(&facts());
        assert_eq!(v.look, Look::Connected);
        assert_eq!(v.tip, "AIQ\nConnected: Claude Code, Copilot\nLast prompt 2 min ago");
        assert_eq!(
            labels(&v),
            [
                "AIQ 0.1.82",
                "Connected: Claude Code, Copilot",
                "Last prompt 2 min ago",
                "-",
                "*Open AIQ Home",
                "Is AIQ getting your prompts?",
                "Check for updates",
                "-",
                "Pause tips",
                "Hide this icon (AIQ keeps running)",
                "-",
                "Quit AIQ"
            ]
        );
    }

    #[test]
    fn quit_is_last_in_every_state_and_its_question_says_how_aiq_comes_back() {
        for f in [
            facts(),
            Facts { gap: Some("some prompts from Copilot didn't arrive, latest 10:42".into()), ..facts() },
            Facts { paused: true, ..facts() },
            Facts { tip_waiting: true, update: Some("0.1.91".into()), ..facts() },
        ] {
            let v = view(&f);
            let n = v.menu.len();
            assert_eq!(v.menu[n - 2], Item::Separator);
            assert_eq!(v.menu[n - 1], Item::Act { label: "Quit AIQ".into(), action: Action::Quit, default: false });
        }
        let q = quit_confirm();
        assert_eq!(q.title, "Quit AIQ?");
        for words in ["sign in to Windows", "open AIQ Home", "prompts are still kept"] {
            assert!(q.body.contains(words), "{words}: {}", q.body);
            assert!(QUIT_DONE.contains(words), "{words}: {QUIT_DONE}");
        }
    }

    #[test]
    fn a_gap_leads_the_look_the_tooltip_and_the_menu() {
        let f = Facts {
            gap: Some("some prompts from Copilot didn't arrive, latest 10:42".into()),
            tip_waiting: true,
            paused: true,
            ..facts()
        };
        let v = view(&f);
        assert_eq!(v.look, Look::Gap);
        assert!(v.tip.starts_with("AIQ · Some prompts from Copilot didn't arrive, latest 10:42\n"), "{}", v.tip);
        let l = labels(&v);
        assert_eq!(l[1], "⚠ Some prompts from Copilot didn't arrive, latest 10:42");
        assert_eq!(l[4], "*Run the check now");
        assert!(l.contains(&"Turn tips back on".to_owned()));
    }

    #[test]
    fn tip_paused_and_update_states() {
        let tip = view(&Facts { tip_waiting: true, ..facts() });
        assert_eq!(tip.look, Look::TipWaiting);
        assert!(labels(&tip).contains(&"See today's tip".to_owned()));
        let paused = view(&Facts { paused: true, tip_waiting: true, ..facts() });
        assert_eq!(paused.look, Look::Paused);
        let up = view(&Facts { update: Some("0.1.83".into()), ..facts() });
        assert!(labels(&up).contains(&"Update 0.1.83 ready · install in AIQ Home".to_owned()));
        assert!(!view(&Facts { hidden: true, ..facts() }).visible);
    }

    #[test]
    fn words_fit_windows_and_follow_the_wording_rules() {
        let long = Facts { gap: Some("x".repeat(300)), ..facts() };
        assert!(view(&long).tip.chars().count() <= MAX_TIP_CHARS);
        for f in [
            facts(),
            Facts { gap: Some("some prompts from Copilot didn't arrive, latest 10:42".into()), ..facts() },
            Facts { paused: true, ..facts() },
            Facts { tip_waiting: true, ..facts() },
        ] {
            let v = view(&f);
            let q = quit_confirm();
            let all = format!("{} {} {} {} {QUIT_DONE}", v.tip, labels(&v).join(" "), q.title, q.body).to_lowercase();
            for bad in ["watch", "monitor", "judge", "track"] {
                assert!(!all.contains(bad), "{bad}: {all}");
            }
        }
    }

    #[test]
    fn check_note_says_all_arrived_or_how_many_and_the_fix() {
        assert_eq!(check_note(&[("Copilot".into(), 0)]).title, "AIQ is getting your prompts");
        let n = check_note(&[("Copilot".into(), 3), ("Claude Code".into(), 0)]);
        assert_eq!(n.body, "3 from Copilot in the last 7 days. Open AIQ Home to fix it in one click.");
    }

    #[test]
    fn a_stopped_aiq_home_is_said_from_the_tray_and_its_click_opens_the_explanation() {
        let n = security_note();
        assert_eq!(n.title, "Windows Security stopped AIQ Home");
        assert!(n.body.contains("still saving your prompts"), "{}", n.body);
        assert_eq!(n.click, Some(Action::AboutSecurity));
        let all = format!("{} {}", n.title, n.body);
        for bad in [" IT ", "IT team", "watch", "monitor", "judge", "virus"] {
            assert!(!all.contains(bad), "{bad}: {all}");
        }
        // Windows keeps 63 characters of a notification title and 255 of its text.
        assert!(n.title.chars().count() <= 63 && n.body.chars().count() <= 255);
        assert!(SECURITY_URL.ends_with("#windows-security"));
    }

    #[test]
    fn the_menu_offers_the_explanation_only_after_windows_security_stopped_aiq() {
        let about = "About the Windows Security message".to_owned();
        assert!(!labels(&view(&facts())).contains(&about));
        let v = view(&Facts { security: true, ..facts() });
        assert!(labels(&v).contains(&about));
        assert!(v.menu.iter().any(|i| matches!(i, Item::Act { action: Action::AboutSecurity, .. })));
        assert_eq!(v.look, Look::Connected, "a block alone isn't a gap: the icon stays calm");
    }

    #[test]
    fn menu_ids_round_trip_and_zero_means_dismissed() {
        for a in Action::ALL {
            assert_ne!(a.id(), 0);
            assert_eq!(Action::from_id(a.id()), Some(a));
        }
        assert_eq!(Action::from_id(0), None);
    }

    fn px(p: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [p[i], p[i + 1], p[i + 2], p[i + 3]]
    }

    #[test]
    fn pictures_differ_by_shape_not_only_colour() {
        for size in [16, 20, 24, 32] {
            let ok = pixels(Look::Connected, size);
            assert_eq!(ok.len(), (size * size * 4) as usize);
            assert_eq!(px(&ok, size, 0, 0)[3], 0, "corner outside the rounded square is clear");
            // The tallest rung is white; beside it, the square is teal (BGRA).
            let s = size as f32 / 16.0;
            assert_eq!(px(&ok, size, (11.7 * s) as u32, (8.0 * s) as u32), [255, 255, 255, 255]);
            assert_eq!(px(&ok, size, (14.5 * s) as u32, (8.0 * s) as u32), [107, 107, 11, 255]);
            let tip = pixels(Look::TipWaiting, size);
            assert_eq!(px(&tip, size, (13.0 * s) as u32, (3.0 * s) as u32), [0, 194, 242, 255], "yellow dot");
            let gap = pixels(Look::Gap, size);
            assert_eq!(px(&gap, size, (8.0 * s) as u32, (6.0 * s) as u32), [255, 255, 255, 255], "the \"!\"");
            assert_eq!(px(&gap, size, (11.7 * s) as u32, (8.0 * s) as u32), [10, 122, 194, 255], "no rungs");
        }
    }
}

#[cfg(test)]
mod dump {
    /// `AIQ_TRAY_DUMP=<dir> cargo test -p aiq-tray dump`: raw BGRA files to look at the pictures.
    #[test]
    fn dump() {
        let Some(dir) = std::env::var_os("AIQ_TRAY_DUMP") else { return };
        for (name, look) in [
            ("ok", super::Look::Connected),
            ("tip", super::Look::TipWaiting),
            ("gap", super::Look::Gap),
            ("paused", super::Look::Paused),
        ] {
            for size in [16u32, 32] {
                std::fs::write(
                    std::path::Path::new(&dir).join(format!("{name}-{size}.bgra")),
                    super::pixels(look, size),
                )
                .unwrap();
            }
        }
    }
}
