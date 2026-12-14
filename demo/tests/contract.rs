#![forbid(unsafe_code)]
mod recording;
use recording::Surface;
use revive_graphics::{Color, Event, Painter, Point, Rect, Reply, Transform, View};
use revive_graphics_demo::{raster, Adapter, ChartView};
use ttf_parser::Face;

const CLICK: Point = Point::new(252., 148.);
const Z: Event = Event::Key {
    key: 'z',
    modified: false,
    repeat: false,
};

fn chart() -> ChartView {
    ChartView::new().unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} vs {b}");
}

#[test]
fn static_view_needs_only_render() {
    struct Empty;
    impl View for Empty {
        fn render(&self, _: &mut dyn Painter) {}
    }
    assert_eq!(Empty.input(Event::Click(CLICK), 0), Reply::default());
    assert_eq!(Surface::record(&Empty), Surface::default());
}

#[test]
fn recorder_keeps_the_rule_clip_local_and_aligns_both_font_runs() {
    let output = Surface::record(&chart());
    assert_eq!(output.fills[0].bounds, Rect::new(24., 24., 444., 224.));
    let rule = &output.lines[0];
    assert_eq!(
        (rule.start, rule.end),
        (Point::new(48., 72.), Point::new(420., 72.))
    );
    assert_eq!(rule.clip, Some(Rect::new(72., 68., 396., 76.)));
    assert!(output.runs.iter().all(|r| r.clip.is_none()));
    assert!(output.fills.iter().all(|f| f.clip.is_none()));
    assert_eq!(output.runs.len(), 3);
    let (chords, lyric) = (&output.runs[0], &output.runs[1]);
    assert_eq!(chords.font, lyric.font);
    let mono = Face::parse(include_bytes!("../../fonts/DejaVuSansMono.ttf"), 0).unwrap();
    let text = "We lift our voices together";
    assert_eq!(lyric.glyphs.len(), text.len());
    for (i, (glyph, ch)) in lyric.glyphs.iter().zip(text.chars()).enumerate() {
        assert_eq!(glyph.id, mono.glyph_index(ch).unwrap().0);
        assert_eq!(glyph.origin, Point::new(72. + 12. * i as f64, 152.));
    }
    assert_eq!(chords.glyphs.len(), 2);
    for (g, (index, ch)) in chords.glyphs.iter().zip([(0, 'G'), (12, 'C')]) {
        assert_eq!(g.id, mono.glyph_index(ch).unwrap().0);
        assert_eq!(g.origin, Point::new(lyric.glyphs[index].origin.x, 112.));
    }
}

#[test]
fn one_view_replays_to_independent_surfaces() {
    let mut view = chart();
    let clear = Surface::record(&view);
    let mut first = Surface::default();
    view.render(&mut first.painter());
    view.input(Event::Click(CLICK), 0);
    view.input(Event::Frame, 200_000);
    let selected = Surface::record(&view);
    assert_ne!(first, selected);
    assert_eq!(first, clear);
    assert_eq!(selected, Surface::record(&view));
}

