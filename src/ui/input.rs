use adw::{gdk, glib, gtk, prelude::*};
use schnapsen::core::cards::Card;
use schnapsen::core::game::Player;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use super::{layout, table::Table, turn::TurnTimers};

#[derive(Clone, Copy)]
enum Target {
    Hand(Card),
    OpenTrump,
    Talon,
    Tricks(Player),
}

#[derive(Clone, Copy)]
pub(super) struct MouseDrag {
    card: Card,
    height: f64,
    offset: Option<(f64, f64)>,
}

impl MouseDrag {
    fn update(&mut self, dx: f64, dy: f64) -> bool {
        if self.offset.is_none() && is_tap(dx, dy, self.height) {
            return false;
        }
        self.offset = Some((dx, dy));
        true
    }

    pub fn preview(self) -> Option<(Card, f64, f64)> {
        self.offset.map(|(dx, dy)| (self.card, dx, dy))
    }

    fn release(self, table: &mut Table, dx: f64, dy: f64) {
        if is_upward_swipe(dx, dy, self.height) {
            table.swipe(self.card);
        }
    }
}

pub(super) fn attach(
    area: &gtk::DrawingArea,
    state: &Rc<RefCell<Table>>,
    timers: &Rc<TurnTimers>,
) -> gtk::GestureDrag {
    let keys = gtk::EventControllerKey::new();
    let model = state.clone();
    let turns = timers.clone();
    keys.connect_key_pressed(move |_, key, _, modifiers| {
        if turns.input_blocked() {
            return glib::Propagation::Stop;
        }
        if modifiers.intersects(
            gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SUPER_MASK,
        ) {
            return glib::Propagation::Proceed;
        }
        let mut table = model.borrow_mut();
        table.cancel_mouse_click();
        match key {
            gdk::Key::Left => table.move_focus(-1),
            gdk::Key::Right => table.move_focus(1),
            gdk::Key::Return | gdk::Key::KP_Enter => {
                if let Some(card) = table.focus() {
                    table.toggle(card);
                }
            }
            gdk::Key::Escape => table.clear_selection(),
            gdk::Key::t | gdk::Key::T => table.exchange_selected(),
            gdk::Key::s | gdk::Key::S => {
                drop(table);
                let owner = if modifiers.contains(gdk::ModifierType::SHIFT_MASK) {
                    Player::Opponent
                } else {
                    Player::Local
                };
                turns.request_review(owner);
                return glib::Propagation::Stop;
            }
            gdk::Key::z | gdk::Key::Z => {
                drop(table);
                turns.request_close();
                return glib::Propagation::Stop;
            }
            gdk::Key::space => {
                table.play_selected();
            }
            _ => return glib::Propagation::Proceed,
        }
        drop(table);
        turns.refresh();
        glib::Propagation::Stop
    });
    area.add_controller(keys);
    area.connect_has_focus_notify(|widget| widget.queue_draw());

    let mouse = gtk::GestureClick::new();
    mouse.set_button(0);
    let model = state.clone();
    let turns = timers.clone();
    mouse.connect_released(move |gesture, count, x, y| {
        if turns.input_blocked() {
            model.borrow_mut().cancel_mouse_click();
            return;
        }
        let Some(event) = gesture.current_event() else {
            return;
        };
        if event
            .device()
            .is_some_and(|device| device.source() == gdk::InputSource::Touchscreen)
        {
            return;
        }
        let Ok(event) = event.downcast::<gdk::ButtonEvent>() else {
            return;
        };
        let Some(widget) = gesture.widget() else {
            return;
        };
        let mut table = model.borrow_mut();
        if event.button() == gdk::BUTTON_PRIMARY && count > 1 {
            if count == 2 {
                table.mouse_double_click();
                drop(table);
                widget.grab_focus();
                turns.refresh();
            }
            return;
        }
        table.cancel_mouse_click();
        let Some((target, _)) = target_at(&widget, &table, x, y) else {
            return;
        };
        match (event.button(), target) {
            (gdk::BUTTON_PRIMARY, Target::Hand(card)) => table.mouse_click(card),
            (gdk::BUTTON_PRIMARY, Target::OpenTrump) => table.exchange_selected(),
            (gdk::BUTTON_PRIMARY, Target::Talon) => {
                drop(table);
                turns.request_close();
                return;
            }
            (gdk::BUTTON_PRIMARY, Target::Tricks(owner)) => {
                drop(table);
                turns.request_review(owner);
                return;
            }
            (gdk::BUTTON_SECONDARY, Target::Hand(card)) if table.selected_card() == Some(card) => {
                table.play_selected();
            }
            _ => return,
        }
        drop(table);
        widget.grab_focus();
        turns.refresh();
    });
    area.add_controller(mouse);
    attach_mouse_drag(area, state, timers);

    let touch = gtk::GestureDrag::new();
    touch.set_touch_only(true);
    let start = Rc::new(Cell::new(None));
    let pending = start.clone();
    let model = state.clone();
    touch.connect_drag_begin(move |gesture, x, y| {
        pending.set(
            gesture
                .widget()
                .and_then(|widget| target_at(&widget, &model.borrow(), x, y)),
        );
    });
    let pending = start.clone();
    touch.connect_cancel(move |_, _| pending.set(None));
    let model = state.clone();
    let turns = timers.clone();
    touch.connect_drag_end(move |gesture, dx, dy| {
        let Some((target, height)) = start.take() else {
            return;
        };
        if turns.input_blocked() {
            return;
        }
        if !gesture
            .current_event()
            .is_some_and(|event| event.event_type() == gdk::EventType::TouchEnd)
        {
            return;
        }
        let Some(widget) = gesture.widget() else {
            return;
        };
        {
            let mut table = model.borrow_mut();
            match target {
                Target::Hand(card) if is_tap(dx, dy, height) => table.toggle(card),
                Target::Hand(card) if is_upward_swipe(dx, dy, height) => {
                    table.swipe(card);
                }
                Target::OpenTrump if is_tap(dx, dy, height) => table.exchange_selected(),
                Target::Talon if is_tap(dx, dy, height) => {
                    drop(table);
                    turns.request_close();
                    return;
                }
                Target::Tricks(owner) if is_tap(dx, dy, height) => {
                    drop(table);
                    turns.request_review(owner);
                    return;
                }
                _ => return,
            }
        }
        widget.grab_focus();
        turns.refresh();
    });
    area.add_controller(touch.clone());
    touch
}

