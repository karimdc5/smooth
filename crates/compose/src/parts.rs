//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, span, ui_color};
use crate::painter::{Painter, Pose, TextStyle};
use smooth_motion::{Cycle, Spring};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<Rect>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get()
    }
    /// Glides when it is already showing, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        if was.is_none() {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at.get(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.at.take().is_some() {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    /// Loudness of each bar, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge on the left lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(one * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips and is as high as all of them, `y` is the strip's place on it, `view` the height one sees.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp(s.Size.Y - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        // For half a minute, then it stays: a blinking line has the whole screen put together anew with every frame.
        a.SetIterationCount(28)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// What can move about a limb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    X,
    Y,
    /// Degrees around the pivot.
    Turn,
    /// Height, as a share of its own.
    Tall,
    Shine,
}

fn name(j: Joint) -> &'static HSTRING {
    match j {
        Joint::X => h!("Offset.X"),
        Joint::Y => h!("Offset.Y"),
        Joint::Turn => h!("RotationAngleInDegrees"),
        Joint::Tall => h!("Scale.Y"),
        Joint::Shine => h!("Opacity"),
    }
}

/// A piece of a puppet, in the units the puppet is drawn in.
#[derive(Clone, Debug)]
pub struct Limb {
    /// The limb it hangs on, which comes before it. It goes wherever that one goes.
    pub on: Option<usize>,
    /// What it takes up, with room around it for soft edges.
    pub r: Rect,
    pub pivot: (f32, f32),
    pub moves: Vec<(Joint, Cycle)>,
    /// How far away it is when it first shows, and how long it waits there.
    pub from: (f32, f32),
    pub after: Duration,
}
impl Limb {
    /// How it is held after so many seconds, for a picture that stands still.
    pub fn pose(&self, secs: f32) -> Pose {
        let mut p = Pose { pivot: self.pivot, ..Default::default() };
        for (j, c) in &self.moves {
            let v = c.at(secs);
            match j {
                Joint::X => p.to.0 = v,
                Joint::Y => p.to.1 = v,
                Joint::Turn => p.degrees = v,
                Joint::Tall => p.scale.1 = v,
                Joint::Shine => p.opacity = v,
            }
        }
        p
    }
}