#[test]
fn staff_and_bravura_anchors_follow_zoom_but_ignore_selection() {
    let music = Face::parse(include_bytes!("../../fonts/Bravura.otf"), 0).unwrap();
    for z in [1., 1.25] {
        let mut view = chart();
        if z != 1. {
            view.input(Z, 0);
        }
        let out = Surface::record(&view);
        let at = |x: f64, y: f64| Point::new(24. + x * z, 24. + y * z);
        assert_eq!(out.lines.len(), 6);
        for (line, y) in out.lines[1..].iter().zip([152., 160., 168., 176., 184.]) {
            assert_eq!(
                (line.start, line.end, line.width, line.clip),
                (at(48., y), at(372., y), z, None)
            );
        }
        let heads = &out.runs[2];
        assert_ne!(heads.font, out.runs[1].font);
        assert_eq!(heads.size, 32. * z);
        assert_eq!(heads.glyphs.len(), 2);
        for (glyph, (ch, p)) in heads
            .glyphs
            .iter()
            .zip([('\u{e0a4}', at(144., 180.)), ('\u{e0a3}', at(264., 156.))])
        {
            assert_eq!(glyph.id, music.glyph_index(ch).unwrap().0);
            assert_eq!(glyph.origin, p);
        }
        if z == 1.25 {
            assert_eq!(heads.glyphs[0].origin, Point::new(204., 249.));
            assert_eq!(heads.glyphs[1].origin, Point::new(354., 219.));
        }
        let up = out.fills[1].bounds;
        let down = out.fills[2].bounds;
        assert_eq!(
            Point::new(up.right, up.bottom),
            at(144. + 8. * 1.18, 180. - 8. * 0.168)
        );
        assert_eq!(Point::new(down.left, down.top), at(264., 156. + 8. * 0.168));
        assert_eq!(up.top, at(0., 152.).y);
        assert_eq!(down.bottom, at(0., 184.).y);
        view.input(Event::Click(at(228., 124.)), 0);
        view.input(Event::Frame, 200_000);
        let selected = Surface::record(&view);
        assert_eq!(selected.lines, out.lines);
        assert_eq!(selected.runs, out.runs);
        assert_eq!(selected.fills[2..], out.fills[1..]);
    }
}

#[test]
fn print_geometry_is_independent_of_window_state() {
    let sheet = |v: &ChartView| {
        let mut out = Surface::default();
        {
            let mut pass = out.painter();
            v.render_print_sheet(&mut pass);
            pass.assert_balanced();
        }
        out
    };
    let mut view = chart();
    let out = sheet(&view);
    view.input(Event::Click(CLICK), 0);
    view.input(
        Event::Zoom {
            factor: 1.125,
            anchor: CLICK,
        },
        125_000,
    );
    assert_eq!(sheet(&view), out);
    assert_eq!((view.zoom(), view.opacity()), (1.125, 0.625));
    assert_eq!(out.fills[0].bounds, Rect::new(96., 114., 516., 314.));
    assert_eq!(out.fills[3].bounds, Rect::new(43.5, 428., 568.5, 678.));
    let translucent: Vec<_> = out.fills.iter().filter(|f| f.color.3 < 255).collect();
    assert_eq!(translucent.len(), 1);
    assert_eq!(translucent[0].bounds, Rect::new(283.5, 563., 373.5, 603.));
    assert_eq!(out.lines.len(), 12);
    assert_eq!(out.runs.len(), 6);
}

struct Parent(ChartView);

impl View for Parent {
    fn render(&self, p: &mut dyn Painter) {
        p.save();
        p.translate(Point::new(10., 20.));
        p.scale(2.);
        p.clip(Rect::new(0., 0., 320., 200.));
        self.0.render(p);
        p.fill_rect(Rect::new(300., 5., 340., 10.), Color(0, 0, 0, 255));
        p.restore();
    }
    fn input(&mut self, e: Event, t: u64) -> Reply {
        let parent = Transform {
            offset: Point::new(10., 20.),
            scale: 2.,
        };
        let clip = parent.map_rect(Rect::new(0., 0., 320., 200.));
        e.through(parent, clip)
            .map_or_else(Reply::default, |child| self.0.input(child, t))
    }
}

fn pixel(image: &raster::Surface, width: usize, x: usize, y: usize) -> &[u8] {
    let p = (y * width + x) * 4;
    &image.pixels()[p..p + 4]
}

