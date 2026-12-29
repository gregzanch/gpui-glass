//! Bridge changes to gpui's motion flag, including gpui's own animations.
use gpui_kit::{App, Global, Task};

struct Watch {
    _task: Task<()>,
}
impl Global for Watch {}

pub(crate) fn follow_system(cx: &mut App) {
    // Tests own their clock and preference. Keep an app's explicit opt-out.
    if cx.is_test() || cx.reduce_motion() || cx.has_global::<Watch>() {
        return;
    }
    let task = watch(cx);
    cx.set_global(Watch { _task: task });
}

#[cfg(not(target_os = "ios"))]
fn watch(cx: &mut App) -> Task<()> {
    use futures_lite::StreamExt;
    use mundy::{Interest, Preferences};
    let mut stream = Preferences::stream(Interest::ReducedMotion);
    // Consume synchronous platform values before constructing the first window.
    // Portal reads on Linux can be asynchronous and must never block startup.
    if let Some(Some(pref)) =
        futures_lite::future::block_on(futures_lite::future::poll_once(stream.next()))
    {
        cx.set_reduce_motion(pref.reduced_motion.is_reduce());
    }
    cx.spawn(async move |cx| {
        while let Some(pref) = stream.next().await {
            cx.update(|cx| cx.set_reduce_motion(pref.reduced_motion.is_reduce()));
        }
    })
}

#[cfg(target_os = "ios")]
fn watch(cx: &mut App) -> Task<()> {
    use objc2_foundation::{NSNotificationCenter, NSOperationQueue};
    use objc2_ui_kit::{
        UIAccessibilityIsReduceMotionEnabled,
        UIAccessibilityReduceMotionStatusDidChangeNotification,
    };
    let (tx, rx) = async_channel::bounded(1);
    let changed = block2::RcBlock::new(
        move |_: std::ptr::NonNull<objc2_foundation::NSNotification>| {
            // Coalesce notifications. The receiver reads the current value.
            let _ = tx.try_send(());
        },
    );
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: UIKit's constant names this notification. The copied block
    // runs on the main queue and never dereferences the borrowed message.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(UIAccessibilityReduceMotionStatusDidChangeNotification),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &changed,
        )
    };
    struct Unregister<F: FnOnce()>(Option<F>);
    impl<F: FnOnce()> Drop for Unregister<F> {
        fn drop(&mut self) {
            if let Some(f) = self.0.take() {
                f();
            }
        }
    }
    let guard = Unregister(Some(move || {
        // SAFETY: this token came from the same center and is retained until removal.
        unsafe {
            center.removeObserver(&observer);
        }
    }));
    cx.set_reduce_motion(UIAccessibilityIsReduceMotionEnabled());
    cx.spawn(async move |cx| {
        let _guard = guard;
        while rx.recv().await.is_ok() {
            cx.update(|cx| cx.set_reduce_motion(UIAccessibilityIsReduceMotionEnabled()));
        }
    })
}
