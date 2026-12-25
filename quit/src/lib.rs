#![cfg(target_os = "macos")]

use std::ffi::CStr;
use std::fmt;
use std::sync::OnceLock;

use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{MainThreadMarker, msg_send, sel};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager};

const QUIT_REASON: u32 = u32::from_be_bytes(*b"why?");
const SIGNATURE: &CStr = c"Q@:@";
const SESSION_ENDINGS: [&[u8; 4]; 6] = [b"logo", b"rlgo", b"rest", b"rrst", b"shut", b"rsdn"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Termination {
    Requested,
    SessionEnding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Now,
    Cancel,
    Later,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallError {
    NotOnMainThread,
    NoDelegate,
    AlreadyAnswered,
    AlreadyInstalled,
    Refused,
}

impl fmt::Display for InstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotOnMainThread => "not on the main thread",
            Self::NoDelegate => "the application has no delegate",
            Self::AlreadyAnswered => "the delegate already answers applicationShouldTerminate",
            Self::AlreadyInstalled => "quit handling is already installed",
            Self::Refused => "the Objective-C runtime refused to add applicationShouldTerminate",
        })
    }
}

impl std::error::Error for InstallError {}

type Decide = Box<dyn Fn(Termination) -> Answer + Send + Sync>;
type ShouldTerminate =
    extern "C-unwind" fn(&AnyObject, Sel, &NSApplication) -> NSApplicationTerminateReply;

static DECIDE: OnceLock<Decide> = OnceLock::new();

pub fn install(
    decide: impl Fn(Termination) -> Answer + Send + Sync + 'static,
) -> Result<(), InstallError> {
    let main = MainThreadMarker::new().ok_or(InstallError::NotOnMainThread)?;
    let application = NSApplication::sharedApplication(main);
    let delegate = application.delegate().ok_or(InstallError::NoDelegate)?;
    let object: &AnyObject = (*delegate).as_ref();
    let class = object.class();
    if DECIDE.get().is_some() {
        return Err(InstallError::AlreadyInstalled);
    }
    if class.responds_to(sel!(applicationShouldTerminate:)) {
        return Err(InstallError::AlreadyAnswered);
    }
    if !add_should_terminate(class) {
        return Err(InstallError::Refused);
    }
    DECIDE
        .set(Box::new(decide))
        .map_err(|_| InstallError::AlreadyInstalled)?;
    application.setDelegate(None);
    application.setDelegate(Some(&delegate));
    Ok(())
}

pub fn reply(should_terminate: bool) -> bool {
    let Some(main) = MainThreadMarker::new() else {
        return false;
    };
    NSApplication::sharedApplication(main).replyToApplicationShouldTerminate(should_terminate);
    true
}

fn add_should_terminate(class: &AnyClass) -> bool {
    let implementation: ShouldTerminate = should_terminate;
    let implementation = unsafe { std::mem::transmute::<ShouldTerminate, Imp>(implementation) };
    let class = std::ptr::from_ref(class).cast_mut();
    unsafe {
        class_addMethod(
            class,
            sel!(applicationShouldTerminate:),
            implementation,
            SIGNATURE.as_ptr(),
        )
    }
    .as_bool()
}

extern "C-unwind" fn should_terminate(
    _: &AnyObject,
    _: Sel,
    _: &NSApplication,
) -> NSApplicationTerminateReply {
    let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
    let termination = termination_of(event.as_deref());
    match DECIDE.get().map(|decide| decide(termination)) {
        Some(Answer::Cancel) => NSApplicationTerminateReply::TerminateCancel,
        Some(Answer::Later) => NSApplicationTerminateReply::TerminateLater,
        Some(Answer::Now) | None => NSApplicationTerminateReply::TerminateNow,
    }
}

fn termination_of(event: Option<&NSAppleEventDescriptor>) -> Termination {
    let reason: Option<Retained<NSAppleEventDescriptor>> = event
        .and_then(|event| unsafe { msg_send![event, attributeDescriptorForKeyword: QUIT_REASON] });
    match reason.map(|reason| reason.typeCodeValue().to_be_bytes()) {
        Some(code) if SESSION_ENDINGS.contains(&&code) => Termination::SessionEnding,
        _ => Termination::Requested,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quit_event(reason: Option<&[u8; 4]>) -> Retained<NSAppleEventDescriptor> {
        let event: Retained<NSAppleEventDescriptor> = unsafe {
            msg_send![
                objc2::class!(NSAppleEventDescriptor),
                appleEventWithEventClass: u32::from_be_bytes(*b"aevt"),
                eventID: u32::from_be_bytes(*b"quit"),
                targetDescriptor: None::<&NSAppleEventDescriptor>,
                returnID: -1_i16,
                transactionID: 0_i32,
            ]
        };
        if let Some(reason) = reason {
            let reason =
                NSAppleEventDescriptor::descriptorWithTypeCode(u32::from_be_bytes(*reason));
            let _: () = unsafe {
                msg_send![&event, setAttributeDescriptor: &*reason, forKeyword: QUIT_REASON]
            };
        }
        event
    }

    #[test]
    fn đăng_xuất_khởi_động_lại_và_tắt_máy_được_nhận_ra_từ_lý_do_của_hệ_điều_hành() {
        for reason in SESSION_ENDINGS {
            assert_eq!(
                termination_of(Some(&quit_event(Some(reason)))),
                Termination::SessionEnding,
                "{}",
                String::from_utf8_lossy(reason)
            );
        }
    }

    #[test]
    fn thoát_không_kèm_lý_do_hoặc_thoát_mọi_ứng_dụng_là_yêu_cầu_thường() {
        assert_eq!(termination_of(None), Termination::Requested);
        for reason in [None, Some(b"quia")] {
            assert_eq!(
                termination_of(Some(&quit_event(reason))),
                Termination::Requested
            );
        }
    }
}
