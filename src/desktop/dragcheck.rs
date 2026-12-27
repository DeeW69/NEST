//! Checks on a drag of desktop icons started from the NEST layer (A2).
//!
//! During a drag OLE reports the pointer to the drop target under it at
//! every move and on a timer. Every point reported to a NEST target (the
//! layer or a container) is recorded with the time and the target. Before
//! a drop is carried out, the trace is checked: a pointer that jumps across
//! the screen and back, or that is already far away at the first report,
//! is not a hand on a mouse. It is another program, or a virtual machine's
//! pointer integration, moving the cursor during the drag (campaign
//! PC-CLI01: nine alternating entries on a container in 750 ms, then a drop
//! 1 500 px away on the layer, which threw the icon to the bottom right).
//! Such a drop is cancelled: nothing moves, nothing is added, the icon
//! keeps its place.
//!
//! Everything here is pure and unit tested.

/// NEST drop target a point was reported to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Layer,
    Container(u64),
}

/// One point reported during the drag (screen pixels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub ms: u64,
    pub x: i32,
    pub y: i32,
    pub target: Target,
}

/// Smallest distance (pixels) counted as a jump on a display of diagonal
/// `diag`: a third of it, at least 300 px.
pub fn jump_threshold(diag: f64) -> f64 {
    (diag / 3.0).max(300.0)
}

fn dist(a: (i32, i32), b: (i32, i32)) -> f64 {
    let dx = (a.0 - b.0) as f64;
    let dy = (a.1 - b.1) as f64;
    (dx * dx + dy * dy).sqrt()
}

/// Why the trace is not a plain mouse drag, or `None` when it is.
///
/// * The first point is already a jump away from where the button went
///   down (`origin`, at time 0, when known: not for automation drops):
///   the cursor was moved by something else.
/// * Two jumps in opposite directions less than a second apart: the
///   cursor is being pulled back and forth.
pub fn conflict(origin: Option<(i32, i32)>, samples: &[Sample], diag: f64) -> Option<String> {
    let big = jump_threshold(diag);
    let first = samples.first()?;
    if let Some(origin) = origin {
        let d0 = dist(origin, (first.x, first.y));
        if d0 > big && first.ms < 1500 {
            return Some(format!(
                "first point ({}, {}) is {d0:.0} px from the press point ({}, {})",
                first.x, first.y, origin.0, origin.1
            ));
        }
    }
    let jumps: Vec<(u64, f64, f64)> = samples
        .windows(2)
        .filter_map(|w| {
            let (a, b) = (w[0], w[1]);
            let d = dist((a.x, a.y), (b.x, b.y));
            (d > big).then_some((b.ms, (b.x - a.x) as f64, (b.y - a.y) as f64))
        })
        .collect();
    for (i, a) in jumps.iter().enumerate() {
        for b in &jumps[i + 1..] {
            if b.0.saturating_sub(a.0) <= 1000 && a.1 * b.1 + a.2 * b.2 < 0.0 {
                return Some(format!(
                    "pointer jumped back and forth ({} jump(s) over {:.0} px)",
                    jumps.len(),
                    big
                ));
            }
        }
    }
    None
}

/// One line for the log: targets in order, compressed (`L×3 C1×9 L×1`).
pub fn summary(samples: &[Sample]) -> String {
    let mut out: Vec<(Target, usize)> = Vec::new();
    for s in samples {
        match out.last_mut() {
            Some((t, n)) if *t == s.target => *n += 1,
            _ => out.push((s.target, 1)),
        }
    }
    out.iter()
        .map(|(t, n)| match t {
            Target::Layer => format!("L×{n}"),
            Target::Container(id) => format!("C{id}×{n}"),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(ms: u64, x: i32, y: i32, target: Target) -> Sample {
        Sample { ms, x, y, target }
    }

    const DIAG: f64 = 1986.0; // 1713 × 1006

    #[test]
    fn plain_drag_onto_a_container_is_accepted() {
        let mut v = Vec::new();
        for i in 1..=30 {
            let t = if i < 10 {
                Target::Layer
            } else {
                Target::Container(1)
            };
            v.push(s(
                i * 15,
                43 + 256 * i as i32 / 30,
                128 + 164 * i as i32 / 30,
                t,
            ));
        }
        assert_eq!(conflict(Some((43, 128)), &v, DIAG), None);
        assert_eq!(summary(&v), "L×9 C1×21");
    }

    #[test]
    fn fast_flick_across_the_screen_is_accepted() {
        // One long jump (coalesced mouse messages), no return.
        let v = [
            s(10, 60, 100, Target::Layer),
            s(20, 900, 600, Target::Layer),
            s(30, 950, 620, Target::Layer),
        ];
        assert_eq!(conflict(Some((50, 100)), &v, DIAG), None);
    }

    #[test]
    fn pointer_pulled_back_and_forth_is_refused() {
        // Campaign PC-CLI01 T20: the driver moves to GAMING, the VM's
        // pointer integration puts the cursor back at (1706, 816).
        let mut v = Vec::new();
        for i in 0..9u64 {
            v.push(s(300 + i * 80, 299, 292, Target::Container(1)));
            v.push(s(340 + i * 80, 1706, 816, Target::Layer));
        }
        let why = conflict(Some((43, 128)), &v, DIAG).expect("conflict");
        assert!(why.contains("back and forth"), "{why}");
        assert_eq!(summary(&v[..4]), "C1×1 L×1 C1×1 L×1");
    }

    #[test]
    fn cursor_already_far_away_at_the_first_report_is_refused() {
        // Phantom move: a click became a drag because the cursor jumped.
        let v = [
            s(40, 200, 400, Target::Layer),
            s(60, 200, 400, Target::Layer),
        ];
        let why = conflict(Some((50, 100)), &v[..], 1000.0).map(|w| w.contains("first point"));
        // 335 px on a 1000 px diagonal: threshold 333 px.
        assert_eq!(why, Some(true));
        assert_eq!(conflict(Some((190, 390)), &v, 1000.0), None);
        // Automation drop (no press point): only the path counts.
        assert_eq!(conflict(None, &v, 1000.0), None);
    }

    #[test]
    fn opposite_jumps_far_apart_in_time_are_accepted() {
        let v = [
            s(10, 100, 100, Target::Layer),
            s(20, 1500, 100, Target::Layer),
            s(3000, 100, 100, Target::Layer),
        ];
        assert_eq!(conflict(Some((100, 100)), &v, DIAG), None);
        assert_eq!(conflict(Some((100, 100)), &[], DIAG), None);
    }

    #[test]
    fn threshold_scales_with_the_display() {
        assert_eq!(jump_threshold(600.0), 300.0);
        assert!((jump_threshold(4406.0) - 1468.7).abs() < 1.0);
    }
}
