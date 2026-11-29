use chroma_effects::*;

fn run(kind: &str, input: &mut FrameInput, layout: &Layout, frames: usize) -> Vec<Rgb> {
    let info = catalog().into_iter().find(|i| i.id == kind).unwrap();
    let mut inst = EffectInstance::new(EffectSpec { kind: kind.into(), params: info.defaults }).unwrap();
    let mut out = vec![Rgb::BLACK; layout.len()];
    for _ in 0..frames {
        input.time += 1.0 / 30.0;
        input.dt = 1.0 / 30.0;
        inst.render(input, layout, &mut out);
    }
    out
}

#[test]
fn every_catalog_effect_is_constructible_and_renders() {
    let cells: Vec<Option<usize>> = (0..12).map(Some).collect();
    for layout in [Layout::linear(1), Layout::linear(60), Layout::matrix(4, 3, &cells, 12), Layout::default()] {
        for info in catalog() {
            let mut input = FrameInput::default();
            let out = run(info.id, &mut input, &layout, 90);
            assert_eq!(out.len(), layout.len(), "{}", info.id);
        }
    }
}

#[test]
fn ids_are_unique() {
    let mut ids: Vec<_> = catalog().iter().map(|i| i.id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
}

#[test]
fn static_color_and_brightness() {
    let l = Layout::linear(5);
    let mut p = EffectParams { colors: vec![Rgb::new(200, 100, 0)], brightness: 50.0, ..Default::default() };
    let mut inst = EffectInstance::new(EffectSpec { kind: "static".into(), params: p.clone() }).unwrap();
    let mut out = vec![Rgb::BLACK; 5];
    inst.render(&FrameInput::default(), &l, &mut out);
    assert!(out.iter().all(|c| *c == Rgb::new(100, 50, 0)));
    p.brightness = 100.0;
    inst.set_params(p);
    inst.render(&FrameInput::default(), &l, &mut out);
    assert_eq!(out[0], Rgb::new(200, 100, 0));
}

#[test]
fn reactive_effects_are_dark_without_real_input() {
    let l = Layout::linear(10);
    for kind in ["audio_bass", "audio_spectrum", "audio_equalizer", "audio_wave", "audio_pulse", "ambient", "metric"] {
        let out = run(kind, &mut FrameInput::default(), &l, 10);
        assert!(out.iter().all(|c| *c == Rgb::BLACK), "{kind} invented output");
    }
}

#[test]
fn metric_thresholds_map_to_colours() {
    let l = Layout::linear(3);
    let blue = Rgb::new(0, 0, 255);
    let red = Rgb::new(255, 0, 0);
    let params = EffectParams {
        speed: 100.0,
        metric: Some(MetricBinding {
            metric: "cpu.temp".into(),
            stops: vec![ColorStop { value: 80.0, color: red }, ColorStop { value: 40.0, color: blue }],
        }),
        ..Default::default()
    };
    let mut inst = EffectInstance::new(EffectSpec { kind: "metric".into(), params }).unwrap();
    let mut out = vec![Rgb::BLACK; 3];
    let mut input = FrameInput { dt: 10.0, ..Default::default() };
    input.metrics.insert("cpu.temp".into(), 30.0);
    inst.render(&input, &l, &mut out);
    assert_eq!(out[0], blue);
    input.metrics.insert("cpu.temp".into(), 95.0);
    inst.render(&input, &l, &mut out);
    assert_eq!(out[0], red);
}

#[test]
fn audio_effects_respond_to_audio() {
    let l = Layout::linear(16);
    let mut input = FrameInput {
        audio: Some(AudioFeatures { active: true, level: 0.8, bass: 0.9, mid: 0.5, treble: 0.3, bands: vec![0.9; 16], beat: true }),
        ..Default::default()
    };
    for kind in ["audio_bass", "audio_spectrum", "audio_equalizer", "audio_pulse"] {
        let out = run(kind, &mut input, &l, 5);
        assert!(out.iter().any(|c| *c != Rgb::BLACK), "{kind} ignored audio");
    }
}

#[test]
fn rainbow_moves_over_time() {
    let l = Layout::linear(8);
    let a = run("rainbow", &mut FrameInput::default(), &l, 1);
    let b = run("rainbow", &mut FrameInput::default(), &l, 30);
    assert_ne!(a, b);
}

#[test]
fn params_are_sanitized() {
    let p = EffectParams { speed: 500.0, brightness: f32::NAN, colors: vec![], ..Default::default() }.sanitized();
    assert_eq!(p.speed, 100.0);
    assert_eq!(p.brightness, 100.0);
    assert_eq!(p.colors.len(), 1);
}

#[test]
fn side_by_side_spans_unit_interval() {
    let a = Layout::linear(4);
    let b = Layout::linear(4);
    let g = Layout::side_by_side(&[&a, &b]);
    assert_eq!(g.len(), 8);
    assert_eq!(g.points[0].x, 0.0);
    assert_eq!(g.points[7].x, 1.0);
    assert!(g.points[3].x < g.points[4].x);
}
