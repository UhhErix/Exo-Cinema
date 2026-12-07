use crate::tokens::{
    CHART_H, CHART_POINT, CHART_POINT_CORE, CHART_POINT_SELECTED, FG, TRACE_W, hairline,
};
use rune::{Color, El, LineCap, Shape, canvas};

pub fn chart_grid(mut shape: Shape, left: f32, right: f32, lines: &[f32]) -> Shape {
    for &y in lines {
        shape = shape.line([left, y], [right, y], 1.0, LineCap::Butt, hairline());
    }
    shape
}

pub fn chart_trace(shape: Shape, points: Vec<[f32; 2]>) -> Shape {
    shape.stroke(points, TRACE_W, FG)
}

pub fn chart_point(shape: Shape, at: [f32; 2], selected: bool, ground: Color) -> Shape {
    if selected {
        return shape.line(at, at, CHART_POINT_SELECTED, LineCap::Round, FG);
    }
    shape.line(at, at, CHART_POINT, LineCap::Round, FG).line(
        at,
        at,
        CHART_POINT_CORE,
        LineCap::Round,
        ground,
    )
}

pub fn chart_runs(series: &[Option<f64>]) -> Vec<Vec<(usize, f64)>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (i, v) in series.iter().enumerate() {
        match v {
            Some(v) if v.is_finite() => run.push((i, *v)),
            _ => {
                if !run.is_empty() {
                    runs.push(std::mem::take(&mut run));
                }
            }
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

pub fn trace_chart(
    key: impl Into<String>,
    label: impl Into<String>,
    series: &[Option<f64>],
    range: (f64, f64),
) -> El {
    let n = series.len().max(2);
    let width = (n - 1) as f32;
    let span = (range.1 - range.0).max(f64::EPSILON);
    let y_of = |v: f64| (0.94 - ((v - range.0) / span).clamp(0.0, 1.0) * 0.88) as f32;
    let mut shape = chart_grid(
        Shape::new().view_box(width, 1.0),
        0.0,
        width,
        &[0.06, 0.5, 0.94],
    );
    let runs = chart_runs(series);
    let end = runs
        .last()
        .filter(|run| run.len() >= 2)
        .and_then(|run| run.last().copied());
    for run in runs.into_iter().filter(|run| run.len() >= 2) {
        let points: Vec<[f32; 2]> = run.into_iter().map(|(i, v)| [i as f32, y_of(v)]).collect();
        shape = chart_trace(shape, points);
    }
    if let Some((i, v)) = end {
        let at = [i as f32, y_of(v)];
        shape = shape.line(at, at, TRACE_W * 3.0, LineCap::Round, FG);
    }
    canvas(shape)
        .key(key)
        .label(label.into())
        .w_full()
        .h(CHART_H)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::proof::{Proof, settle};
    use crate::tokens::BG;
    use rune::{Cx, col};

    fn view(_: &(), _: &mut Cx<()>) -> El {
        col()
            .w_full()
            .h_full()
            .fill(BG)
            .padding(20.0)
            .child(trace_chart(
                "t",
                "Load over the last 5 minutes",
                &[Some(10.0), Some(40.0), None, Some(60.0), Some(80.0)],
                (0.0, 100.0),
            ))
    }

    #[test]
    fn trace_chart_is_named_full_width_and_chart_high() {
        let mut rt = Proof::runtime((), view, (400.0, 160.0), 1.0);
        settle(&mut rt);
        let (rect, _) = rt.presented("t").expect("chart");
        assert!((rect[2] - 360.0).abs() < 1.0, "{rect:?}");
        assert!((rect[3] - CHART_H).abs() < 0.5, "{rect:?}");
        assert!(rt.a11y_json().contains("Load over the last 5 minutes"));
    }
}
