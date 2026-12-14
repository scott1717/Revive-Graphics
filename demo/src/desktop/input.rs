//! Convert winit's physical coordinates exactly once, inside Adapter.
use revive_graphics::View;
use revive_graphics_demo::{Adapter, Reply};
use winit::{
    dpi::PhysicalPosition,
    event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent},
    keyboard::{Key, ModifiersState},
};

#[derive(Default)]
pub(super) struct Input {
    pub adapter: Adapter,
    pointer: Option<PhysicalPosition<f64>>,
    modifiers: ModifiersState,
}

impl Input {
    pub fn cancel(&mut self) {
        self.adapter.cancel();
        self.pointer = None;
        self.modifiers = ModifiersState::empty();
    }

    pub fn button(
        &mut self,
        view: &mut dyn View,
        state: ElementState,
        scale: f64,
        us: u64,
    ) -> Option<Reply> {
        let p = self.pointer?;
        if state == ElementState::Pressed {
            self.adapter.press(p.x, p.y, scale);
            None
        } else {
            Some(self.adapter.release(view, p.x, p.y, scale, us))
        }
    }

    pub fn z(&mut self, view: &mut dyn View, repeat: bool, us: u64) -> Reply {
        self.adapter
            .key_z(view, !self.modifiers.is_empty(), repeat, us)
    }

    fn zoom(&mut self, view: &mut dyn View, factor: f64, scale: f64, us: u64) -> Option<Reply> {
        let p = self.pointer?;
        Some(self.adapter.zoom(view, factor, p.x, p.y, scale, us))
    }

    pub fn event(
        &mut self,
        view: &mut dyn View,
        event: &WindowEvent,
        scale: f64,
        us: u64,
    ) -> Option<Reply> {
        match event {
            WindowEvent::CursorMoved { position, .. } => self.pointer = Some(*position),
            WindowEvent::CursorLeft { .. } => {
                self.adapter.cancel();
                self.pointer = None;
            }
            WindowEvent::Focused(false) => self.cancel(),
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => return self.button(view, *state, scale, us),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state.is_pressed()
                && matches!(&event.logical_key, Key::Character(s) if s.eq_ignore_ascii_case("z")) =>
            {
                return Some(self.z(view, event.repeat, us))
            }
            WindowEvent::PinchGesture { delta, phase, .. } if *phase != TouchPhase::Cancelled => {
                return self.zoom(view, 1.0 + delta, scale, us)
            }
            WindowEvent::MouseWheel { delta, phase, .. } if *phase != TouchPhase::Cancelled => {
                // Keep fractional scroll. A 100 logical pixel movement is one wheel step.
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(p) => p.y / scale / 100.0,
                };
                return self.zoom(view, 1.1_f64.powf(steps), scale, us);
            }
            _ => {}
        }
        None
    }

    pub fn simulated_click(
        &mut self,
        view: &mut dyn View,
        p: PhysicalPosition<f64>,
        scale: f64,
        us: u64,
    ) -> Option<Reply> {
        self.pointer = Some(p);
        self.button(view, ElementState::Pressed, scale, us);
        self.button(view, ElementState::Released, scale, us)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use revive_graphics::{Event, Painter, Point};
    use revive_graphics_demo::ChartView;
    use winit::event::DeviceId;

    struct Trace {
        chart: ChartView,
        samples: Vec<(Event, u64)>,
    }

    impl View for Trace {
        fn render(&self, painter: &mut dyn Painter) {
            self.chart.render(painter);
        }
        fn input(&mut self, event: Event, us: u64) -> Reply {
            self.samples.push((event, us));
            self.chart.input(event, us)
        }
    }

    fn moved(x: f64, y: f64) -> WindowEvent {
        WindowEvent::CursorMoved {
            device_id: DeviceId::dummy(),
            position: PhysicalPosition::new(x, y),
        }
    }

    #[test]
    fn fractional_wheel_events_survive_one_repaint() {
        let mut view = Trace {
            chart: ChartView::new().unwrap(),
            samples: Vec::new(),
        };
        let mut input = Input::default();
        input.event(&mut view, &moved(505.0, 296.5), 2.0, 0);
        let mut expected = 1.0;
        for (us, steps) in [
            (250, 0.5f32),
            (1500, 1.5),
            (4125, -0.25),
            (4125, 1.25),
            (13375, 2.0),
        ] {
            let event = WindowEvent::MouseWheel {
                device_id: DeviceId::dummy(),
                delta: MouseScrollDelta::LineDelta(0.0, steps),
                phase: TouchPhase::Moved,
            };
            assert!(input.event(&mut view, &event, 2.0, us).unwrap().repaint);
            let factor = 1.1_f64.powf(f64::from(steps));
            assert_eq!(
                view.samples.last(),
                Some(&(
                    Event::Zoom {
                        factor,
                        anchor: Point::new(252.5, 148.25)
                    },
                    us
                ))
            );
            expected *= factor;
            assert!((view.chart.zoom() - expected).abs() < 1e-12);
            let page = view.chart.page_point(252.5, 148.25);
            assert!((page.x - 228.5).abs() < 1e-10 && (page.y - 124.25).abs() < 1e-10);
        }
        assert_eq!(view.samples.len(), 5);
        assert!((view.chart.zoom() - 1.61051).abs() < 1e-12);
    }

    #[test]
    fn keyboard_and_dpi_changes_preserve_page_coordinates() {
        let mut input = Input::default();
        let mut view = ChartView::new().unwrap();
        assert!(!input.z(&mut view, true, 0).handled);
        input.modifiers = ModifiersState::CONTROL;
        assert!(!input.z(&mut view, false, 1).handled);
        input.modifiers = ModifiersState::empty();
        assert!(input.z(&mut view, false, 2).repaint);
        let mut selected = false;
        for (us, x, y, scale, hit) in [
            (3, 309., 179., 1., true),
            (4, 618., 358., 2., true),
            (5, 528., 358., 2., true),
            (6, 708., 358., 2., false),
        ] {
            input.event(&mut view, &moved(x, y), scale, us);
            input.button(&mut view, ElementState::Pressed, scale, us);
            let released = input
                .button(&mut view, ElementState::Released, scale, us)
                .unwrap();
            assert_eq!(released.handled, hit);
            selected ^= hit;
            assert_eq!(view.selected(), selected);
            assert_eq!(view.zoom(), 1.25);
        }
    }

    #[test]
    fn pinch_and_primary_button_use_physical_positions() {
        let mut view = ChartView::new().unwrap();
        let mut input = Input::default();
        let device_id = DeviceId::dummy();
        input.event(&mut view, &moved(504., 296.), 2., 0);
        let pinch = WindowEvent::PinchGesture {
            device_id,
            delta: 0.125,
            phase: TouchPhase::Moved,
        };
        input.event(&mut view, &pinch, 2., 1);
        assert_eq!(view.zoom(), 1.125);
        let page = view.page_point(252., 148.);
        assert_eq!((page.x, page.y), (228., 124.));
        let button = |state| WindowEvent::MouseInput {
            device_id,
            state,
            button: MouseButton::Left,
        };
        input.event(&mut view, &button(ElementState::Pressed), 2., 2);
        input.event(&mut view, &WindowEvent::Focused(false), 2., 3);
        input.event(&mut view, &moved(504., 296.), 2., 4);
        input.event(&mut view, &button(ElementState::Released), 2., 5);
        assert!(!view.selected());
        input.event(&mut view, &button(ElementState::Pressed), 2., 6);
        input.event(&mut view, &button(ElementState::Released), 2., 7);
        assert!(view.selected());
    }
}
