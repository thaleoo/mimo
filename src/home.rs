//! Home: MIMO's own room. Here it notices the pointer: it follows it with
//! its eyes, complains when poked, giggles when tickled, and gets dizzy when
//! dragged around and let go.

use crate::anim::{Spring, approach};
use crate::events::Pointer;
use crate::mimo::Mimo;
use crate::mimo::personality::Personality;
use crate::ui::eyes::Face;

/// How big MIMO is at home, as a fraction of the stage height.
const SIZE: f32 = 0.22;

#[derive(Default)]
pub struct Home {
    /// Where the face is pushed from the middle (while dragged, and as it
    /// springs back).
    offset: [Spring; 2],
    /// Pointer position relative to the face center when grabbed.
    grab: Option<(f32, f32)>,
    /// How far the face has been dragged since it was grabbed.
    dragged: f32,
    pointer: Option<(f32, f32)>,
    /// Seconds the pointer has been still.
    still: f32,
    /// Recent pointer travel over the eyes.
    tickle: f32,
}

impl Home {
    /// The face at home, for a stage of `size` pixels.
    pub fn face(&self, size: (f32, f32)) -> Face {
        let mut face = Face::fit(size.0, size.1, SIZE);
        face.center.0 += self.offset[0].value;
        face.center.1 += self.offset[1].value;
        face
    }

    pub fn update(&mut self, dt: f32) {
        for spring in &mut self.offset {
            // Loose and bouncy, like jelly.
            spring.update(dt, 120.0, 8.0);
        }
        self.tickle = approach(self.tickle, 0.0, 1.5, dt);
        self.still += dt;
    }

