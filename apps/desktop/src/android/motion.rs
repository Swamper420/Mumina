//! Keep fling momentum when Android animations are off.
//!
//! Slint's Android backend reports "reduced motion" whenever Android runs no animators
//! (animator duration scale off, *Remove animations*, some battery savers) and re-reports it on
//! every focus gain. Its Flickable then drops all fling momentum, so lists stop dead under the
//! finger, while native Android lists keep flinging with the same settings. Override it so
//! scrolling behaves like the rest of the phone; Mumina's own animations are short anyway.
//!
//! There is no public Slint API for this yet: `i-slint-core` is pinned to the exact Slint
//! version in `Cargo.toml`. Revisit when upgrading Slint.
use i_slint_core::MotionPreference;
use i_slint_core::properties::ChangeTracker;
use i_slint_core::window::WindowInner;

pub(super) fn keep_flinging(window: &slint::Window) {
    let context = WindowInner::from_pub(window).context().clone();
    context.set_motion_preference(MotionPreference::NoPreference);
    // Lives as long as the process: the activity owns a single window.
    let tracker: &'static ChangeTracker = Box::leak(Box::default());
    tracker.init(
        context,
        |context| context.motion_preference() == MotionPreference::Reduced,
        |context, reduced| {
            if *reduced {
                context.set_motion_preference(MotionPreference::NoPreference);
            }
        },
    );
}
