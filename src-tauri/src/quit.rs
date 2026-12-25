//! Beenden über das Dock-Symbol oder durch Abmelden auf macOS.
//!
//! macOS fragt dafür den Delegaten der App mit `applicationShouldTerminate:`. Der Delegat von tao
//! kennt diese Methode nicht, und Tauri meldet kein Ereignis, das sich verhindern lässt. Deshalb
//! wird sie hier ergänzt, siehe `docs/adr/0005-beenden-auf-macos.md`.

use std::ffi::CStr;
use std::sync::OnceLock;

use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{class, msg_send, sel, MainThreadMarker};
use tauri::AppHandle;

/// Werte von `NSApplicationTerminateReply`.
const TERMINATE_CANCEL: usize = 0;
const TERMINATE_NOW: usize = 1;

/// Rückgabe `NSUInteger`, dann Objekt, Selektor und die App als Argument.
const TYPES: &CStr = c"Q@:@";

type ShouldTerminate = extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize;

/// Der Delegat bekommt keine eigenen Daten, daher liegt die App hier.
static APP: OnceLock<AppHandle> = OnceLock::new();

/// Fragt ab jetzt nach ungespeicherten Änderungen, bevor macOS die App beendet.
pub fn ask_before_terminating(app: &AppHandle) -> Result<(), &'static str> {
    MainThreadMarker::new().ok_or("nicht im Hauptthread")?;
    // SAFETY: Beide Methoden gibt es seit jeher ohne Argumente, und dies ist der Hauptthread.
    // Der Delegat gehört tao und lebt bis zum Ende des Programms.
    let delegate: Option<&AnyObject> = unsafe {
        let application: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![application, delegate];
        delegate.as_ref()
    };
    let class = delegate.ok_or("kein Delegat vorhanden")?.class();
    APP.get_or_init(|| app.clone());
    // Bringt tao die Methode eines Tages selbst mit, bleibt dessen Fassung bestehen.
    add_should_terminate(class, should_terminate);
    Ok(())
}

extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    // Abbrechen statt später antworten: Die App beendet sich nach der Antwort selbst.
    match APP.get() {
        Some(app) if crate::ask_before_closing(app) => TERMINATE_CANCEL,
        _ => TERMINATE_NOW,
    }
}

/// Liefert `false`, wenn die Klasse die Methode schon selbst hat. Diese bleibt dann bestehen.
fn add_should_terminate(class: &AnyClass, method: ShouldTerminate) -> bool {
    // SAFETY: Die Signatur passt zu `TYPES` und zu `applicationShouldTerminate:`. Klassen sind
    // nach der Anmeldung veränderlich, die Laufzeit sperrt den Zugriff selbst.
    unsafe {
        let method = std::mem::transmute::<ShouldTerminate, Imp>(method);
        class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            sel!(applicationShouldTerminate:),
            method,
            TYPES.as_ptr(),
        )
        .as_bool()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::rc::Retained;
    use objc2::runtime::{ClassBuilder, NSObject};
    use objc2::ClassType;

    extern "C-unwind" fn cancel(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        TERMINATE_CANCEL
    }

    extern "C-unwind" fn now(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        TERMINATE_NOW
    }

    #[test]
    fn adds_the_method_only_if_it_is_missing() {
        let class = ClassBuilder::new(c"MarkdownNookTestDelegate", NSObject::class())
            .unwrap()
            .register();
        assert!(add_should_terminate(class, cancel));
        assert!(!add_should_terminate(class, now));

        // SAFETY: Die Klasse erbt `new` von `NSObject`, die Methode wurde gerade ergänzt.
        let reply: usize = unsafe {
            let object: Retained<AnyObject> = msg_send![class, new];
            msg_send![&object, applicationShouldTerminate: std::ptr::null_mut::<AnyObject>()]
        };
        assert_eq!(reply, TERMINATE_CANCEL);
    }
}
