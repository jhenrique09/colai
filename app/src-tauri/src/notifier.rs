//! Notifications through `UNUserNotificationCenter`.
//!
//! `tauri-plugin-notification` posts through the deprecated `NSUserNotificationCenter`
//! and drops its errors; on recent macOS versions nothing shows up and the app never
//! appears under System Settings › Notifications. The modern center needs an app bundle,
//! the user's authorization (asked once, at start) and a delegate so notifications also
//! show while Colaí is the active app, e.g. while its menu is open.

use std::sync::OnceLock;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{NSBundle, NSError, NSObjectProtocol, NSString, NSUUID};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "ColaiNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion_handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion_handler
                .call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List,));
        }
    }
);

impl Delegate {
    fn new() -> Retained<Self> {
        unsafe { msg_send![Self::alloc(), init] }
    }
}

/// Whether the center can be used: it raises an Objective-C exception outside an app
/// bundle, as in `cargo run` or `pnpm tauri dev`.
fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let bundle = NSBundle::mainBundle();
        bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
    })
}

/// Sets the delegate and asks for the authorization; macOS asks the user only once.
/// Must run on the main thread, before the first [`post`].
pub fn init() {
    if !available() {
        tracing::info!("notifications need the app bundle; they are off in this build");
        return;
    }
    let center = UNUserNotificationCenter::currentNotificationCenter();
    // The center keeps a weak reference: the delegate lives as long as the app.
    let delegate = Delegate::new();
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    std::mem::forget(delegate);

    let done = RcBlock::new(|granted: Bool, error: *mut NSError| {
        if let Some(error) = unsafe { error.as_ref() } {
            tracing::warn!("notification authorization failed: {}", describe(error));
        } else {
            tracing::info!(granted = granted.as_bool(), "notification authorization");
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &done,
    );
}

/// Posts a notification right away. Safe from any thread.
pub fn post(title: &str, body: &str) {
    if !available() {
        return;
    }
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    let id = NSUUID::new().UUIDString();
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
    let done = RcBlock::new(|error: *mut NSError| {
        if let Some(error) = unsafe { error.as_ref() } {
            tracing::warn!("could not show a notification: {}", describe(error));
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request, Some(&done));
}

/// The error's domain and code: enough to tell "not allowed" apart from other failures.
fn describe(error: &NSError) -> String {
    format!("{} {}", error.domain(), error.code())
}
