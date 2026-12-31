//! Rates how hard a `dance-single` chart is, from where and when each foot lands.
//!
//! The formula is that of itg-3d-dancing-bot by ambisinister (MIT), with weights for the feet that `rssp` works out. See `README.md`.

/// The left panel, in [`Landing::panels`].
pub const LEFT: u8 = 1;
/// The down panel.
pub const DOWN: u8 = 1 << 1;
/// The up panel.
pub const UP: u8 = 1 << 2;
/// The right panel.
pub const RIGHT: u8 = 1 << 3;

/// How much each number of [`measure`] counts. `fit/fit.py` makes all numbers down to `BEND_START`.
const WEIGHTS: [f64; MEASURES] = [1.0, 0.257_42, 2.395_69, 2.951_95];
/// How much the hardest seconds count, and the tiredness for each of `FADES`.
const BUSIEST_EXPONENT: f64 = 0.292_57;
const FADE_EXPONENTS: [f64; 2] = [0.901_13, 0.428_99];
const OFFSET: f64 = 9.585_21;
/// Hard charts get harder faster than the levels say, from here on.
const BEND: f64 = 0.441_08;
const BEND_START: f64 = 2.601_80;

/// The hardest part is this long.
const BUSIEST_SECONDS: usize = 4;
/// Longer charts are a mistake in the simfile, such as a tempo near zero.
const LONGEST_SECONDS: f64 = 24.0 * 60.0 * 60.0;
/// How long it takes until most of the tiredness is gone, in seconds.
const FADES: [f64; 2] = [60.0, 600.0];
/// How many numbers [`measure`] has for each second.
const MEASURES: usize = 4;
/// Landings that are closer together are one step, such as a jump.
const SAME_STEP_SECONDS: f64 = 0.02;

/// A foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foot {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// A foot comes down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landing {
    /// When.
    pub seconds: f64,
    /// Which foot.
    pub foot: Foot,
    /// On which panels: one, or two next to each other.
    pub panels: u8,
}

/// The level that a chart plays like. `None` for less than two landings, if they are not in the order of time, or if they last for more than a day.
#[must_use]
pub fn rate(landings: &[Landing]) -> Option<f64> {
    let seconds = measure(landings)?;
    let efforts = seconds.iter().map(|measures| {
        let weighted = measures.iter().zip(WEIGHTS);
        weighted.map(|(measure, weight)| measure * weight).sum()
    });
    let efforts = efforts.collect::<Vec<f64>>();
    let mut level = BUSIEST_EXPONENT * logarithm(busiest(&efforts));
    for (fade, exponent) in FADES.into_iter().zip(FADE_EXPONENTS) {
        level += exponent * logarithm(most_tired(&efforts, fade));
    }
    Some(OFFSET + level + BEND * (level - BEND_START).max(0.0).powi(2))
}

/// Four numbers for each second of the chart. They grow with the speed, and a landing at the speed of 16 steps in a measure at
/// 150 BPM adds 1:
///
/// 1. how soon a foot lands again;
/// 2. how far it goes to the front or the back, and how soon;
/// 3. landings on two panels;
/// 4. landings on a panel where the other foot was.
///
/// `None` as for [`rate`].
#[must_use]
pub fn measure(landings: &[Landing]) -> Option<Vec<[f64; MEASURES]>> {
    let [first, .., last] = landings else {
        return None;
    };
    let length = last.seconds - first.seconds;
    // A time that is not a number is not in order.
    let is_sorted = landings.is_sorted_by(|a, b| a.seconds <= b.seconds);
    if !is_sorted || !(0.0..=LONGEST_SECONDS).contains(&length) {
        return None;
    }
    let mut seconds = vec![[0.0; MEASURES]; second(length) + 1];
    let mut before: [Option<&Landing>; 2] = [None, None];
    let mut step = f64::NEG_INFINITY;
    let mut step_before = f64::NEG_INFINITY;
    for landing in landings {
        if landing.seconds - step > SAME_STEP_SECONDS {
            step_before = step;
            step = landing.seconds;
        }
        let (same, other) = match landing.foot {
            Foot::Left => (before[0], before[1]),
            Foot::Right => (before[1], before[0]),
        };
        let foot_speed = 0.2 / same.map_or(2.0, |same| pause(landing.seconds - same.seconds));
        let step_speed = 0.1 / pause(landing.seconds - step_before);
        let way = same.map_or(0.0, |same| front(landing.panels) - front(same.panels));

        let measures = &mut seconds[second(landing.seconds - first.seconds)];
        measures[0] += foot_speed.powi(3);
        measures[1] += (way * foot_speed).powi(2);
        if landing.panels.count_ones() > 1 {
            measures[2] += step_speed;
        }
        if other.is_some_and(|other| other.panels & landing.panels != 0) {
            measures[3] += step_speed.powi(2);
        }
        before[usize::from(landing.foot == Foot::Right)] = Some(landing);
    }
    Some(seconds)
}

/// The time between two steps, in the limits where it makes a difference.
fn pause(seconds: f64) -> f64 {
    seconds.clamp(0.05, 2.0)
}

/// How far to the front the middle of these panels is, in panels from the middle of the pad.
fn front(panels: u8) -> f64 {
    let up = f64::from(u8::from(panels & UP != 0));
    let down = f64::from(u8::from(panels & DOWN != 0));
    (up - down) / f64::from(panels.count_ones().max(1))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a time after the first landing, in whole seconds"
)]
fn second(seconds: f64) -> usize {
    seconds as usize
}

