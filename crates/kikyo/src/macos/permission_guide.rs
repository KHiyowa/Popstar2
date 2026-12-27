use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSBackingStoreType, NSBezelStyle, NSBox, NSBoxType, NSButton, NSColor, NSControlSize,
    NSCursor, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSFloatingWindowLevel, NSFont, NSImage, NSImageScaling,
    NSImageView, NSPanel, NSScreen, NSTextAlignment, NSTextField, NSTitlePosition, NSView,
    NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSArray, NSData, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSURL};

use super::ffi::window_bounds_for_pids;
use super::{PermissionPane, PermissionStatus};

const SYSTEM_SETTINGS_BUNDLE: &str = "com.apple.systempreferences";
const PANEL_WIDTH: f64 = 480.0;
const PANEL_HEIGHT: f64 = 124.0;
const PANEL_GAP: f64 = 10.0;
const DRAG_THRESHOLD: f64 = 3.0;
const OPEN_GRACE: Duration = Duration::from_millis(3500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GuideAction {
    Close,
    RevealInFinder,
    OpenPane(PermissionPane),
}

struct DragAppIvars {
    path: PathBuf,
    icon: Retained<NSImage>,
    down_point: Cell<Option<NSPoint>>,
    dragging: Cell<bool>,
    pushed_cursor: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "Kikyo2PermissionDragView"]
    #[ivars = DragAppIvars]
    struct DragAppView;

    impl DragAppView {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn mouse_down_can_move_window(&self) -> bool {
            false
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursor_rects(&self) {
            let bounds = self.bounds();
            self.addCursorRect_cursor(bounds, &NSCursor::openHandCursor());
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let point = self.convertPoint_fromView(event.locationInWindow(), None);
            self.ivars().down_point.set(Some(point));
            self.ivars().dragging.set(false);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            self.ivars().down_point.set(None);
            self.ivars().dragging.set(false);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if self.ivars().dragging.get() {
                return;
            }
            let current = self.convertPoint_fromView(event.locationInWindow(), None);
            let origin = match self.ivars().down_point.get() {
                Some(origin) => origin,
                None => {
                    self.ivars().down_point.set(Some(current));
                    return;
                }
            };
            let dx = current.x - origin.x;
            let dy = current.y - origin.y;
            if dx * dx + dy * dy < DRAG_THRESHOLD * DRAG_THRESHOLD {
                return;
            }
            self.ivars().dragging.set(true);
            let Some(path_str) = self.ivars().path.to_str() else {
                return;
            };
            let url = NSURL::fileURLWithPath(&NSString::from_str(path_str));
            let writer: &ProtocolObject<dyn objc2_app_kit::NSPasteboardWriting> =
                ProtocolObject::from_ref(&*url);
            let item = NSDraggingItem::initWithPasteboardWriter(
                NSDraggingItem::alloc(),
                writer,
            );
            let icon_size = 56.0;
            let frame = NSRect::new(
                NSPoint::new(current.x - icon_size / 2.0, current.y - icon_size / 2.0),
                NSSize::new(icon_size, icon_size),
            );
            let icon: &AnyObject = &self.ivars().icon;
            unsafe {
                item.setDraggingFrame_contents(frame, Some(icon));
            }
            let items = NSArray::from_retained_slice(&[item]);
            let source: &ProtocolObject<dyn NSDraggingSource> = ProtocolObject::from_ref(self);
            let _ = self.beginDraggingSessionWithItems_event_source(&items, event, source);
        }
    }

    unsafe impl NSObjectProtocol for DragAppView {}

    unsafe impl NSDraggingSource for DragAppView {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn dragging_session_source_operation_mask(
            &self,
            _session: &NSDraggingSession,
            _context: NSDraggingContext,
        ) -> NSDragOperation {
            NSDragOperation::Copy | NSDragOperation::Link | NSDragOperation::Generic
        }

        #[unsafe(method(draggingSession:willBeginAtPoint:))]
        fn dragging_session_will_begin(&self, _session: &NSDraggingSession, _point: NSPoint) {
            if !self.ivars().pushed_cursor.replace(true) {
                NSCursor::closedHandCursor().push();
            }
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn dragging_session_ended(
            &self,
            _session: &NSDraggingSession,
            _point: NSPoint,
            _operation: NSDragOperation,
        ) {
            self.ivars().dragging.set(false);
            self.ivars().down_point.set(None);
            if self.ivars().pushed_cursor.replace(false) {
                NSCursor::closedHandCursor().pop();
            }
        }
    }
);

impl DragAppView {
    fn new(mtm: MainThreadMarker, frame: NSRect, path: PathBuf, icon: Retained<NSImage>) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(DragAppIvars {
            path,
            icon,
            down_point: Cell::new(None),
            dragging: Cell::new(false),
            pushed_cursor: Cell::new(false),
        });
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

struct ActionTargetIvars {
    on_action: Box<dyn Fn(GuideAction)>,
    next_pane: Cell<Option<PermissionPane>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "Kikyo2PermissionGuideActionTarget"]
    #[ivars = ActionTargetIvars]
    struct ActionTarget;

    impl ActionTarget {
        #[unsafe(method(onClose:))]
        fn on_close(&self, _sender: Option<&AnyObject>) {
            (self.ivars().on_action)(GuideAction::Close);
        }

        #[unsafe(method(onSecondaryAction:))]
        fn on_secondary_action(&self, _sender: Option<&AnyObject>) {
            match self.ivars().next_pane.get() {
                Some(pane) => (self.ivars().on_action)(GuideAction::OpenPane(pane)),
                None => (self.ivars().on_action)(GuideAction::RevealInFinder),
            }
        }
    }
);

impl ActionTarget {
    fn new(mtm: MainThreadMarker, on_action: impl Fn(GuideAction) + 'static) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(ActionTargetIvars {
            on_action: Box::new(on_action),
            next_pane: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn set_next_pane(&self, pane: Option<PermissionPane>) {
        self.ivars().next_pane.set(pane);
    }
}

struct GuideWidgets {
    panel: Retained<NSPanel>,
    title_label: Retained<NSTextField>,
    body_label: Retained<NSTextField>,
    accessibility_badge: Retained<NSTextField>,
    input_monitoring_badge: Retained<NSTextField>,
    action_button: Retained<NSButton>,
    target: Retained<ActionTarget>,
}

pub(super) struct PermissionGuide {
    item_path: PathBuf,
    widgets: Option<GuideWidgets>,
    open: bool,
    visible: bool,
    pane: Option<PermissionPane>,
    status: PermissionStatus,
    opened_at: Instant,
    seen_settings_window: bool,
    user_moved: bool,
    last_applied_frame: Option<NSRect>,
}

impl PermissionGuide {
    pub(super) fn new() -> Self {
        let item_path = std::env::current_exe()
            .map(|exe| bundle_or_executable(&exe))
            .unwrap_or_else(|_| PathBuf::from("/Applications/Kikyo2.app"));
        Self {
            item_path,
            widgets: None,
            open: false,
            visible: false,
            pane: None,
            status: PermissionStatus::default(),
            opened_at: Instant::now(),
            seen_settings_window: false,
            user_moved: false,
            last_applied_frame: None,
        }
    }

    pub(super) fn show(
        &mut self,
        pane: Option<PermissionPane>,
        status: PermissionStatus,
        on_action: impl Fn(GuideAction) + 'static,
    ) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        if self.widgets.is_none() {
            self.widgets = Some(build_widgets(mtm, &self.item_path, on_action));
        }
        self.pane = pane;
        self.status = status;
        self.open = true;
        self.opened_at = Instant::now();
        self.seen_settings_window = false;
        self.user_moved = false;
        self.refresh_contents();
        self.position_and_present(mtm, true);
    }

    pub(super) fn update_status(&mut self, status: PermissionStatus) {
        self.status = status;
        if self.open {
            self.refresh_contents();
        }
    }

    pub(super) fn reveal_in_finder(&self) {
        let Some(path_str) = self.item_path.to_str() else {
            return;
        };
        let url = NSURL::fileURLWithPath(&NSString::from_str(path_str));
        let urls = NSArray::from_retained_slice(&[url]);
        NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&urls);
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        self.visible = false;
        self.last_applied_frame = None;
        if let Some(widgets) = &self.widgets {
            widgets.panel.orderOut(None);
        }
    }

    pub(super) fn tick(&mut self) {
        if !self.open {
            return;
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        if self.visible
            && let (Some(widgets), Some(expected)) = (&self.widgets, self.last_applied_frame)
        {
            let actual = widgets.panel.frame();
            if (actual.origin.x - expected.origin.x).abs() > 2.0
                || (actual.origin.y - expected.origin.y).abs() > 2.0
            {
                self.user_moved = true;
            }
        }
        let pids = system_settings_pids();
        let settings_rect = system_settings_window_rect(mtm, &pids);
        if let Some(rect) = settings_rect {
            self.seen_settings_window = true;
            if !self.user_moved {
                self.apply_frame(mtm, Some(rect));
            }
            let show_now = should_show_above_frontmost(self.opened_at);
            self.set_visible(show_now);
            return;
        }
        if self.seen_settings_window {
            if pids.is_empty() || is_system_settings_frontmost() {
                self.close();
                return;
            }
            self.set_visible(false);
            return;
        }
        let show_now = should_show_above_frontmost(self.opened_at);
        self.set_visible(show_now);
    }

    fn position_and_present(&mut self, mtm: MainThreadMarker, force_front: bool) {
        let pids = system_settings_pids();
        let settings_rect = system_settings_window_rect(mtm, &pids);
        if settings_rect.is_some() {
            self.seen_settings_window = true;
        }
        self.apply_frame(mtm, settings_rect);
        if force_front {
            self.set_visible(true);
        }
    }

    fn apply_frame(&mut self, mtm: MainThreadMarker, settings_rect: Option<NSRect>) {
        let Some(widgets) = &self.widgets else {
            return;
        };
        let Some(screen_area) = target_screen_visible_frame(mtm, settings_rect) else {
            return;
        };
        let target = place_guide(
            settings_rect,
            screen_area,
            NSSize::new(PANEL_WIDTH, PANEL_HEIGHT),
        );
        let needs_move = self.last_applied_frame.is_none_or(|prev| {
            (prev.origin.x - target.origin.x).abs() > 1.0
                || (prev.origin.y - target.origin.y).abs() > 1.0
        });
        if needs_move {
            widgets.panel.setFrame_display(target, true);
            self.last_applied_frame = Some(widgets.panel.frame());
        }
    }

    fn set_visible(&mut self, visible: bool) {
        let Some(widgets) = &self.widgets else {
            return;
        };
        if visible && !self.visible {
            widgets.panel.orderFrontRegardless();
            self.visible = true;
        } else if !visible && self.visible {
            widgets.panel.orderOut(None);
            self.visible = false;
        }
    }

    fn refresh_contents(&self) {
        let Some(widgets) = &self.widgets else {
            return;
        };
        let copy = guide_copy(self.pane, self.status);
        widgets
            .title_label
            .setStringValue(&NSString::from_str(copy.title));
        widgets
            .body_label
            .setStringValue(&NSString::from_str(copy.body));

        update_badge(
            &widgets.accessibility_badge,
            self.status.accessibility,
            "アクセシビリティ",
        );
        update_badge(
            &widgets.input_monitoring_badge,
            self.status.input_monitoring,
            "入力監視",
        );

        widgets.target.set_next_pane(copy.next_pane);
        widgets
            .action_button
            .setTitle(&NSString::from_str(copy.button_title));
    }
}

struct GuideCopy {
    title: &'static str,
    body: &'static str,
    button_title: &'static str,
    next_pane: Option<PermissionPane>,
}

fn guide_copy(pane: Option<PermissionPane>, status: PermissionStatus) -> GuideCopy {
    if status.all_granted() {
        return GuideCopy {
            title: "権限の設定が完了しました",
            body: "アクセシビリティと入力監視の両方が許可されています。変換が反映されない場合は Kikyo2 を再起動してください。",
            button_title: "Finder で表示",
            next_pane: None,
        };
    }
    match pane {
        Some(PermissionPane::Accessibility) if status.accessibility => GuideCopy {
            title: "アクセシビリティは許可済みです",
            body: "次に入力監視を開き、左のアイコンをリストへドラッグ＆ドロップしてスイッチをオンにしてください。",
            button_title: "入力監視を開く",
            next_pane: Some(PermissionPane::InputMonitoring),
        },
        Some(PermissionPane::InputMonitoring) if status.input_monitoring => GuideCopy {
            title: "入力監視は許可済みです",
            body: "次にアクセシビリティを開き、左のアイコンをリストへドラッグ＆ドロップしてスイッチをオンにしてください。",
            button_title: "アクセシビリティを開く",
            next_pane: Some(PermissionPane::Accessibility),
        },
        Some(PermissionPane::Accessibility) => GuideCopy {
            title: "アクセシビリティに Kikyo2 を追加",
            body: "左のアイコンを上のリストへドラッグ＆ドロップして追加し、スイッチをオンにしてください。",
            button_title: "Finder で表示",
            next_pane: None,
        },
        Some(PermissionPane::InputMonitoring) => GuideCopy {
            title: "入力監視に Kikyo2 を追加",
            body: "左のアイコンを上のリストへドラッグ＆ドロップして追加し、スイッチをオンにしてください。",
            button_title: "Finder で表示",
            next_pane: None,
        },
        None => GuideCopy {
            title: "システム設定に Kikyo2 を追加",
            body: "左のアイコンをリストへドラッグ＆ドロップして追加し、スイッチをオンにしてください。",
            button_title: "Finder で表示",
            next_pane: None,
        },
    }
}

fn update_badge(label: &NSTextField, granted: bool, name: &str) {
    let text = if granted {
        format!("✓ {name}")
    } else {
        format!("○ {name}")
    };
    label.setStringValue(&NSString::from_str(&text));
    let color = if granted {
        NSColor::systemGreenColor()
    } else {
        NSColor::systemOrangeColor()
    };
    label.setTextColor(Some(&color));
}

fn build_widgets(
    mtm: MainThreadMarker,
    item_path: &Path,
    on_action: impl Fn(GuideAction) + 'static,
) -> GuideWidgets {
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::new(NSPoint::ZERO, NSSize::new(PANEL_WIDTH, PANEL_HEIGHT)),
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setBecomesKeyOnlyIfNeeded(true);
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(true);
    panel.setHidesOnDeactivate(false);
    panel.setMovableByWindowBackground(true);
    panel.setLevel(NSFloatingWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );

    let root_rect = NSRect::new(NSPoint::ZERO, NSSize::new(PANEL_WIDTH, PANEL_HEIGHT));
    let root = NSView::initWithFrame(NSView::alloc(mtm), root_rect);

    let card = NSBox::initWithFrame(NSBox::alloc(mtm), root_rect);
    card.setBoxType(NSBoxType::Custom);
    card.setTitlePosition(NSTitlePosition::NoTitle);
    card.setCornerRadius(14.0);
    card.setBorderWidth(1.0);
    card.setFillColor(&NSColor::windowBackgroundColor());
    card.setBorderColor(&NSColor::separatorColor());
    root.addSubview(&card);

    // Left draggable app chip
    let chip_rect = NSRect::new(NSPoint::new(14.0, 14.0), NSSize::new(104.0, 96.0));
    let chip = NSBox::initWithFrame(NSBox::alloc(mtm), chip_rect);
    chip.setBoxType(NSBoxType::Custom);
    chip.setTitlePosition(NSTitlePosition::NoTitle);
    chip.setCornerRadius(10.0);
    chip.setBorderWidth(1.0);
    chip.setFillColor(&NSColor::controlBackgroundColor());
    chip.setBorderColor(&NSColor::separatorColor());
    root.addSubview(&chip);

    let icon = load_drag_icon(item_path);
    let icon_view = NSImageView::initWithFrame(
        NSImageView::alloc(mtm),
        NSRect::new(NSPoint::new(14.0 + 26.0, 14.0 + 38.0), NSSize::new(52.0, 52.0)),
    );
    icon_view.setImage(Some(&icon));
    icon_view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    icon_view.setEditable(false);
    root.addSubview(&icon_view);

    let display_name = item_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Kikyo2.app");
    let name_label = NSTextField::labelWithString(&NSString::from_str(display_name), mtm);
    name_label.setFont(Some(&NSFont::systemFontOfSize(11.0)));
    name_label.setAlignment(NSTextAlignment::Center);
    name_label.setTextColor(Some(&NSColor::labelColor()));
    name_label.setFrame(NSRect::new(
        NSPoint::new(14.0 + 4.0, 14.0 + 19.0),
        NSSize::new(96.0, 16.0),
    ));
    root.addSubview(&name_label);

    let drag_hint = NSTextField::labelWithString(&NSString::from_str("ドラッグして追加"), mtm);
    drag_hint.setFont(Some(&NSFont::systemFontOfSize(9.5)));
    drag_hint.setAlignment(NSTextAlignment::Center);
    drag_hint.setTextColor(Some(&NSColor::secondaryLabelColor()));
    drag_hint.setFrame(NSRect::new(
        NSPoint::new(14.0 + 4.0, 14.0 + 4.0),
        NSSize::new(96.0, 13.0),
    ));
    root.addSubview(&drag_hint);

    // Transparent hit-target overlay covering the whole chip so dragging works anywhere on it.
    let drag_overlay = DragAppView::new(mtm, chip_rect, item_path.to_path_buf(), icon);
    root.addSubview(&drag_overlay);

    // Right column: title, close button, instructions, status badges, secondary button
    let target = ActionTarget::new(mtm, on_action);

    let title_label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
    title_label.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    title_label.setTextColor(Some(&NSColor::labelColor()));
    title_label.setFrame(NSRect::new(
        NSPoint::new(132.0, 90.0),
        NSSize::new(306.0, 20.0),
    ));
    root.addSubview(&title_label);

    let close_button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str("✕"),
            Some(&target),
            Some(sel!(onClose:)),
            mtm,
        )
    };
    close_button.setBordered(false);
    close_button.setFont(Some(&NSFont::systemFontOfSize(13.0)));
    close_button.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
    close_button.setFrame(NSRect::new(
        NSPoint::new(444.0, 89.0),
        NSSize::new(22.0, 22.0),
    ));
    root.addSubview(&close_button);

    let body_label = NSTextField::wrappingLabelWithString(&NSString::from_str(""), mtm);
    body_label.setFont(Some(&NSFont::systemFontOfSize(11.5)));
    body_label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    body_label.setMaximumNumberOfLines(2);
    body_label.setFrame(NSRect::new(
        NSPoint::new(132.0, 46.0),
        NSSize::new(334.0, 38.0),
    ));
    root.addSubview(&body_label);

    let accessibility_badge = NSTextField::labelWithString(&NSString::from_str(""), mtm);
    accessibility_badge.setFont(Some(&NSFont::systemFontOfSize(11.0)));
    accessibility_badge.setFrame(NSRect::new(
        NSPoint::new(132.0, 17.0),
        NSSize::new(108.0, 17.0),
    ));
    root.addSubview(&accessibility_badge);

    let input_monitoring_badge = NSTextField::labelWithString(&NSString::from_str(""), mtm);
    input_monitoring_badge.setFont(Some(&NSFont::systemFontOfSize(11.0)));
    input_monitoring_badge.setFrame(NSRect::new(
        NSPoint::new(242.0, 17.0),
        NSSize::new(74.0, 17.0),
    ));
    root.addSubview(&input_monitoring_badge);

    let action_button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str("Finder で表示"),
            Some(&target),
            Some(sel!(onSecondaryAction:)),
            mtm,
        )
    };
    action_button.setBezelStyle(NSBezelStyle::Push);
    action_button.setControlSize(NSControlSize::Small);
    action_button.setFont(Some(&NSFont::systemFontOfSize(11.0)));
    action_button.setFrame(NSRect::new(
        NSPoint::new(320.0, 14.0),
        NSSize::new(146.0, 24.0),
    ));
    root.addSubview(&action_button);

    panel.setContentView(Some(&root));

    GuideWidgets {
        panel,
        title_label,
        body_label,
        accessibility_badge,
        input_monitoring_badge,
        action_button,
        target,
    }
}

