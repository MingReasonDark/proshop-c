//! Choosing brushes in the library with the whole stock library open: what each choice costs the
//! core, call by call, as the app makes them (the choice, what it reads after it, the choices kept),
//! and a set opened.

use std::path::PathBuf;
use std::time::Instant;

use crate::CanvasSession;

/// A folder of its own for a test's brushes, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("procraft-choice-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Milliseconds `f` took.
fn ms<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let out = f();
    (out, t.elapsed().as_secs_f64() * 1000.0)
}

#[derive(Default, Debug)]
struct Costs {
    select: Vec<f64>,
    current: Vec<f64>,
    info: Vec<f64>,
    notches: Vec<f64>,
    keep: Vec<f64>,
    look: Vec<f64>,
    set_choice: Vec<f64>,
    resettable: Vec<f64>,
    recent: Vec<f64>,
}

fn summary(name: &str, v: &[f64]) -> String {
    if v.is_empty() {
        return format!("{name}: none");
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let total: f64 = s.iter().sum();
    let at = |q: f64| s[((s.len() - 1) as f64 * q).round() as usize];
    format!(
        "{name}: n {} mean {:.3} median {:.3} p90 {:.3} max {:.3} total {:.1} ms",
        s.len(),
        total / s.len() as f64,
        at(0.5),
        at(0.9),
        at(1.0),
        total
    )
}

#[test]
fn choosing_every_stock_brush_costs() {
    let dir = folder("every");
    let s = CanvasSession::new(64, 64);
    let gpu = s.prepare_offscreen();
    let ((), open) = ms(|| {
        s.open_brushes(dir.to_string_lossy().into_owned());
    });
    let path = dir.to_string_lossy().into_owned();
    let sets = s.brush_library();
    let n: usize = sets.iter().map(|set| set.brushes.len()).sum();
    let mut c = Costs::default();
    for set in &sets {
        let (choice, t) = ms(|| s.brush_set_choice(set.brushes.first().map_or(0, |b| b.set)));
        c.set_choice.push(t);
        let ((), t) = ms(|| drop(s.resettable_brushes(set.brushes.first().map_or(0, |b| b.set))));
        c.resettable.push(t);
        drop(choice);
        for b in &set.brushes {
            let (ok, t) = ms(|| s.select_brush(b.set, b.index));
            assert!(ok);
            c.select.push(t);
            let ((), t) = ms(|| drop(s.current_brush()));
            c.current.push(t);
            let ((), t) = ms(|| drop(s.info()));
            c.info.push(t);
            let ((), t) = ms(|| drop((s.slider_notches(true), s.slider_notches(false))));
            c.notches.push(t);
            let (kept, t) = ms(|| s.keep_brush_choices(path.clone()));
            assert!(kept);
            c.keep.push(t);
            let (_, t) = ms(|| s.brush_preview_look(b.set, b.index));
            c.look.push(t);
            let ((), t) = ms(|| drop(s.recent_brushes()));
            c.recent.push(t);
        }
    }
    println!("{n} stock brushes in {} sets, gpu {gpu}, brushes opened in {open:.1} ms", sets.len());
    for (name, v) in [
        ("select_brush", &c.select),
        ("current_brush", &c.current),
        ("info", &c.info),
        ("slider_notches x2", &c.notches),
        ("keep_brush_choices", &c.keep),
        ("brush_preview_look", &c.look),
        ("recent_brushes", &c.recent),
        ("brush_set_choice", &c.set_choice),
        ("resettable_brushes", &c.resettable),
    ] {
        println!("{}", summary(name, v));
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Brushes chosen while a set's rows fill in, three at a time, as the app asks for them.
#[test]
fn choosing_while_rows_fill_in_costs() {
    let dir = folder("rows");
    let s = CanvasSession::new(64, 64);
    if !s.prepare_offscreen() {
        eprintln!("skipped: no GPU");
        return;
    }
    s.open_brushes(dir.to_string_lossy().into_owned());
    let sets = s.brush_library();
    let set = sets.iter().find(|set| set.brushes.len() >= 12).expect("a set of a dozen");
    let at: Vec<(u32, u32)> = set.brushes.iter().take(12).map(|b| (b.set, b.index)).collect();
    let done = std::sync::atomic::AtomicBool::new(false);
    let mut picks = Vec::new();
    let t = Instant::now();
    std::thread::scope(|scope| {
        for part in at.chunks(at.len().div_ceil(3)) {
            let s = &s;
            scope.spawn(move || {
                for &(set, index) in part {
                    drop(s.brush_preview(set, index, 530, 162));
                }
            });
        }
        let s = &s;
        let done = &done;
        let at = &at;
        let picks = &mut picks;
        scope.spawn(move || {
            let mut i = 0;
            while !done.load(std::sync::atomic::Ordering::Relaxed) && i < 40 {
                let (set, index) = at[i % at.len()];
                let ((), t) = ms(|| {
                    s.select_brush(set, index);
                    drop(s.current_brush());
                    drop(s.info());
                });
                picks.push(t);
                i += 1;
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        });
        // (the rows' threads end first)
    });
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    println!("12 rows filled in {:.0} ms; {}", t.elapsed().as_secs_f64() * 1000.0, summary("choice meanwhile", &picks));
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What each stock brush's first choice sets going off the app's thread (its pictures drawn, its
/// big pictures made, as the app makes them): how long until it is done.
#[test]
#[ignore]
fn choosing_every_stock_brush_the_first_time_draws() {
    crate::big_pictures::ASIDE.set(true);
    let dir = folder("first");
    let s = CanvasSession::new(64, 64);
    s.open_brushes(dir.to_string_lossy().into_owned());
    let sets = s.brush_library();
    let (mut work, mut small, mut big) = (Vec::new(), Vec::new(), Vec::new());
    let mut named = Vec::new();
    let t0 = Instant::now();
    for b in sets.iter().flat_map(|set| set.brushes.iter()) {
        let t = Instant::now();
        assert!(s.select_brush(b.set, b.index));
        let brush = s.shared.lock().library[b.set as usize].brushes[b.index as usize].clone();
        crate::brushes::draw_pictures(&brush);
        let drawn = t.elapsed().as_secs_f64() * 1000.0;
        crate::big_pictures::wait_for_big_pictures(std::time::Duration::from_secs(120));
        let took = t.elapsed().as_secs_f64() * 1000.0;
        work.push(took);
        small.push(drawn);
        big.push(took - drawn);
        let at = s.info().size;
        let wanted_now = crate::big_pictures::reached_at(&brush, at).len();
        named.push((took, b.name.clone(), s.big_picture_sides(b.set, b.index), wanted_now));
    }
    named.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("{} brushes chosen in {:.0} ms", work.len(), t0.elapsed().as_secs_f64() * 1000.0);
    println!("{}", summary("first choice's pictures", &work));
    println!("{}", summary("  its pictures drawn", &small));
    println!("{}", summary("  its big pictures made", &big));
    // the big pictures the first choices make, each once: as far as each brush's most size reaches,
    // as they were made, and as far as the size it starts at does
    let (mut most, mut start) = (std::collections::HashMap::new(), std::collections::HashMap::new());
    {
        let st = s.shared.lock();
        for brush in st.library.iter().flat_map(|set| &set.brushes) {
            let at = crate::starting_sliders_of(brush, crate::ToolKind::Paint).size;
            most.extend(crate::big_pictures::reached_by(brush).into_iter().map(|b| (b.id, b.side)));
            start.extend(crate::big_pictures::reached_at(brush, at).into_iter().map(|b| (b.id, b.side)));
        }
    }
    let mpx = |m: &std::collections::HashMap<u64, u32>| m.values().map(|&s| u64::from(s).pow(2)).sum::<u64>() >> 20;
    println!(
        "big pictures the first choices make: {} ({} Mpx) as far as their most sizes reach, {} ({} Mpx) as far as \
         the sizes they start at do",
        most.len(),
        mpx(&most),
        start.len(),
        mpx(&start)
    );
    let reach_now = named.iter().filter(|n| n.3 > 0).count();
    let reach_most = named.iter().filter(|n| !n.2.is_empty()).count();
    println!("brushes reading big pictures at their most size {reach_most}, at the size they open at {reach_now}");
    for (took, name, sides, now) in named.iter().take(12) {
        println!("  {took:.0} ms {name} {sides:?} (at its size now: {now})");
    }
    crate::big_pictures::ASIDE.set(false);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The big pictures made in `dir`'s folder for them (one file each).
fn big_pictures_made(dir: &std::path::Path) -> usize {
    let folder = dir.join(format!("big-pictures-{}", crate::big_pictures::KEY));
    std::fs::read_dir(folder).map_or(0, |files| files.flatten().count())
}

/// Waits for the big pictures asked for to be made: their thread given a moment to begin.
fn pictures_settle() {
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(crate::big_pictures::wait_for_big_pictures(std::time::Duration::from_secs(180)));
}

/// #558: a brush chosen makes the big pictures it reaches at the size it is at, not all those it
/// would reach at its most size (a first choice of many of the stock brushes kept every core busy
/// for a second or more, the library stuttering meanwhile); the size slider moved up to where it
/// reaches them makes them, ready for a stroke there.
#[test]
fn a_brush_chosen_makes_only_the_big_pictures_its_size_reaches() {
    crate::big_pictures::ASIDE.set(true);
    let dir = folder("bigs");
    let s = CanvasSession::new(64, 64);
    s.open_brushes(dir.to_string_lossy().into_owned());
    // a stock brush reaching big pictures at its most size, but none at the size it starts at
    let found = s.brush_library().iter().flat_map(|set| set.brushes.clone()).find(|b| {
        let st = s.shared.lock();
        let Some(brush) = st.library.get(b.set as usize).and_then(|set| set.brushes.get(b.index as usize)) else {
            return false;
        };
        let start = crate::starting_sliders_of(brush, crate::ToolKind::Paint).size;
        !crate::big_pictures::reached_by(brush).is_empty() && crate::big_pictures::reached_at(brush, start).is_empty()
    });
    let b = found.expect("a stock brush reaching big pictures only past the size it starts at");
    let most = s.big_picture_sides(b.set, b.index).len();
    assert!(s.select_brush(b.set, b.index));
    pictures_settle();
    let at_choice = big_pictures_made(&dir);
    // its size up to the most: those it reaches there made
    s.set_brush_size(1.0);
    pictures_settle();
    let at_most = big_pictures_made(&dir);
    println!(
        "{}: {most} big pictures at its most size; made at its choice {at_choice}, at its most size {at_most}",
        b.name
    );
    crate::big_pictures::ASIDE.set(false);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(at_choice, 0, "made at its choice, at a size reaching none");
    assert_eq!(at_most, most, "made once its size reached them");
}