fn attach_mouse_drag(area: &gtk::DrawingArea, state: &Rc<RefCell<Table>>, timers: &Rc<TurnTimers>) {
    let drag = gtk::GestureDrag::new();
    drag.set_button(gdk::BUTTON_PRIMARY);
    // Claim a drag before the click controller sees the release. A tap remains
    // unclaimed so the existing single- and double-click handling still runs.
    drag.set_propagation_phase(gtk::PropagationPhase::Capture);
    let model = state.clone();
    let turns = timers.clone();
    drag.connect_drag_begin(move |gesture, x, y| {
        if turns.input_blocked()
            || !gesture.current_event().is_some_and(|event| {
                event.event_type() == gdk::EventType::ButtonPress
                    && event
                        .device()
                        .is_some_and(|device| device.source() != gdk::InputSource::Touchscreen)
            })
        {
            return;
        }
        let Some(widget) = gesture.widget() else {
            return;
        };
        let mut table = model.borrow_mut();
        if let Some((Target::Hand(card), height)) = target_at(&widget, &table, x, y) {
            table.mouse_drag = Some(MouseDrag {
                card,
                height,
                offset: None,
            });
        }
    });
    let model = state.clone();
    drag.connect_drag_update(move |gesture, dx, dy| {
        let claim = {
            let mut table = model.borrow_mut();
            let Some(drag) = table.mouse_drag.as_mut() else {
                return;
            };
            let started = drag.offset.is_some();
            if !drag.update(dx, dy) {
                return;
            }
            table.cancel_mouse_click();
            !started
        };
        if claim {
            gesture.set_state(gtk::EventSequenceState::Claimed);
        }
        if let Some(widget) = gesture.widget() {
            widget.queue_draw();
        }
    });
    let model = state.clone();
    drag.connect_cancel(move |gesture, _| {
        model.borrow_mut().mouse_drag = None;
        if let Some(widget) = gesture.widget() {
            widget.queue_draw();
        }
    });
    let model = state.clone();
    let turns = timers.clone();
    drag.connect_drag_end(move |gesture, dx, dy| {
        let Some(mut pending) = model.borrow_mut().mouse_drag.take() else {
            return;
        };
        if !pending.update(dx, dy) {
            return;
        }
        gesture.set_state(gtk::EventSequenceState::Claimed);
        if let Some(widget) = gesture.widget() {
            widget.queue_draw();
        }
        if turns.input_blocked()
            || !gesture
                .current_event()
                .is_some_and(|event| event.event_type() == gdk::EventType::ButtonRelease)
        {
            return;
        }
        {
            let mut table = model.borrow_mut();
            table.cancel_mouse_click();
            pending.release(&mut table, dx, dy);
        }
        if let Some(widget) = gesture.widget() {
            widget.grab_focus();
        }
        turns.refresh();
    });
    area.add_controller(drag);
}

