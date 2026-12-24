//! Integer weights in display space. Both endpoints already have a clean
//! frame outside the overlap. Use the N interior samples of a dissolve.
use super::plan::Mix;
use eirru_render::Frame;

/// Outgoing and incoming numerators and their shared denominator.
/// Any remaining weight belongs to black.
pub(super) fn weights(kind: Mix, offset: u32, frames: u32) -> (u32, u32, u32) {
    debug_assert!(offset < frames);
    match kind {
        Mix::Cut => unreachable!("cuts have no overlapping frames"),
        Mix::Dissolve => (frames - offset, offset + 1, frames + 1),
        Mix::FadeBlack => {
            // One black frame for odd durations, two for even durations.
            let mid = (frames - 1) / 2;
            (
                mid.saturating_sub(offset),
                mid.saturating_sub(frames - 1 - offset),
                mid + 1,
            )
        }
    }
}

pub(super) fn mix(
    out: &mut Frame,
    left: &Frame,
    right: &Frame,
    kind: Mix,
    offset: u32,
    frames: u32,
) {
    let (a, b, divisor) = weights(kind, offset, frames);
    for ((dest, old), new) in out
        .rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(left.rgba.as_chunks::<4>().0)
        .zip(right.rgba.as_chunks::<4>().0)
    {
        for c in 0..3 {
            dest[c] =
                ((u32::from(old[c]) * a + u32::from(new[c]) * b + divisor / 2) / divisor) as u8;
        }
        dest[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(rgb: [u8; 3]) -> Frame {
        Frame {
            width: 1,
            height: 1,
            samples: 1,
            row_pitch_bytes: 4,
            rgba: vec![rgb[0], rgb[1], rgb[2], 255],
        }
    }

    #[test]
    fn transitions_are_symmetric_opaque_and_do_not_repeat_endpoints() {
        let a = pixel([200, 0, 100]);
        let b = pixel([0, 200, 100]);
        let mut tmp = pixel([0; 3]);
        mix(&mut tmp, &a, &b, Mix::Dissolve, 0, 3);
        assert_eq!(tmp.rgba, [150, 50, 100, 255]);
        mix(&mut tmp, &a, &b, Mix::Dissolve, 0, 1);
        assert_eq!(tmp.rgba, [100, 100, 100, 255]);
        for n in [1, 2, 3, 4, 11, 12, 120] {
            for i in 0..n {
                mix(&mut tmp, &a, &b, Mix::FadeBlack, i, n);
                let value = tmp.rgba.clone();
                assert!(value[0] == 0 || value[1] == 0);
                assert_eq!(value[3], 255);
                mix(&mut tmp, &b, &a, Mix::FadeBlack, n - 1 - i, n);
                assert_eq!(value, tmp.rgba);
            }
            mix(&mut tmp, &a, &b, Mix::FadeBlack, n / 2, n);
            assert_eq!(tmp.rgba, [0, 0, 0, 255]);
        }
    }
}
