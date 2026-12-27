//! Single-pointer taps in physical pixels. A drag or cancellation never selects a stitch.
#[derive(Default)]
pub struct TapTracker {
    active: Option<(u64, [f64; 2], bool)>,
}

impl TapTracker {
    pub fn start(&mut self, id: u64, position: [f64; 2]) {
        if self.active.is_none() {
            self.active = Some((id, position, false));
        }
    }

    pub fn moved(&mut self, id: u64, position: [f64; 2], slop: f64) {
        if let Some((active, start, cancelled)) = &mut self.active {
            if *active == id && (position[0] - start[0]).hypot(position[1] - start[1]) > slop {
                *cancelled = true;
            }
        }
    }

    pub fn end(&mut self, id: u64, position: [f64; 2], slop: f64) -> Option<[f64; 2]> {
        self.moved(id, position, slop);
        if self
            .active
            .as_ref()
            .is_some_and(|(active, _, _)| *active == id)
        {
            let (_, _, cancelled) = self.active.take()?;
            return (!cancelled).then_some(position);
        }
        None
    }

    pub fn cancel(&mut self, id: u64) {
        if self
            .active
            .as_ref()
            .is_some_and(|(active, _, _)| *active == id)
        {
            self.clear();
        }
    }

    pub fn clear(&mut self) {
        self.active = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tap_ignores_other_fingers_and_fires_once() {
        let mut taps = TapTracker::default();
        taps.start(1, [10., 10.]);
        taps.start(2, [20., 20.]);
        assert_eq!(taps.end(2, [20., 20.], 12.), None);
        assert_eq!(taps.end(1, [12., 11.], 12.), Some([12., 11.]));
        assert_eq!(taps.end(1, [12., 11.], 12.), None);
    }

    #[test]
    fn drag_and_cancel_do_not_tap() {
        let mut taps = TapTracker::default();
        taps.start(1, [0., 0.]);
        taps.moved(1, [30., 0.], 12.);
        assert_eq!(taps.end(1, [0., 0.], 12.), None);
        taps.start(3, [0., 0.]);
        taps.cancel(3);
        assert_eq!(taps.end(3, [0., 0.], 12.), None);
    }
}