fn target_at(widget: &gtk::Widget, state: &Table, x: f64, y: f64) -> Option<(Target, f64)> {
    let placements = layout::arrange(state, widget.width().into(), widget.height().into());
    layout::hand_at(&placements, x, y)
        .map(|(card, height)| (Target::Hand(card), height))
        .or_else(|| {
            layout::open_trump_at(&placements, x, y).map(|height| (Target::OpenTrump, height))
        })
        .or_else(|| layout::talon_at(&placements, x, y).map(|height| (Target::Talon, height)))
        .or_else(|| {
            layout::trick_at(&placements, x, y)
                .map(|(owner, height)| (Target::Tricks(owner), height))
        })
}

fn is_tap(dx: f64, dy: f64, height: f64) -> bool {
    dx.hypot(dy) <= 0.08 * height
}

fn is_upward_swipe(dx: f64, dy: f64, height: f64) -> bool {
    dy <= -0.32 * height && dx.abs() <= -dy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_table() -> Table {
        use schnapsen::core::{match_play::Match, rules::MatchConfig};

        Table::new(Match::with_config(
            Player::Local,
            MatchConfig::default(),
            |upper| upper - 1,
        ))
    }

    #[test]
    fn mouse_drag_moves_only_the_grabbed_card_and_uses_its_height() {
        let table = local_table();
        let card = table.view().hand[0];
        for (width, height) in [(560.0, 400.0), (3840.0, 2160.0)] {
            let mut placements = layout::arrange(&table, width, height);
            let original: Vec<_> = placements.iter().map(|entry| entry.rect).collect();
            let index = placements
                .iter()
                .position(|entry| {
                    entry.in_hand && matches!(entry.face, layout::Face::Front(held) if held == card)
                })
                .unwrap();
            let rect = original[index];
            let mut drag = MouseDrag {
                card,
                height: rect.height(),
                offset: None,
            };
            assert!(!drag.update(0.0, -0.07 * rect.height()));
            assert!(drag.preview().is_none());

            let dy = -0.33 * rect.height();
            assert!(drag.update(5.0, dy));
            let (card, dx, dy) = drag.preview().unwrap();
            layout::offset_hand_card(&mut placements, card, dx, dy);
            let moved = placements.pop().unwrap();
            assert!(matches!(moved.face, layout::Face::Front(held) if held == card));
            assert_eq!(
                moved.rect,
                layout::Rect::new(rect.x + dx, rect.y + dy, rect.width)
            );
            assert!(placements.iter().map(|entry| entry.rect).eq(original
                .into_iter()
                .enumerate()
                .filter_map(|(i, rect)| (i != index).then_some(rect))));
        }
    }

    #[test]
    fn mouse_drag_rejects_short_or_blocked_drops_and_plays_at_most_once() {
        let mut table = local_table();
        let card = table.view().hand[0];
        let other = table.view().hand[1];
        let drag = MouseDrag {
            card,
            height: 100.0,
            offset: Some((0.0, -40.0)),
        };
        let original = table.session().clone();

        drag.release(&mut table, 0.0, -31.0);
        assert!(table.selection().is_empty());
        assert_eq!(table.session(), &original);

        table.toggle(card);
        table.toggle(other);
        drag.release(&mut table, 0.0, -32.0);
        assert_eq!(table.selection(), [card, other]);
        assert_eq!(table.session(), &original);

        table.toggle(other);
        drag.release(&mut table, 0.0, -32.0);
        let played = table.session().clone();
        assert_eq!(table.view().played, [(Player::Local, card)]);
        assert!(!table.view().hand.contains(&card));
        drag.release(&mut table, 0.0, -40.0);
        assert_eq!(table.session(), &played);
    }

    #[test]
    fn touch_distinguishes_taps_and_upward_swipes() {
        assert!(is_tap(3.0, -4.0, 100.0));
        assert!(!is_tap(10.0, -40.0, 100.0));
        assert!(!is_tap(0.0, -24.0, 100.0));
        assert!(!is_tap(70.0, -40.0, 100.0));
        assert!(!is_tap(0.0, 40.0, 100.0));
        assert!(is_upward_swipe(10.0, -40.0, 100.0));
        assert!(!is_upward_swipe(0.0, -24.0, 100.0));
        assert!(!is_upward_swipe(70.0, -40.0, 100.0));
    }
}
