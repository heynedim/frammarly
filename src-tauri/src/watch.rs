//! Checking while the user types. A background thread reads the sentence
//! around the caret in whatever text box has the keyboard (through Windows
//! UI Automation). When the typing pauses and the sentence can be improved,
//! a small green tick appears next to the caret; pointing at it opens the
//! popup with the better sentence, and Replace writes it over the old one.
//!
//! Password boxes are never read. Apps that do not expose their text
//! (games, most terminals) are simply not checked; the hotkey still works there.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern, IUIAutomationTextRange, TextPatternRangeEndpoint_End,
    TextPatternRangeEndpoint_Start, TextUnit_Character, UIA_TextPatternId,
};

use crate::{engine, popup};

/// How often the text box is looked at.
const TICK: Duration = Duration::from_millis(150);
/// How long the typing must rest before the sentence is checked.
const PAUSE: Duration = Duration::from_millis(900);
/// How long the pointer may be off the tick and the popup before the popup closes.
const LINGER: Duration = Duration::from_millis(400);
/// How far around the caret the sentence is looked for, in characters.
const REACH_BACK: i32 = 400;
const REACH_AHEAD: i32 = 200;
/// Side of the tick window, in logical pixels. Matches the "badge" window in tauri.conf.json.
const BADGE: f64 = 24.0;

/// Off until the General tab turns it on.
static ENABLED: AtomicBool = AtomicBool::new(false);
static ACCEPT: AtomicBool = AtomicBool::new(false);

/// The "Check while typing" switch in the General tab.
pub fn set_live_check(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

/// Replace was clicked in the popup the tick opened.
pub fn accept() {
    ACCEPT.store(true, Ordering::Relaxed);
}

pub fn start(app: AppHandle) {
    thread::spawn(move || unsafe { run(&app) });
}

/// A screen rectangle in physical pixels.
#[derive(Clone, Copy)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Rect {
    fn holds(&self, p: PhysicalPosition<f64>, margin: f64) -> bool {
        p.x >= self.left - margin && p.x <= self.right + margin && p.y >= self.top - margin && p.y <= self.bottom + margin
    }
}

/// The sentence the caret is in.
struct Sentence {
    element: IUIAutomationElement,
    range: IUIAutomationTextRange,
    text: String,
    /// The end of the text just before the caret: where the tick goes.
    spot: Rect,
}

enum Focus {
    /// One of this app's own windows; whatever was being checked stays as it is.
    Ours,
    Text(Sentence),
    Nothing,
}

/// A sentence that can be improved, with its tick on screen.
struct Found {
    sentence: Sentence,
    corrected: String,
    badge: Rect,
}