#[test]
fn nested_clip_and_inverse_input_follow_the_same_displayed_transform() {
    let mut parent = Parent(chart());
    parent.input(Z, 0);
    let scene = Surface::record(&parent);
    let rule = &scene.lines[0];
    assert_eq!(rule.clip, Some(Rect::new(178., 178., 650., 198.)));
    assert_eq!(rule.start.y, 188.);
    let marker = scene.fills.last().unwrap();
    assert_eq!(marker.bounds, Rect::new(610., 30., 690., 40.));
    assert_eq!(marker.clip, Some(Rect::new(10., 20., 650., 420.)));
    let mut img = raster::Surface::new(720, 450, 1.).unwrap();
    img.draw(&parent);
    for x in 0..720 {
        assert_eq!(
            pixel(&img, 720, x, 188)[0] < 150,
            (178..650).contains(&x),
            "rule at {x}"
        );
        assert_eq!(
            pixel(&img, 720, x, 35)[0] < 150,
            (610..650).contains(&x),
            "marker at {x}"
        );
    }
    let mut adapter = Adapter::default();
    for (x, hit) in [(650., false), (628., true)] {
        adapter.press(x, 378., 1.);
        assert_eq!(adapter.release(&mut parent, x, 378., 1., 10).handled, hit);
    }
    assert!(parent.0.selected());
    assert!(!adapter.zoom(&mut parent, 1.125, 650., 378., 1., 15).handled);
    assert_eq!(parent.0.zoom(), 1.25);
    assert!(adapter.zoom(&mut parent, 1.125, 628., 378., 1., 20).handled);
    assert_eq!(parent.0.page_point(309., 179.), Point::new(228., 124.));
}

#[test]
fn rendered_pixels_obey_clip_and_both_faces_at_two_zooms_and_scales() {
    for (z, dpr) in [(1., 1.), (1.25, 1.), (1.25, 2.)] {
        let mut view = chart();
        if z != 1. {
            view.input(Z, 0);
        }
        let mut img = raster::Surface::new(1200, 640, dpr).unwrap();
        img.draw(&view);
        let pos = |v: f64| ((24. + v * z) * dpr) as usize;
        let dark = |x: f64, y: f64| pixel(&img, 1200, pos(x), pos(y))[0] < 185;
        assert!(dark(48., 48.) && dark(371., 48.));
        assert!(!dark(46., 48.) && !dark(373., 48.));
        for x in [48, 192] {
            for y in [76, 117] {
                assert!((x..x + 11).any(|u| (y..y + 10).any(|v| dark(f64::from(u), f64::from(v)))));
            }
        }
        for y in [152., 160., 168., 176., 184.] {
            assert!(dark(64., y) && dark(360., y));
        }
        assert!(dark(149., 180.));
        assert!(dark(265., 156.) && dark(272., 156.) && !dark(269., 156.));
        assert!(dark(152.9, 164.) && dark(264.5, 172.));
        view.input(Event::Click(Point::new(24. + 228. * z, 24. + 124. * z)), 1);
        view.input(Event::Frame, 200_001);
        img.draw(&view);
        let fill = pixel(&img, 1200, pos(228.), pos(135.));
        assert!(fill[0] > 250 && fill[2] < 150);
    }
}

#[test]
fn replay_click_fade_zoom_old_and_new_coordinates() {
    let mut v = chart();
    assert!(v.input(Event::Click(CLICK), 0).next_frame);
    v.input(Event::Frame, 200_000);
    assert!(v.input(Z, 210_000).repaint);
    assert_eq!(v.zoom(), 1.25);
    let selected = Surface::record(&v);
    assert_eq!(selected.fills[1].bounds, Rect::new(264., 159., 354., 199.));
    assert_eq!(selected.fills[1].color.3, 130);
    assert_eq!(v.input(Event::Click(CLICK), 220_000), Reply::default());
    assert!(v.selected());
    assert!(
        v.input(Event::Click(Point::new(309., 179.)), 230_000)
            .next_frame
    );
    assert!(!v.selected());
    v.input(Event::Frame, 330_000);
    assert_eq!(v.opacity(), 0.5);
    v.input(Event::Frame, 430_000);
    assert_eq!(v.opacity(), 0.);
    assert_eq!(Surface::record(&v).fills.len(), 3);
}

