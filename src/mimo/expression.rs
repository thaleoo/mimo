//! Expressions as continuous eye shapes.
//!
//! An expression is not a set of glyphs: it is a handful of numbers per eye
//! (size, lids, vertical offset). Springs interpolate those numbers, so every
//! change of mood is an animated transition.

/// The shape of one eye, relative to its base size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeShape {
    /// Width multiplier.
    pub width: f32,
    /// Height multiplier.
    pub height: f32,
    /// Fraction of the eye covered by the upper lid (0 = none).
    pub lid_top: f32,
    /// Slant of the upper lid: positive lowers it towards the nose
    /// (sly, determined), negative towards the temple (sad, sleepy).
    pub lid_tilt: f32,
    /// Upward arch cut from below, the "smiling eye" (0 = none).
    pub lid_bottom: f32,
    /// Vertical offset as a fraction of the eye's half height (down is +).
    pub offset_y: f32,
}

impl EyeShape {
    pub const OPEN: EyeShape = EyeShape::new(1.0, 1.0, 0.0, 0.0, 0.0, 0.0);

    const fn new(
        width: f32,
        height: f32,
        lid_top: f32,
        lid_tilt: f32,
        lid_bottom: f32,
        offset_y: f32,
    ) -> Self {
        Self {
            width,
            height,
            lid_top,
            lid_tilt,
            lid_bottom,
            offset_y,
        }
    }

    pub fn to_array(self) -> [f32; 6] {
        [
            self.width,
            self.height,
            self.lid_top,
            self.lid_tilt,
            self.lid_bottom,
            self.offset_y,
        ]
    }

    pub fn from_array([width, height, lid_top, lid_tilt, lid_bottom, offset_y]: [f32; 6]) -> Self {
        Self::new(width, height, lid_top, lid_tilt, lid_bottom, offset_y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expression {
    Neutral,
    Happy,
    Curious,
    Sleepy,
    Surprised,
    Confused,
    Excited,
    Mischievous,
}

impl Expression {
    pub const ALL: [Expression; 8] = [
        Expression::Neutral,
        Expression::Happy,
        Expression::Curious,
        Expression::Sleepy,
        Expression::Surprised,
        Expression::Confused,
        Expression::Excited,
        Expression::Mischievous,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Expression::Neutral => crate::lang::tr("calm", "tranquilo"),
            Expression::Happy => crate::lang::tr("happy", "feliz"),
            Expression::Curious => crate::lang::tr("curious", "curioso"),
            Expression::Sleepy => crate::lang::tr("sleepy", "con sueño"),
            Expression::Surprised => crate::lang::tr("surprised", "sorprendido"),
            Expression::Confused => crate::lang::tr("confused", "confundido"),
            Expression::Excited => crate::lang::tr("excited", "emocionado"),
            Expression::Mischievous => crate::lang::tr("mischievous", "pícaro"),
        }
    }

    pub fn next(self) -> Expression {
        let i = Self::ALL.iter().position(|&e| e == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Target shapes for `[left, right]` eyes.
    pub fn eyes(self) -> [EyeShape; 2] {
        use EyeShape as S;
        match self {
            Expression::Neutral => [S::OPEN, S::OPEN],
            Expression::Happy => {
                let eye = S::new(1.06, 0.96, 0.0, 0.0, 0.55, -0.06);
                [eye, eye]
            }
            Expression::Curious => [
                S::new(1.02, 1.14, 0.0, 0.0, 0.0, -0.1),
                S::new(0.94, 0.84, 0.24, -0.35, 0.0, 0.06),
            ],
            Expression::Sleepy => {
                let eye = S::new(1.05, 0.9, 0.5, -0.3, 0.0, 0.14);
                [eye, eye]
            }
            Expression::Surprised => {
                let eye = S::new(1.14, 1.24, 0.0, 0.0, 0.0, -0.12);
                [eye, eye]
            }
            Expression::Confused => [
                S::new(1.0, 1.06, 0.16, 0.6, 0.0, -0.08),
                S::new(0.9, 0.72, 0.3, -0.45, 0.14, 0.12),
            ],
            Expression::Excited => {
                let eye = S::new(1.12, 1.1, 0.0, 0.0, 0.42, -0.1);
                [eye, eye]
            }
            Expression::Mischievous => [
                S::new(1.0, 0.82, 0.4, 0.75, 0.22, 0.02),
                S::new(1.0, 0.86, 0.32, 0.65, 0.2, 0.0),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_cycles_through_every_expression() {
        let mut e = Expression::Neutral;
        for _ in 0..Expression::ALL.len() {
            e = e.next();
        }
        assert_eq!(e, Expression::Neutral);
    }

    #[test]
    fn shapes_round_trip_through_arrays() {
        for e in Expression::ALL {
            for eye in e.eyes() {
                assert_eq!(EyeShape::from_array(eye.to_array()), eye);
            }
        }
    }
}
