use super::Tone;
use crate::{
    corners::{Skin, Skinned},
    motion::{self, Tween},
    theme::{pal, pt},
    widgets::chip_button,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use std::{cell::Cell, collections::VecDeque, rc::Rc, time::Duration};

/// Identifies a notification even after earlier ones have expired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastId(u64);
type Action = Rc<dyn Fn(&mut Window, &mut App)>;

/// A message with an optional action, progress fraction and lifetime.
pub struct Toast {
    text: SharedString,
    tone: Tone,
    action: Option<(SharedString, Action)>,
    progress: Option<f32>,
    timeout: Option<Duration>,
}
impl Toast {
    /// A notification that expires after four seconds.
    pub fn new(text: impl Into<SharedString>, tone: Tone) -> Self {
        Self {
            text: text.into(),
            tone,
            action: None,
            progress: None,
            timeout: Some(Duration::from_secs(4)),
        }
    }
    /// Override the lifetime. `None` keeps it until explicitly dismissed.
    pub fn timeout(mut self, duration: Option<Duration>) -> Self {
        self.timeout = duration;
        self
    }
    /// Add an action. Invoking it dismisses the message first.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(f)));
        self
    }
    /// Show a progress bar with a fraction from zero to one.
    pub fn progress(mut self, v: f32) -> Self {
        self.progress = v.is_finite().then(|| v.clamp(0., 1.));
        self
    }
}
struct Entry {
    id: ToastId,
    toast: Toast,
    expiry: Option<Task<()>>,
    closing: bool,
    transition: Tween,
    visibility: f32,
    height: Rc<Cell<Pixels>>,
}
/// Draw this entity last in a relatively positioned window root. Holds
/// the latest five messages; removing one also cancels its timer.
#[derive(Default)]
pub struct ToastStack {
    next: u64,
    entries: VecDeque<Entry>,
}
impl ToastStack {
    /// Display a message, returning its handle for progress or dismissal.
    pub fn push(&mut self, toast: Toast, cx: &mut Context<Self>) -> ToastId {
        let id = ToastId(self.next);
        self.next = self.next.wrapping_add(1);
        let expiry = toast.timeout.map(|duration| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(duration).await;
                let _ = this.update(cx, |s, cx| s.dismiss(id, cx));
            })
        });
        if let Some(first) = self.entries.iter().filter(|e| !e.closing).nth_back(4) {
            self.dismiss(first.id, cx);
        }
        // Bound outgoing cards too, even during a large synchronous burst.
        if self.entries.len() == 10 {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry {
            id,
            toast,
            expiry,
            closing: false,
            transition: Tween::at(0.),
            visibility: 0.,
            height: Rc::new(Cell::new(pt(50., cx))),
        });
        cx.notify();
        id
    }
    /// Whether the message is still in this stack.
    pub fn contains(&self, id: ToastId) -> bool {
        self.entries.iter().any(|e| e.id == id && !e.closing)
    }
    /// Update a bar without restarting the timer. Ignores expired handles.
    pub fn set_progress(&mut self, id: ToastId, v: f32, cx: &mut Context<Self>) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id && !e.closing) {
            entry.toast.progress = v.is_finite().then(|| v.clamp(0., 1.));
            cx.notify();
        }
    }
    /// Dismiss a message. A stale handle does nothing.
    pub fn dismiss(&mut self, id: ToastId, cx: &mut Context<Self>) {
        if let Some(i) = self.entries.iter().position(|e| e.id == id && !e.closing) {
            if cx.reduce_motion() || self.entries[i].visibility == 0. {
                self.entries.remove(i);
            } else {
                self.entries[i].closing = true;
                self.entries[i].expiry = None;
            }
            cx.notify();
        }
    }
}
impl Render for ToastStack {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = pal(cx);
        let width = pt(342., cx)
            .min((crate::window_frame::content(w, cx).size.width - px(32.)).max(px(1.)));
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.entries.retain_mut(|e| {
            let (t, moving) = e.transition.step_over(
                if e.closing { 0. } else { 1. },
                now,
                reduce,
                motion::SWITCH_S,
            );
            e.visibility = t;
            if moving {
                w.request_animation_frame();
            }
            !e.closing || moving
        });
        div()
            .absolute()
            .bottom(px(16.))
            .right(px(16.))
            .flex()
            .flex_col()
            .children(self.entries.iter().map(|entry| {
                let id = entry.id;
                let toast = &entry.toast;
                let ink = toast.tone.colors(cx).1;
                let t = entry.visibility;
                let measured = entry.height.clone();
                let progress = toast
                    .progress
                    .map(|v| motion::eased(("toast-progress", id.0), v, w, cx));
                let close = cx.entity().downgrade();
                let action = toast.action.clone().map(|(name, f)| {
                    let stack = close.clone();
                    chip_button(
                        "action",
                        name,
                        move |w, cx| {
                            if stack
                                .update(cx, |s, cx| {
                                    let live = s.contains(id);
                                    s.dismiss(id, cx);
                                    live
                                })
                                .unwrap_or(false)
                            {
                                f(w, cx);
                            }
                        },
                        cx,
                    )
                });
                let dismiss = chip_button(
                    "dismiss",
                    "Dismiss",
                    move |_, cx| {
                        let _ = close.update(cx, |s, cx| s.dismiss(id, cx));
                    },
                    cx,
                );
                div()
                    .id(("toast", id.0))
                    .relative()
                    .left(pt(18. * (1. - t), cx))
                    .mt(px(6.) * t - measured.get() * (1. - t))
                    .opacity(t)
                    .child(
                        canvas(move |b, _, _| measured.set(b.size.height), |_, _, _, _| {})
                            .absolute()
                            .inset_0(),
                    )
                    .occlude()
                    .w(width)
                    .p(pt(10., cx))
                    .flex()
                    .flex_col()
                    .gap(pt(6., cx))
                    .shadow_lg()
                    .skin(
                        Skin::new(pt(10., cx))
                            .fill(p.float_chip)
                            .edge(px(1.0), p.glass_stroke),
                        cx,
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(pt(6., cx))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .text_size(pt(12., cx))
                                    .text_color(ink)
                                    .child(toast.text.clone()),
                            )
                            .children(action)
                            .child(dismiss),
                    )
                    .when_some(progress, |d, v| {
                        d.child(
                            div()
                                .rounded_full()
                                .overflow_hidden()
                                .bg(p.track)
                                .h(px(3.))
                                .child(div().bg(ink).h_full().w(relative(v))),
                        )
                    })
            }))
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[gpui_kit::test]
    fn motion_can_be_disabled_mid_transition(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::init(cx);
        });
        let (stack, cx) = cx.add_window_view(|_, _| ToastStack::default());
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            });
            stack.read_with(cx, |s, _| s.entries.front().map(|e| e.visibility))
        };
        let push = |cx: &mut VisualTestContext| {
            stack.update(cx, |s, cx| {
                s.push(Toast::new("Done", Tone::Good).timeout(None), cx)
            })
        };
        let id = push(cx);
        assert_eq!(draw(cx), Some(0.));
        cx.executor().advance_clock(Duration::from_millis(100));
        let t = draw(cx).unwrap();
        assert!(t > 0. && t < 1.);
        stack.update(cx, |s, cx| s.dismiss(id, cx));
        assert_eq!(draw(cx), Some(t));
        cx.executor().advance_clock(Duration::from_millis(50));
        assert!(draw(cx).unwrap() < t);
        cx.update(|_, cx| cx.set_reduce_motion(true));
        assert_eq!(draw(cx), None);
        let id = push(cx);
        assert_eq!(draw(cx), Some(1.));
        stack.update(cx, |s, cx| s.dismiss(id, cx));
        assert_eq!(draw(cx), None);
    }
}