#[test]
fn focus_loss_cancels_a_press_and_a_release_is_consumed_once() {
    let mut v = chart();
    let mut a = Adapter::default();
    a.press(504., 296., 2.);
    a.cancel();
    assert!(!a.release(&mut v, 504., 296., 2., 1).handled);
    assert!(!v.selected());
    a.press(504., 296., 2.);
    assert!(a.release(&mut v, 504., 296., 2., 2).handled);
    assert!(!a.release(&mut v, 504., 296., 2., 3).handled);
    assert!(v.selected());
}

#[test]
fn z_is_unmodified_nonrepeat_and_preserves_the_page_origin() {
    let mut v = chart();
    let mut a = Adapter::default();
    assert!(!a.key_z(&mut v, true, false, 1).handled);
    assert!(!a.key_z(&mut v, false, true, 2).handled);
    assert_eq!(v.zoom(), 1.);
    for (t, z) in [(3, 1.25), (4, 1.)] {
        assert!(a.key_z(&mut v, false, false, t).handled);
        assert_eq!(v.zoom(), z);
        assert_eq!(v.page_point(24., 24.), Point::default());
    }
}

#[test]
fn device_scale_is_applied_once_and_hit_edges_are_half_open() {
    for (zoom, dpr, x, y, expected_x, expected_y, hit) in [
        (1., 1., 252., 148., 228., 124., true),
        (1.25, 1., 309., 179., 228., 124., true),
        (1.25, 2., 618., 358., 228., 124., true),
        (1.25, 2., 528., 358., 192., 124., true),
        (1.25, 2., 708., 358., 264., 124., false),
        (1.25, 2., 528., 318., 192., 108., true),
        (1.25, 2., 528., 398., 192., 140., false),
        (1.25, 2., 527.75, 358., 191.9, 124., false),
    ] {
        let mut v = chart();
        let mut a = Adapter::default();
        if zoom > 1. {
            a.key_z(&mut v, false, false, 0);
        }
        let page = v.page_point(x / dpr, y / dpr);
        near(page.x, expected_x);
        near(page.y, expected_y);
        a.press(x, y, dpr);
        assert_eq!(a.release(&mut v, x, y, dpr, 1).handled, hit);
        assert_eq!(v.selected(), hit);
        assert_eq!(v.zoom(), zoom);
    }
}

#[test]
fn fade_is_linear_handles_late_frames_and_stops_at_rest() {
    let mut v = chart();
    let mut a = Adapter::default();
    let mut requests = 0;
    v.input(Event::Click(CLICK), 0);
    for (time, opacity, alpha) in [(0, 0., 0), (100_000, 0.5, 65), (200_000, 1., 130)] {
        let reply = a.frame(&mut v, time);
        assert_eq!(reply.next_frame, time < 200_000);
        assert_eq!(v.opacity(), opacity);
        let output = Surface::record(&v);
        let actual = output
            .fills
            .iter()
            .find(|f| f.color.3 < 255)
            .map_or(0, |f| f.color.3);
        assert_eq!(actual, alpha);
        assert_eq!(v.builds(), 1);
    }
    // External redraws can arrive while idle. No request should originate here.
    for time in (220_000..=2_200_000).step_by(20_000) {
        let reply = a.frame(&mut v, time);
        if reply.next_frame || reply.repaint {
            requests += 1;
        }
    }
    assert_eq!(requests, 0);
    v.input(Event::Click(CLICK), 2_300_000);
    let last = a.frame(&mut v, 5_000_000);
    assert!(last.repaint && !last.next_frame);
    assert_eq!(v.opacity(), 0.);
    assert_eq!(v.builds(), 1);
}

#[test]
fn reversal_uses_current_time_even_if_no_frame_was_presented() {
    let mut v = chart();
    v.input(Event::Click(CLICK), 0);
    v.input(Event::Frame, 20_000);
    v.input(Event::Click(CLICK), 100_000);
    assert_eq!(v.opacity(), 0.5);
    assert!(v.input(Event::Frame, 150_000).next_frame);
    assert_eq!(v.opacity(), 0.25);
    assert!(!v.input(Event::Frame, 200_000).next_frame);
    assert_eq!(v.opacity(), 0.);
}