unsafe fn run(app: &AppHandle) {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return };

    let mut seen = String::new();
    let mut changed = Instant::now();
    let mut checked = true;
    let mut found: Option<Found> = None;
    let mut away: Option<Instant> = None;

    loop {
        thread::sleep(TICK);

        if !ENABLED.load(Ordering::Relaxed) {
            if found.take().is_some() {
                hide_badge(app);
            }
            seen.clear();
            continue;
        }

        if ACCEPT.swap(false, Ordering::Relaxed) {
            if let Some(f) = found.take() {
                hide_badge(app);
                replace(app, &f);
            }
            continue;
        }

        // The tick is on screen: pointing at it opens the popup, and the
        // popup stays for as long as the pointer is on either of them.
        if let Some(f) = &found {
            let pointer = app.cursor_position().unwrap_or(PhysicalPosition::new(-1.0, -1.0));
            let on_badge = f.badge.holds(pointer, 4.0);
            if popup::live_open(app) {
                if on_badge || popup_rect(app).is_some_and(|r| r.holds(pointer, 16.0)) {
                    away = None;
                } else if away.get_or_insert_with(Instant::now).elapsed() > LINGER {
                    popup::fade_out(app);
                    away = None;
                }
                continue;
            }
            if on_badge {
                let anchor = PhysicalPosition::new((f.badge.left + f.badge.right) / 2.0, f.badge.top);
                popup::show_live(app, anchor, f.sentence.text.clone(), f.corrected.clone());
                away = None;
                continue;
            }
        }

        match read(&uia) {
            Focus::Ours => {}
            Focus::Nothing => {
                seen.clear();
                checked = true;
                if found.take().is_some() {
                    hide_badge(app);
                }
            }
            Focus::Text(sentence) => {
                if sentence.text != seen {
                    // Still typing, or the caret moved to another sentence.
                    seen = sentence.text.clone();
                    changed = Instant::now();
                    checked = false;
                    if found.take().is_some() {
                        hide_badge(app);
                    }
                } else if !checked && changed.elapsed() >= PAUSE {
                    checked = true;
                    // No model yet, or it failed: stay quiet. The hotkey says why.
                    let Ok(corrected) = engine::fix_blocking(app, &sentence.text) else { continue };
                    // A sentence still being written has no full stop yet;
                    // that alone is not worth a tick.
                    if corrected.trim_end_matches('.') == sentence.text {
                        continue;
                    }
                    // The model took a moment. Offer the fix only if the
                    // sentence is still as it was, and where it is now.
                    if let Focus::Text(now) = read(&uia) {
                        if now.text == seen {
                            if let Some(badge) = show_badge(app, now.spot) {
                                found = Some(Found { sentence: now, corrected, badge });
                            }
                        }
                    }
                }
            }
        }
    }
}

unsafe fn read(uia: &IUIAutomation) -> Focus {
    let Ok(element) = uia.GetFocusedElement() else { return Focus::Nothing };
    if element.CurrentProcessId().is_ok_and(|pid| pid as u32 == std::process::id()) {
        return Focus::Ours;
    }
    // A box that will not say whether it holds a password is treated as one.
    if element.CurrentIsPassword().map(|b| b.as_bool()).unwrap_or(true) {
        return Focus::Nothing;
    }
    sentence(element).map_or(Focus::Nothing, Focus::Text)
}

unsafe fn sentence(element: IUIAutomationElement) -> Option<Sentence> {
    let pattern: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
    let selection = pattern.GetSelection().ok()?;
    if selection.Length().ok()? != 1 {
        return None;
    }
    // With nothing selected, the selection is the caret: an empty range.
    let caret = selection.GetElement(0).ok()?;
    if !caret.GetText(1).ok()?.is_empty() {
        return None;
    }

    let before = caret.Clone().ok()?;
    before.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -REACH_BACK).ok()?;
    let after = caret.Clone().ok()?;
    after.MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, REACH_AHEAD).ok()?;
    let (lead, tail, text) = sentence_at(&before.GetText(-1).ok()?.to_string(), &after.GetText(-1).ok()?.to_string())?;

    let range = caret.Clone().ok()?;
    range.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -lead).ok()?;
    if tail != 0 {
        range.MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, tail).ok()?;
    }
    // Apps count characters differently (line ends, emoji). If the range
    // does not hold exactly the sentence, leave it alone rather than
    // replace the wrong text later.
    if range.GetText(-1).ok()?.to_string() != text {
        return None;
    }

    // An empty range has no rectangle, so measure the character before the caret.
    let probe = caret.Clone().ok()?;
    probe.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Character, -1).ok()?;
    let spot = rects(&probe).pop().or_else(|| rects(&range).pop())?;
    Some(Sentence { element, range, text, spot })
}