/// The mean effort of the hardest seconds in a row.
#[expect(
    clippy::cast_precision_loss,
    reason = "it is `BUSIEST_SECONDS` at most"
)]
fn busiest(efforts: &[f64]) -> f64 {
    let length = BUSIEST_SECONDS.min(efforts.len());
    let parts = efforts.windows(length);
    let sums = parts.map(|part| part.iter().sum::<f64>());
    sums.fold(0.0, f64::max) / length as f64
}

/// The highest tiredness. Each second adds to it, and it fades all the time.
fn most_tired(efforts: &[f64], fade: f64) -> f64 {
    let kept = (-1.0 / fade).exp();
    let mut tiredness = 0.0;
    let mut most = 0.0_f64;
    for effort in efforts {
        tiredness = tiredness * kept + effort / fade;
        most = most.max(tiredness);
    }
    most
}

/// A chart without effort is as easy as can be, and not minus infinity.
fn logarithm(effort: f64) -> f64 {
    effort.max(1e-9).ln()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The feet of some steps, and what comes out of the original JavaScript with our weights, with a step each 0.125 and each 0.25 seconds.
    type Pattern = (&'static str, &'static [&'static [(Foot, u8)]], [f64; 2]);

    const PATTERNS: &[Pattern] = &[
        (
            "stream",
            &[
                &[(Foot::Left, LEFT)],
                &[(Foot::Right, DOWN)],
                &[(Foot::Left, UP)],
                &[(Foot::Right, RIGHT)],
            ],
            [10.907_480, 7.321_841],
        ),
        (
            "crossovers",
            &[
                &[(Foot::Left, LEFT)],
                &[(Foot::Right, DOWN)],
                &[(Foot::Left, RIGHT)],
                &[(Foot::Right, UP)],
            ],
            [11.261_036, 7.858_012],
        ),
        (
            "footswitches",
            &[
                &[(Foot::Left, LEFT)],
                &[(Foot::Right, DOWN)],
                &[(Foot::Left, DOWN)],
                &[(Foot::Right, RIGHT)],
            ],
            [11.768_139, 8.544_578],
        ),
        (
            "brackets",
            &[&[(Foot::Left, LEFT | DOWN)], &[(Foot::Right, UP | RIGHT)]],
            [13.261_634, 11.013_367],
        ),
        (
            "jacks",
            &[
                &[(Foot::Left, LEFT)],
                &[(Foot::Left, LEFT)],
                &[(Foot::Right, RIGHT)],
                &[(Foot::Right, RIGHT)],
            ],
            [12.915_309, 8.826_721],
        ),
        (
            "jumps",
            &[
                &[(Foot::Left, LEFT), (Foot::Right, RIGHT)],
                &[(Foot::Left, DOWN), (Foot::Right, UP)],
            ],
            [19.196_396, 11.468_715],
        ),
    ];

    fn landings(steps: &[&[(Foot, u8)]], gap: f64, count: u32) -> Vec<Landing> {
        let steps = steps.iter().cycle().zip(0..count);
        let landings = steps.flat_map(|(feet, place)| {
            feet.iter().map(move |&(foot, panels)| Landing {
                seconds: 10.0 + f64::from(place) * gap,
                foot,
                panels,
            })
        });
        landings.collect()
    }

    #[test]
    fn the_formula_is_that_of_the_original() {
        for (name, steps, expected) in PATTERNS {
            for (gap, expected) in [0.125, 0.25].into_iter().zip(expected) {
                let rating = rate(&landings(steps, gap, 480)).unwrap();
                assert!((rating - expected).abs() < 0.001, "{name} {gap}: {rating}");
            }
        }
    }

    #[test]
    fn faster_is_harder_and_longer_is_not_easier() {
        for (name, steps, _) in PATTERNS {
            let rating = |gap, count| rate(&landings(steps, gap, count)).unwrap();
            assert!(rating(0.125, 480) > rating(0.15, 480), "{name}");
            assert!(rating(0.125, 960) >= rating(0.125, 480), "{name}");
        }
    }

    #[test]
    fn a_mirrored_chart_is_as_hard() {
        // Without the jumps: the original looks at the left foot first.
        for (name, steps, _) in &PATTERNS[..5] {
            let landings = landings(steps, 0.125, 480);
            let mirrored = landings.iter().map(|landing| Landing {
                foot: match landing.foot {
                    Foot::Left => Foot::Right,
                    Foot::Right => Foot::Left,
                },
                panels: landing.panels.reverse_bits() >> 4,
                ..*landing
            });
            let mirrored = rate(&mirrored.collect::<Vec<_>>()).unwrap();
            assert!((mirrored - rate(&landings).unwrap()).abs() < 1e-9, "{name}");
        }
    }

    #[test]
    fn odd_charts_have_no_rating() {
        let at = |seconds| Landing {
            seconds,
            foot: Foot::Left,
            panels: LEFT,
        };
        assert_eq!(rate(&[]), None);
        assert_eq!(rate(&[at(1.0)]), None);
        assert_eq!(rate(&[at(2.0), at(1.0)]), None);
        assert_eq!(rate(&[at(0.0), at(f64::NAN)]), None);
        assert_eq!(rate(&[at(0.0), at(f64::INFINITY)]), None);
        assert_eq!(rate(&[at(0.0), at(1e12)]), None);
        assert!(rate(&[at(0.0), at(0.0)]).unwrap().is_finite());
    }
}