#[test]
fn precision_zoom_retains_its_anchor_and_rejects_invalid_factors() {
    let mut v = chart();
    let mut a = Adapter::default();
    assert!(a.zoom(&mut v, 1.125, 504., 296., 2., 1).handled);
    assert_eq!(v.zoom(), 1.125);
    for bad in [0., -1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!a.zoom(&mut v, bad, 252., 148., 1., 2).handled);
    }
    assert!(!a.zoom(&mut v, 1.125, f64::NAN, 148., 1., 2).handled);
    assert_eq!(v.zoom(), 1.125);
    assert_eq!(v.page_point(252., 148.), Point::new(228., 124.));
    a.key_z(&mut v, false, false, 3);
    assert_eq!(v.zoom(), 1.);
}

struct Trace {
    view: ChartView,
    events: Vec<(u64, Event)>,
}
impl View for Trace {
    fn render(&self, p: &mut dyn Painter) {
        self.view.render(p);
    }
    fn input(&mut self, event: Event, time: u64) -> Reply {
        self.events.push((time, event));
        self.view.input(event, time)
    }
}

#[test]
fn both_host_coordinate_paths_keep_all_zoom_samples_between_paints() {
    let anchor = Point::new(252.5, 148.25);
    let samples = [
        (250, 0.5),
        (1500, 1.5),
        (4125, -0.25),
        (4125, 1.25),
        (13375, 2.),
    ];
    let expected: Vec<_> = samples
        .into_iter()
        .map(|(us, steps)| {
            (
                us,
                Event::Zoom {
                    anchor,
                    factor: 1.1_f64.powf(steps),
                },
            )
        })
        .collect();
    // Direct portable events, DOM CSS coordinates and desktop physical pixels.
    for dpr in [None, Some(1.), Some(2.)] {
        let mut trace = Trace {
            view: chart(),
            events: vec![],
        };
        let mut adapter = Adapter::default();
        let mut queued = false;
        let mut paints = 0;
        for &(time, event) in &expected {
            let reply = if let Some(scale) = dpr {
                let Event::Zoom { factor, .. } = event else {
                    unreachable!()
                };
                adapter.zoom(
                    &mut trace,
                    factor,
                    anchor.x * scale,
                    anchor.y * scale,
                    scale,
                    time,
                )
            } else {
                trace.input(event, time)
            };
            assert!(reply.handled && !reply.next_frame);
            queued |= reply.repaint;
        }
        if queued {
            let output = Surface::record(&trace);
            near(output.runs[0].size, 22. * 1.61051);
            paints += 1;
        }
        assert_eq!(paints, 1);
        assert_eq!(trace.events, expected);
        near(trace.view.zoom(), 1.61051);
        let page = trace.view.page_point(anchor.x, anchor.y);
        near(page.x, 228.5);
        near(page.y, 124.25);
        assert_eq!(trace.view.builds(), 1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn pdf_output_errors_reach_the_host() {
    let result = revive_graphics_demo::pdf::export(&chart(), std::path::Path::new("."));
    assert!(result.unwrap_err().contains("cannot export"));
}

#[test]
fn disjoint_fractional_clips_do_not_leave_a_one_pixel_seam() {
    let mut img = raster::Surface::new(10, 10, 1.).unwrap();
    {
        let mut p = img.painter();
        p.clip(Rect::new(0., 0., 4.375, 10.));
        p.translate(Point::new(4.625, 0.));
        p.clip(Rect::new(0., 0., 4., 10.));
        p.fill_rect(Rect::new(-5., 0., 5., 10.), Color(0, 0, 0, 255));
    }
    assert!(img.pixels().iter().all(|&x| x == 0));
}