fn load_drag_icon(path: &Path) -> Retained<NSImage> {
    let is_app_bundle = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("app"));
    if is_app_bundle && let Some(path_str) = path.to_str() {
        let icon = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path_str));
        icon.setSize(NSSize::new(64.0, 64.0));
        return icon;
    }
    let ico_bytes = include_bytes!("../../assets/kikyo2.ico");
    let data = NSData::with_bytes(ico_bytes);
    if let Some(icon) = NSImage::initWithData(NSImage::alloc(), &data) {
        icon.setSize(NSSize::new(64.0, 64.0));
        return icon;
    }
    let fallback = NSWorkspace::sharedWorkspace()
        .iconForFile(&NSString::from_str(path.to_str().unwrap_or("/")));
    fallback.setSize(NSSize::new(64.0, 64.0));
    fallback
}

fn system_settings_pids() -> Vec<i32> {
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .filter(|app| {
            app.bundleIdentifier()
                .is_some_and(|id| id.to_string() == SYSTEM_SETTINGS_BUNDLE)
        })
        .map(|app| app.processIdentifier())
        .collect()
}

fn is_system_settings_frontmost() -> bool {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|app| app.bundleIdentifier())
        .is_some_and(|id| id.to_string() == SYSTEM_SETTINGS_BUNDLE)
}

