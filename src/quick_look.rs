//! The panel the Finder shows on Space. It closes itself on Space or Escape.

use std::cell::RefCell;
use std::io;
use std::path::Path;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSInteger, NSObject, NSObjectProtocol, NSString, NSURL};
use objc2_quick_look_ui::{QLPreviewItem, QLPreviewPanel, QLPreviewPanelDataSource};

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Retained<NSURL>]
    struct Shown;

    // SAFETY: NSObjectProtocol has no rules of its own.
    unsafe impl NSObjectProtocol for Shown {}

    // SAFETY: the methods have the types the protocol gives them.
    unsafe impl QLPreviewPanelDataSource for Shown {
        #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
        fn count(&self, _panel: Option<&QLPreviewPanel>) -> NSInteger {
            1
        }

        #[unsafe(method_id(previewPanel:previewItemAtIndex:))]
        fn item(
            &self,
            _panel: Option<&QLPreviewPanel>,
            _index: NSInteger,
        ) -> Option<Retained<ProtocolObject<dyn QLPreviewItem>>> {
            Some(ProtocolObject::from_retained(self.ivars().clone()))
        }
    }
);

impl Shown {
    fn new(url: Retained<NSURL>, main_thread: MainThreadMarker) -> Retained<Self> {
        let shown = Self::alloc(main_thread).set_ivars(url);
        // SAFETY: the plain way to make any NSObject.
        unsafe { msg_send![super(shown), init] }
    }
}

thread_local! {
    /// What the panel shows, as the panel doesn't keep it alive itself.
    static SHOWN: RefCell<Option<Retained<Shown>>> = const { RefCell::new(None) };
}

pub fn show(path: &Path) -> io::Result<()> {
    let main_thread =
        MainThreadMarker::new().ok_or_else(|| io::Error::other("not on the main thread"))?;
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::other("its name can't be read"))?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let shown = Shown::new(url, main_thread);
    // SAFETY: on the main thread, and `SHOWN` keeps the old source alive until
    // the panel has the new one.
    unsafe {
        let panel = QLPreviewPanel::sharedPreviewPanel(main_thread)
            .ok_or_else(|| io::Error::other("macOS has no Quick Look panel"))?;
        panel.setDataSource(Some(ProtocolObject::from_ref(&*shown)));
        SHOWN.replace(Some(shown));
        panel.reloadData();
        panel.makeKeyAndOrderFront(None);
    }
    Ok(())
}