/// A figure made of painted limbs that go on moving by themselves until it is taken away.
pub struct Puppet {
    pub visual: ContainerVisual,
    limbs: Vec<Layer>,
    /// What holds each limb, and where it is at rest.
    holders: Vec<(ContainerVisual, (f32, f32))>,
    /// Between the two, for what he does once: so that adds to whatever goes on.
    whims: Vec<ContainerVisual>,
    k: f32,
}
/// Something a limb does besides its own movements: from wherever it is through these places.
pub struct Act {
    pub limb: usize,
    pub joint: Joint,
    pub secs: f32,
    pub keys: &'static [(f32, f32)],
    /// Over and over, until the next.
    pub again: bool,
}
impl Puppet {
    /// Go on like this until the next time. What is not in `acts` goes back to its place.
    pub fn stay(&self, acts: &[Act], spring: Option<Spring>) -> Result<()> {
        for (i, (v, at)) in self.holders.iter().enumerate() {
            for (j, name, rest) in [(Joint::X, h!("Offset.X"), at.0), (Joint::Y, h!("Offset.Y"), at.1), (Joint::Turn, h!("RotationAngleInDegrees"), 0.0), (Joint::Tall, h!("Scale.Y"), 1.0)] {
                match acts.iter().find(|a| a.limb == i && a.joint == j) {
                    Some(a) => self.run(v, a, rest, Duration::ZERO)?,
                    None => go(v, name, None, rest, spring, Duration::ZERO)?,
                }
            }
        }
        Ok(())
    }
    /// Do this once, on top of everything else. It has to end where it began.
    pub fn once(&self, acts: &[Act], after: Duration) -> Result<()> {
        acts.iter().try_for_each(|a| self.run(&self.whims[a.limb], a, if a.joint == Joint::Tall { 1.0 } else { 0.0 }, after))
    }
    fn run(&self, v: &ContainerVisual, a: &Act, rest: f32, after: Duration) -> Result<()> {
        let c = v.Compositor()?;
        let [p, q] = Cycle::EASE;
        let ease = c.CreateCubicBezierEasingFunction(v2(p.0, p.1), v2(q.0, q.1))?;
        let anim = c.CreateScalarKeyFrameAnimation()?;
        for (t, x) in a.keys {
            // Height is a share, all others are how far from the place.
            let to = match a.joint {
                Joint::X | Joint::Y => rest + x * self.k,
                Joint::Turn | Joint::Tall | Joint::Shine => *x,
            };
            anim.InsertKeyFrameWithEasingFunction(*t, to, &ease)?;
        }
        anim.SetDuration(span(Duration::from_secs_f32(a.secs)))?;
        anim.SetDelayTime(span(after))?;
        if a.again {
            anim.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        }
        v.StartAnimation(name(a.joint), &anim)
    }
    /// `long`: after so many seconds he stands still, as every movement keeps the graphics card awake.
    /// `k`: pixels per unit. Without a `spring` it stands still and is simply there.
    pub fn new(gfx: &Rc<Gfx>, at: Rect, k: f32, limbs: &[Limb], spring: Option<Spring>, time: Duration, long: Option<f32>, draw: impl Fn(&mut Painter, usize)) -> Result<Puppet> {
        /// Turned and moved by parts of a pixel, twice the pixels keep the edges crisp.
        const FINE: f32 = 2.0;
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(v2(at.w, at.h))?;
        visual.SetOffset(v3(at.x, at.y))?;
        let ease = c.CreateCubicBezierEasingFunction(v2(Cycle::EASE[0].0, Cycle::EASE[0].1), v2(Cycle::EASE[1].0, Cycle::EASE[1].1))?;
        // Whole pixels, so that what stands still is as sharp as anything else.
        let snap = |r: Rect| {
            let (x, y) = ((r.x * k).floor(), (r.y * k).floor());
            rect(x, y, (r.right() * k).ceil() - x, (r.bottom() * k).ceil() - y)
        };
        let mut made: Vec<Layer> = vec![];
        let (mut holders, mut whims) = (vec![], vec![]);
        for (i, l) in limbs.iter().enumerate() {
            let r = snap(l.r);
            let layer = gfx.layer()?;
            layer.paint(r.w, r.h, FINE, |p| p.posed(Pose { to: (-r.x, -r.y), scale: (k, k), ..Default::default() }, |p| draw(p, i)))?;
            layer.stretch()?;
            layer.visual.SetSize(v2(r.w, r.h))?;
            layer.visual.SetCenterPoint(v3(l.pivot.0 * k - r.x, l.pivot.1 * k - r.y))?;
            // The holder arrives, the picture in it moves: neither has to know about the other.
            let holder = c.CreateContainerVisual()?;
            let whim = c.CreateContainerVisual()?;
            for v in [&holder, &whim] {
                v.SetSize(v2(r.w, r.h))?;
                v.SetCenterPoint(v3(l.pivot.0 * k - r.x, l.pivot.1 * k - r.y))?;
            }
            holder.Children()?.InsertAtTop(&whim)?;
            whim.Children()?.InsertAtTop(&layer.visual)?;
            let origin = l.on.map_or((0.0, 0.0), |o| {
                let o = snap(limbs[o].r);
                (o.x, o.y)
            });
            let (x, y) = (r.x - origin.0, r.y - origin.1);
            holder.SetOffset(v3(x, y))?;
            match l.on {
                Some(o) => made[o].visual.Children()?.InsertAtTop(&holder)?,
                None => visual.Children()?.InsertAtTop(&holder)?,
            }
            if spring.is_some() {
                if l.from != (0.0, 0.0) {
                    go(&holder, h!("Offset.X"), Some(x + l.from.0 * k), x, spring, l.after)?;
                    go(&holder, h!("Offset.Y"), Some(y + l.from.1 * k), y, spring, l.after)?;
                }
                if l.on.is_none() {
                    fade(&holder, Some(0.0), 1.0, time, l.after)?;
                }
                for (j, cycle) in &l.moves {
                    let by = if matches!(j, Joint::X | Joint::Y) { k } else { 1.0 };
                    let a = c.CreateScalarKeyFrameAnimation()?;
                    for (t, v) in cycle.keys {
                        a.InsertKeyFrameWithEasingFunction(*t, v * by, &ease)?;
                    }
                    a.SetDuration(span(Duration::from_secs_f32(cycle.secs)))?;
                    match long {
                        Some(s) => a.SetIterationCount((s / cycle.secs).ceil() as i32)?,
                        None => a.SetIterationBehavior(AnimationIterationBehavior::Forever)?,
                    }
                    layer.visual.StartAnimation(name(*j), &a)?;
                }
            } else {
                layer.visual.SetOpacity(l.pose(0.0).opacity)?;
            }
            made.push(layer);
            holders.push((holder, (x, y)));
            whims.push(whim);
        }
        Ok(Puppet { visual, limbs: made, holders, whims, k })
    }
    /// Hold still, wherever it is just now.
    pub fn stop(&self) -> Result<()> {
        for l in &self.limbs {
            for n in [h!("Offset.X"), h!("Offset.Y"), h!("RotationAngleInDegrees"), h!("Scale.Y"), h!("Opacity")] {
                l.visual.StopAnimation(n)?;
            }
        }
        Ok(())
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates) grow up to `max` times.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32) -> Result<()> {
        let c = v.Compositor()?;
        let near = "Max(0, 1 - Abs(this.Target.Offset.X + this.Target.Size.X / 2 - l.x) / r)";
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}
