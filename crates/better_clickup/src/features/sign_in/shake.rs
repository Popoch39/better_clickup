//! The shake of a field whose value was refused: left, right, left, right, then still, as the
//! design's `sh` keyframes. Pure arithmetic, sampled once a frame.

/// How far the field swings to each side, in logical pixels.
const SWING: f32 = 6.;
/// The keyframes of the shake: at each share of its time, how far it stands, as a share of the
/// swing.
const KEYFRAMES: [(f32, f32); 6] = [
    (0., 0.),
    (0.2, -1.),
    (0.4, 1.),
    (0.6, -1.),
    (0.8, 1.),
    (1., 0.),
];

/// How far the field stands from its place at `progress` of the shake, from 0 to 1, in logical
/// pixels: negative to the left.
pub(super) fn shake_offset(progress: f32) -> f32 {
    let progress = progress.clamp(0., 1.);
    let swing = KEYFRAMES
        .windows(2)
        .find(|pair| progress <= pair[1].0)
        .map_or(0., |pair| {
            let ((start, from), (end, to)) = (pair[0], pair[1]);
            from + (to - from) * (progress - start) / (end - start)
        });
    SWING * swing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_and_ends_in_place() {
        assert_eq!((shake_offset(0.), shake_offset(1.)), (0., 0.));
    }

    #[test]
    fn swings_left_first() {
        assert_eq!(shake_offset(0.2), -SWING);
    }

    #[test]
    fn swings_right_next() {
        assert_eq!(shake_offset(0.4), SWING);
    }

    #[test]
    fn passes_through_its_place_between_swings() {
        assert!(shake_offset(0.3).abs() < 1e-4);
    }
}