/// The sentence around the caret, given the text before and after it.
/// Returns how many characters (UTF-16 units, as UI Automation counts) it
/// reaches back from the caret and forward from it; the second is negative
/// when the sentence ends before the caret, as in "Done. |".
fn sentence_at(before: &str, after: &str) -> Option<(i32, i32, String)> {
    const ENDS: [char; 3] = ['.', '!', '?'];
    let is_break = |c: char| ENDS.contains(&c) || c == '\n' || c == '\r';
    let units = |s: &str| s.encode_utf16().count() as i32;

    // A sentence the caret sits right after ("Done.|") is that sentence, not an empty new one.
    let kept = before.trim_end();
    let closed = kept.ends_with(ENDS);
    let body = if closed { &kept[..kept.len() - 1] } else { kept };
    let start = match body.rfind(is_break) {
        Some(i) => i + 1,
        // No start in sight: too long a sentence to judge from a piece of it.
        None if units(before) >= REACH_BACK => return None,
        None => 0,
    };
    let head = before[start..].trim_start();
    let tail = if closed {
        ""
    } else {
        match after.find(is_break) {
            Some(i) if after[i..].starts_with(ENDS) => &after[..=i],
            Some(i) => &after[..i],
            None => after,
        }
    };
    let full = format!("{head}{tail}");
    let text = full.trim_end();
    if text.split_whitespace().count() < 3 {
        return None;
    }
    Some((units(head), units(tail) - units(&full[text.len()..]), text.to_owned()))
}

/// The screen rectangles a text range covers, one per line.
unsafe fn rects(range: &IUIAutomationTextRange) -> Vec<Rect> {
    let Ok(array) = range.GetBoundingRectangles() else { return Vec::new() };
    if array.is_null() {
        return Vec::new();
    }
    // A flat array of doubles: left, top, width, height for each rectangle.
    let count = (*array).rgsabound[0].cElements as usize;
    let data = (*array).pvData as *const f64;
    let list = if data.is_null() {
        Vec::new()
    } else {
        std::slice::from_raw_parts(data, count)
            .chunks_exact(4)
            .filter(|r| r[3] > 0.0)
            .map(|r| Rect { left: r[0], top: r[1], right: r[0] + r[2], bottom: r[1] + r[3] })
            .collect()
    };
    let _ = SafeArrayDestroy(array);
    list
}

/// Put the tick just right of `spot`, centred on its line. Returns where it is.
fn show_badge(app: &AppHandle, spot: Rect) -> Option<Rect> {
    let badge = app.get_webview_window("badge")?;
    let scale = app.monitor_from_point(spot.right, spot.top).ok().flatten().map_or(1.0, |m| m.scale_factor());
    let side = BADGE * scale;
    let left = spot.right + 6.0 * scale;
    let top = (spot.top + spot.bottom - side) / 2.0;
    let _ = badge.set_position(PhysicalPosition::new(left as i32, top as i32));
    popup::show_quietly(&badge);
    // The page plays its little bounce on this.
    let _ = app.emit("badge-show", ());
    Some(Rect { left, top, right: left + side, bottom: top + side })
}

fn hide_badge(app: &AppHandle) {
    if let Some(badge) = app.get_webview_window("badge") {
        let _ = badge.hide();
    }
}

fn popup_rect(app: &AppHandle) -> Option<Rect> {
    let overlay = app.get_webview_window("overlay")?;
    let (at, size) = (overlay.outer_position().ok()?, overlay.outer_size().ok()?);
    let (left, top) = (at.x as f64, at.y as f64);
    Some(Rect { left, top, right: left + size.width as f64, bottom: top + size.height as f64 })
}

/// Write the better sentence over the old one: select it, then paste.
unsafe fn replace(app: &AppHandle, found: &Found) {
    // The click on Replace put the popup in front; wait for the user's app to be back.
    thread::sleep(Duration::from_millis(150));
    let _ = found.sentence.element.SetFocus();
    // Typed in the meantime? Then the range is no longer this sentence.
    let still = found.sentence.range.GetText(-1).is_ok_and(|t| t.to_string() == found.sentence.text);
    if !still || found.sentence.range.Select().is_err() {
        return;
    }
    thread::sleep(Duration::from_millis(60));
    popup::paste(&found.corrected);
    popup::record(app, &found.sentence.text, &found.corrected);
}
