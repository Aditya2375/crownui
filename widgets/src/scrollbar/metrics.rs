/// The shortest a thumb gets, so a very long list still leaves something to grab.
pub(super) const MIN_THUMB: f32 = 32.0;

/// One axis of a scroll container: the visible length, the content length and the length of
/// the track the thumb rides on, all in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Bar {
    pub(super) viewport: f32,
    pub(super) content: f32,
    pub(super) track: f32,
}

impl Bar {
    /// Content further than half a pixel past the viewport counts as overflowing.
    pub(super) fn overflows(self) -> bool {
        self.viewport > 0.0 && self.content - self.viewport > 0.5
    }

    fn scrollable(self) -> f32 {
        (self.content - self.viewport).max(0.0)
    }

    /// The thumb's length: the track in the ratio of the visible area to the content.
    pub(super) fn thumb_length(self) -> f32 {
        if self.content <= 0.0 {
            return self.track.max(0.0);
        }
        let track = self.track.max(0.0);
        (track * self.viewport / self.content).clamp(MIN_THUMB.min(track), track)
    }

    fn travel(self) -> f32 {
        (self.track - self.thumb_length()).max(0.0)
    }

    /// Where the thumb starts along the track for a scroll `offset`.
    pub(super) fn thumb_position(self, offset: f32) -> f32 {
        let scrollable = self.scrollable();
        if scrollable <= 0.0 {
            return 0.0;
        }
        (offset / scrollable).clamp(0.0, 1.0) * self.travel()
    }

    /// The scroll offset that puts the thumb's start at `position` along the track.
    pub(super) fn offset_for_position(self, position: f32) -> f32 {
        let travel = self.travel();
        if travel <= 0.0 {
            return 0.0;
        }
        (position / travel).clamp(0.0, 1.0) * self.scrollable()
    }

    /// The offset after pressing the track at `press` (along the track): a page toward it when
    /// it is off the thumb, unchanged when it is on it.
    pub(super) fn after_track_press(self, offset: f32, press: f32) -> f32 {
        let start = self.thumb_position(offset);
        let target = if press < start {
            offset - self.viewport
        } else if press > start + self.thumb_length() {
            offset + self.viewport
        } else {
            offset
        };
        target.clamp(0.0, self.scrollable())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: Bar = Bar {
        viewport: 100.0,
        content: 400.0,
        track: 96.0,
    };

    #[test]
    fn the_thumb_is_the_visible_share_of_the_track() {
        assert_eq!(
            BAR.thumb_length(),
            MIN_THUMB,
            "a quarter of the track is under the minimum"
        );
        let half = Bar {
            content: 200.0,
            ..BAR
        };
        assert_eq!(half.thumb_length(), 48.0);
        let third = Bar {
            content: 150.0,
            ..BAR
        };
        assert_eq!(third.thumb_length(), 64.0);
    }

    #[test]
    fn a_very_long_content_keeps_a_grabbable_thumb() {
        let huge = Bar {
            content: 1.0e6,
            ..BAR
        };
        assert_eq!(huge.thumb_length(), MIN_THUMB);
    }

    #[test]
    fn a_short_track_never_gets_a_longer_thumb_than_itself() {
        let tiny = Bar {
            viewport: 20.0,
            content: 400.0,
            track: 16.0,
        };
        assert_eq!(tiny.thumb_length(), 16.0);
    }

    #[test]
    fn the_thumb_follows_the_offset_from_one_end_to_the_other() {
        let travel = BAR.track - BAR.thumb_length();
        assert_eq!(BAR.thumb_position(0.0), 0.0);
        assert_eq!(BAR.thumb_position(300.0), travel);
        assert_eq!(BAR.thumb_position(150.0), travel / 2.0);
        assert_eq!(BAR.thumb_position(-20.0), 0.0);
        assert_eq!(BAR.thumb_position(900.0), travel);
    }

    #[test]
    fn dragging_the_thumb_inverts_the_position() {
        for offset in [0.0, 37.0, 150.0, 300.0] {
            let back = BAR.offset_for_position(BAR.thumb_position(offset));
            assert!((back - offset).abs() < 1e-3, "{offset} -> {back}");
        }
        assert_eq!(BAR.offset_for_position(-50.0), 0.0);
        assert_eq!(BAR.offset_for_position(1000.0), 300.0);
    }

    #[test]
    fn a_press_beyond_the_thumb_moves_one_page_toward_it() {
        let length = BAR.thumb_length();
        assert_eq!(BAR.after_track_press(0.0, length + 5.0), 100.0);
        assert_eq!(
            BAR.after_track_press(250.0, 95.0),
            300.0,
            "clamped to the end"
        );
        let down = BAR.thumb_position(200.0);
        assert_eq!(BAR.after_track_press(200.0, down - 1.0), 100.0);
        assert_eq!(BAR.after_track_press(0.0, length - 1.0), 0.0);
    }

    #[test]
    fn only_real_overflow_counts() {
        assert!(BAR.overflows());
        assert!(
            !Bar {
                content: 100.4,
                ..BAR
            }
            .overflows()
        );
        assert!(
            !Bar {
                viewport: 0.0,
                ..BAR
            }
            .overflows()
        );
    }

    #[test]
    fn a_track_with_nothing_to_scroll_has_no_travel() {
        let fits = Bar {
            content: 100.0,
            ..BAR
        };
        assert_eq!(fits.thumb_position(10.0), 0.0);
        assert_eq!(fits.offset_for_position(10.0), 0.0);
    }
}