    pub fn on_mouse(
        &mut self,
        pointer: Pointer,
        at: (f32, f32),
        size: (f32, f32),
        mimo: &mut Mimo,
        personality: &mut Personality,
    ) {
        let face = self.face(size);
        let gaze = mimo.gaze();

        // A sleeping MIMO only stirs when something brushes past; a click
        // or a scroll wakes it up.
        if personality.is_asleep() && matches!(pointer, Pointer::Move | Pointer::Drag) {
            if face.near(at, 1.3) {
                personality.on_stir(mimo);
            }
            self.pointer = Some(at);
            return;
        }
        let was_asleep = personality.is_asleep();
        personality.on_input(mimo);
        if was_asleep {
            return;
        }

        match pointer {
            Pointer::Move => {
                if let Some(previous) = self.pointer
                    && face.eye_at(at, gaze).is_some()
                {
                    self.tickle += (at.0 - previous.0).hypot(at.1 - previous.1);
                    if self.tickle > face.half.0 * 12.0 {
                        self.tickle = 0.0;
                        personality.on_tickle(mimo);
                    }
                }
                let (gx, gy) = face.gaze_toward(at);
                if face.near(at, 1.8) {
                    // Close by: follow the pointer.
                    personality.look_now(mimo, gx, gy, 0.8);
                } else if self.still > 2.0 {
                    // Far away, but it just started moving: a curious glance.
                    personality.look_now(mimo, gx, gy, 1.0);
                }
                self.still = 0.0;
            }
            Pointer::Press => {
                if let Some(side) = face.eye_at(at, gaze) {
                    personality.on_poke(mimo, side);
                } else if face.near(at, 1.0) {
                    self.grab = Some((at.0 - face.center.0, at.1 - face.center.1));
                    self.dragged = 0.0;
                } else {
                    // Something happened over there.
                    let (gx, gy) = face.gaze_toward(at);
                    personality.look_now(mimo, gx, gy, 1.2);
                    mimo.squash(-0.2);
                }
            }
            Pointer::Drag => {
                if let Some(grab) = self.grab {
                    let base = Face::fit(size.0, size.1, SIZE);
                    let (w, h) = base.extent();
                    let max = ((size.0 - w) / 2.0).max(0.0);
                    let max_y = ((size.1 - h) / 2.0).max(0.0);
                    let target = (
                        (at.0 - grab.0 - base.center.0).clamp(-max, max),
                        (at.1 - grab.1 - base.center.1).clamp(-max_y, max_y),
                    );
                    if let Some(previous) = self.pointer {
                        self.dragged += (at.0 - previous.0).hypot(at.1 - previous.1);
                    }
                    self.offset[0].target = target.0;
                    self.offset[1].target = target.1;
                }
            }
            Pointer::Release => {
                if self.grab.take().is_some() {
                    self.offset[0].target = 0.0;
                    self.offset[1].target = 0.0;
                    if self.dragged > face.half.0 * 2.0 {
                        personality.on_dizzy(mimo);
                    }
                }
            }
            Pointer::ScrollUp | Pointer::ScrollDown => {
                // A scroll over MIMO is a little rub.
                if face.near(at, 1.2) {
                    personality.on_pet(mimo);
                }
            }
        }
        self.pointer = Some(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mimo::{Expression, LEFT};

    const SIZE_PX: (f32, f32) = (80.0, 44.0);

    fn setup() -> (Home, Mimo, Personality) {
        (Home::default(), Mimo::default(), Personality::default())
    }

    fn tick(home: &mut Home, mimo: &mut Mimo, p: &mut Personality, seconds: f32) {
        for _ in 0..(seconds * 30.0) as usize {
            p.update(1.0 / 30.0, mimo);
            home.update(1.0 / 30.0);
            mimo.update(1.0 / 30.0);
        }
    }

    #[test]
    fn clicking_an_eye_shuts_it() {
        let (mut home, mut mimo, mut p) = setup();
        let eye = home.face(SIZE_PX).eye_center(LEFT, (0.0, 0.0));
        home.on_mouse(Pointer::Press, eye, SIZE_PX, &mut mimo, &mut p);
        tick(&mut home, &mut mimo, &mut p, 0.2);
        assert!(mimo.closure(LEFT) > 0.9);
        assert_eq!(p.words(), Some("hey!"));
    }

    #[test]
    fn eyes_follow_a_nearby_pointer() {
        let (mut home, mut mimo, mut p) = setup();
        let face = home.face(SIZE_PX);
        let right_of_face = (face.center.0 + face.extent().0 / 2.0 + 2.0, face.center.1);
        home.on_mouse(Pointer::Move, right_of_face, SIZE_PX, &mut mimo, &mut p);
        tick(&mut home, &mut mimo, &mut p, 0.4);
        assert!(mimo.gaze().0 > 0.5, "{:?}", mimo.gaze());
    }

    #[test]
    fn dragging_moves_the_face_and_letting_go_makes_it_dizzy() {
        let (mut home, mut mimo, mut p) = setup();
        let center = home.face(SIZE_PX).center;
        home.on_mouse(Pointer::Press, center, SIZE_PX, &mut mimo, &mut p);
        for i in 1..=10 {
            let at = (center.0 - i as f32 * 2.0, center.1);
            home.on_mouse(Pointer::Drag, at, SIZE_PX, &mut mimo, &mut p);
            tick(&mut home, &mut mimo, &mut p, 0.05);
        }
        tick(&mut home, &mut mimo, &mut p, 0.5);
        assert!(home.face(SIZE_PX).center.0 < center.0 - 5.0, "dragged left");

        home.on_mouse(
            Pointer::Release,
            (center.0 - 20.0, center.1),
            SIZE_PX,
            &mut mimo,
            &mut p,
        );
        tick(&mut home, &mut mimo, &mut p, 0.1);
        assert_eq!(mimo.expression(), Expression::Confused);
        tick(&mut home, &mut mimo, &mut p, 3.0);
        assert!(
            (home.face(SIZE_PX).center.0 - center.0).abs() < 0.5,
            "sprang back"
        );
    }

    #[test]
    fn rubbing_the_eyes_tickles() {
        let (mut home, mut mimo, mut p) = setup();
        let eye = home.face(SIZE_PX).eye_center(LEFT, (0.0, 0.0));
        for i in 0..40 {
            let wiggle = if i % 2 == 0 { -2.0 } else { 2.0 };
            home.on_mouse(
                Pointer::Move,
                (eye.0 + wiggle, eye.1),
                SIZE_PX,
                &mut mimo,
                &mut p,
            );
        }
        assert_eq!(p.words(), Some("hehe"));
    }

    #[test]
    fn hovering_over_a_sleeping_mimo_does_not_wake_it() {
        let (mut home, mut mimo, mut p) = setup();
        tick(&mut home, &mut mimo, &mut p, 120.0);
        assert!(p.is_asleep());
        let center = home.face(SIZE_PX).center;
        home.on_mouse(Pointer::Move, center, SIZE_PX, &mut mimo, &mut p);
        assert!(p.is_asleep());
        assert_eq!(p.words(), Some("mm"));
        home.on_mouse(Pointer::Press, center, SIZE_PX, &mut mimo, &mut p);
        assert!(!p.is_asleep());
    }
}