fn should_show_above_frontmost(opened_at: Instant) -> bool {
    if opened_at.elapsed() < OPEN_GRACE {
        return true;
    }
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return false;
    };
    if app.processIdentifier() == std::process::id() as i32 {
        return true;
    }
    let Some(bundle) = app.bundleIdentifier().map(|id| id.to_string()) else {
        return false;
    };
    matches!(
        bundle.as_str(),
        SYSTEM_SETTINGS_BUNDLE
            | "com.apple.SecurityAgent"
            | "com.apple.UserNotificationCenter"
            | "com.apple.universalaccessAuthWarn"
            | "app.kikyo2.input"
    )
}

fn system_settings_window_rect(mtm: MainThreadMarker, pids: &[i32]) -> Option<NSRect> {
    let (x, y, width, height) = window_bounds_for_pids(pids)?;
    let primary_height = NSScreen::screens(mtm).firstObject()?.frame().size.height;
    Some(cg_to_appkit_rect(x, y, width, height, primary_height))
}

fn cg_to_appkit_rect(x: f64, y: f64, width: f64, height: f64, primary_height: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(x, primary_height - y - height),
        NSSize::new(width, height),
    )
}

fn target_screen_visible_frame(
    mtm: MainThreadMarker,
    settings_rect: Option<NSRect>,
) -> Option<NSRect> {
    let screens = NSScreen::screens(mtm);
    let primary = screens.firstObject()?;
    if let Some(rect) = settings_rect {
        let center_x = rect.origin.x + rect.size.width / 2.0;
        let center_y = rect.origin.y + rect.size.height / 2.0;
        if let Some(screen) = screens.iter().find(|screen| {
            let frame = screen.frame();
            center_x >= frame.origin.x
                && center_x < frame.origin.x + frame.size.width
                && center_y >= frame.origin.y
                && center_y < frame.origin.y + frame.size.height
        }) {
            return Some(screen.visibleFrame());
        }
    }
    Some(
        NSScreen::mainScreen(mtm)
            .unwrap_or(primary)
            .visibleFrame(),
    )
}

