use super::*;

#[test]
fn breathing_changes_the_eyes_even_in_a_tall_terminal() {
    let app = App::default();
    let area = Rect::new(0, 0, 100, 50);
    let lit = |t: f32| {
        let mut buf = Buffer::empty(area);
        draw_breathing(
            &mut buf,
            area,
            &app,
            &Breathing {
                t: Some(t),
                finished: None,
            },
        );
        buf.content().iter().filter(|c| c.symbol() == "█").count()
    };
    let (start, full) = (lit(0.01), lit(info::IN + 1.0));
    assert!(full > start * 2, "in {start} → held {full}");
}

#[test]
fn wraps_at_spaces() {
    assert_eq!(
        wrap("todo tranquilo por aquí", 10),
        vec!["todo", "tranquilo", "por aquí"]
    );
}

#[test]
fn every_tab_draws_at_any_size_without_panicking() {
    let app = App::default();
    for (w, h) in [(120, 40), (80, 22), (60, 16), (30, 8), (12, 4), (1, 1)] {
        let stage = Rect::new(0, 1, w, h);
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h + 2));
        for tab in Tab::ALL {
            for t in [None, Some(5.0)] {
                let breathing = Breathing {
                    t,
                    finished: Some(1),
                };
                draw(&mut buf, stage, &app, tab, &breathing);
            }
        }
    }
}

#[test]
fn tabs_are_clickable_where_they_are_drawn() {
    let layout = InfoLayout::new(Rect::new(0, 1, 90, 24));
    let mut buf = Buffer::empty(Rect::new(0, 0, 90, 26));
    draw_tabs(&mut buf, layout.tabs, Tab::Today);
    for (tab, x, _) in tab_positions(layout.tabs) {
        assert_eq!(layout.tab_at(x + 1, layout.tabs.y), Some(tab));
    }
    assert_eq!(layout.tab_at(0, layout.tabs.y), None);
}
