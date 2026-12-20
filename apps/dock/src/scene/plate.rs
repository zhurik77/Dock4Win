/// Final window coordinates, including the edge transform and any pixel snapping.
#[derive(Clone, Copy)]
pub(crate) struct Plate {
    pub(crate) origin: (f32, f32),
    pub(crate) size: (f32, f32),
}

impl Plate {
    pub(crate) fn moved(self, previous: Option<Self>) -> bool {
        previous.is_none_or(|old| old.origin != self.origin)
    }

    pub(crate) fn resized(self, previous: Option<Self>) -> bool {
        previous.is_none_or(|old| old.size != self.size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plate(x: f32, y: f32, width: f32, height: f32) -> Plate {
        Plate {
            origin: (x, y),
            size: (width, height),
        }
    }

    #[test]
    fn initial_frame_sets_everything_and_idle_frames_set_nothing() {
        let current = plate(0., 0., 512., 64.);
        assert!(current.moved(None));
        assert!(current.resized(None));
        assert!(!current.moved(Some(current)));
        assert!(!current.resized(Some(current)));
    }

    #[test]
    fn fractional_movement_needs_no_new_clip_or_rim() {
        let last = Some(plate(24., 8., 512., 64.));
        for current in [plate(24.125, 8., 512., 64.), plate(24., 7.5, 512., 64.)] {
            assert!(current.moved(last));
            assert!(!current.resized(last));
        }
    }

    #[test]
    fn changes_on_either_edge_update_only_affected_parts() {
        let last = Some(plate(24., 8., 512., 64.));
        for current in [plate(24., 8., 513., 64.), plate(24., 8., 512., 66.)] {
            assert!(!current.moved(last));
            assert!(current.resized(last));
        }
        let rotated = plate(8., 24., 64., 512.);
        assert!(rotated.moved(last));
        assert!(rotated.resized(last));
    }
}