pub(super) fn bundle_or_executable(exe: &Path) -> PathBuf {
    let Some(macos_dir) = exe.parent() else {
        return exe.to_path_buf();
    };
    if macos_dir.file_name().and_then(|n| n.to_str()) != Some("MacOS") {
        return exe.to_path_buf();
    }
    let Some(contents_dir) = macos_dir.parent() else {
        return exe.to_path_buf();
    };
    if contents_dir.file_name().and_then(|n| n.to_str()) != Some("Contents") {
        return exe.to_path_buf();
    }
    let Some(bundle_dir) = contents_dir.parent() else {
        return exe.to_path_buf();
    };
    if bundle_dir
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
    {
        bundle_dir.to_path_buf()
    } else {
        exe.to_path_buf()
    }
}

fn place_guide(settings_rect: Option<NSRect>, area: NSRect, size: NSSize) -> NSRect {
    let margin = 12.0;
    let min_x = area.origin.x + margin;
    let max_x = (area.origin.x + area.size.width - size.width - margin).max(min_x);
    let min_y = area.origin.y + margin;
    let max_y = (area.origin.y + area.size.height - size.height - margin).max(min_y);

    let (x, y) = match settings_rect {
        Some(rect) => {
            let centered_x = rect.origin.x + (rect.size.width - size.width) / 2.0;
            let below_y = rect.origin.y - PANEL_GAP - size.height;
            let y = if below_y >= min_y {
                below_y
            } else {
                // Keep the guide near the bottom edge without overlapping the upper app list.
                min_y.max(rect.origin.y + 12.0).min(max_y)
            };
            (centered_x.clamp(min_x, max_x), y.clamp(min_y, max_y))
        }
        None => {
            let centered_x = area.origin.x + (area.size.width - size.width) / 2.0;
            (centered_x.clamp(min_x, max_x), (area.origin.y + 24.0).clamp(min_y, max_y))
        }
    };
    NSRect::new(NSPoint::new(x, y), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_app_bundle_from_macos_executable() {
        assert_eq!(
            bundle_or_executable(Path::new("/Applications/Kikyo2.app/Contents/MacOS/kikyo2")),
            PathBuf::from("/Applications/Kikyo2.app")
        );
        assert_eq!(
            bundle_or_executable(Path::new("/Users/test/target/debug/kikyo2")),
            PathBuf::from("/Users/test/target/debug/kikyo2")
        );
    }

    #[test]
    fn places_guide_directly_below_settings_window_when_space_allows() {
        let area = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1440.0, 870.0));
        let settings = NSRect::new(NSPoint::new(352.0, 220.0), NSSize::new(736.0, 625.0));
        let size = NSSize::new(PANEL_WIDTH, PANEL_HEIGHT);
        let placed = place_guide(Some(settings), area, size);
        assert_eq!(placed.origin.x, 352.0 + (736.0 - PANEL_WIDTH) / 2.0);
        assert_eq!(placed.origin.y, 220.0 - PANEL_GAP - PANEL_HEIGHT);
    }

    #[test]
    fn clamps_guide_inside_visible_area_when_settings_is_near_bottom() {
        let area = NSRect::new(NSPoint::new(0.0, 40.0), NSSize::new(1440.0, 830.0));
        let settings = NSRect::new(NSPoint::new(352.0, 45.0), NSSize::new(736.0, 625.0));
        let size = NSSize::new(PANEL_WIDTH, PANEL_HEIGHT);
        let placed = place_guide(Some(settings), area, size);
        assert!(placed.origin.y >= area.origin.y + 12.0);
        assert!(placed.origin.x >= area.origin.x + 12.0);
        assert!(placed.origin.x + size.width <= area.origin.x + area.size.width - 12.0);
    }

    #[test]
    fn converts_cg_bounds_to_appkit_coordinates() {
        // Primary display 900pt tall; CG rect at top y=95, height=625 -> AppKit y = 900 - 95 - 625 = 180
        let rect = cg_to_appkit_rect(-219.0, 95.0, 736.0, 625.0, 900.0);
        assert_eq!(rect.origin.x, -219.0);
        assert_eq!(rect.origin.y, 180.0);
        assert_eq!(rect.size.width, 736.0);
        assert_eq!(rect.size.height, 625.0);
    }

    #[test]
    fn guide_copy_switches_to_next_pane_when_current_pane_is_granted() {
        let copy = guide_copy(
            Some(PermissionPane::Accessibility),
            PermissionStatus {
                accessibility: true,
                input_monitoring: false,
            },
        );
        assert_eq!(copy.next_pane, Some(PermissionPane::InputMonitoring));
        assert_eq!(copy.button_title, "入力監視を開く");

        let done = guide_copy(
            Some(PermissionPane::InputMonitoring),
            PermissionStatus {
                accessibility: true,
                input_monitoring: true,
            },
        );
        assert_eq!(done.next_pane, None);
        assert_eq!(done.title, "権限の設定が完了しました");
    }

    #[test]
    fn loads_embedded_icon_and_builds_file_dragging_item() {
        let icon = load_drag_icon(Path::new("/tmp/kikyo2"));
        assert!(icon.size().width > 0.0);
        assert!(icon.size().height > 0.0);

        let url = NSURL::fileURLWithPath(&NSString::from_str("/Applications/Kikyo2.app"));
        let writer: &ProtocolObject<dyn objc2_app_kit::NSPasteboardWriting> =
            ProtocolObject::from_ref(&*url);
        let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), writer);
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(56.0, 56.0));
        let icon_obj: &AnyObject = &icon;
        unsafe {
            item.setDraggingFrame_contents(frame, Some(icon_obj));
        }
        assert_eq!(item.draggingFrame().size.width, 56.0);
    }
}
