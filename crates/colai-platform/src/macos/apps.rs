//! Running apps with icons, for the "pick from running apps" list.

use objc2::AnyThread;
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize};

use crate::{AppInfo, normalize_label};

const ICON_POINTS: f64 = 32.0;

pub(crate) fn running(with_icons: bool) -> Vec<AppInfo> {
    let mut apps: Vec<AppInfo> = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
        .map(|app| AppInfo {
            bundle_id: app.bundleIdentifier().map(|s| s.to_string()),
            name: app
                .localizedName()
                .map(|s| normalize_label(&s.to_string()))
                .unwrap_or_default(),
            path: app
                .bundleURL()
                .and_then(|u| u.path())
                .map(|p| p.to_string().into()),
            icon_png: if with_icons {
                app.icon().and_then(|i| png(&i))
            } else {
                None
            },
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps.dedup_by(|a, b| a.bundle_id.is_some() && a.bundle_id == b.bundle_id);
    apps
}

/// Picks the image representation that fits 32×32 pt (the @2x one on Retina) and encodes
/// it as PNG, instead of encoding the full multi-resolution icon.
fn png(image: &NSImage) -> Option<Vec<u8>> {
    let mut rect = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(ICON_POINTS, ICON_POINTS),
    );
    let cg = unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg);
    let data = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(data.to_vec())
}
