#[cfg(target_os = "macos")]
mod macos {
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use flow_quit::{Answer, InstallError, Termination, install};
    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSApplicationDelegate, NSApplicationTerminateReply};

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        struct Silent;

        unsafe impl NSObjectProtocol for Silent {}
        unsafe impl NSApplicationDelegate for Silent {}
    );

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        struct Answering;

        unsafe impl NSObjectProtocol for Answering {}
        unsafe impl NSApplicationDelegate for Answering {
            #[unsafe(method(applicationShouldTerminate:))]
            fn should_terminate(&self, _: &NSApplication) -> NSApplicationTerminateReply {
                NSApplicationTerminateReply::TerminateCancel
            }
        }
    );

    static NEXT: Mutex<Answer> = Mutex::new(Answer::Now);
    static ASKED: Mutex<Vec<Termination>> = Mutex::new(Vec::new());

    fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
        value.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn decide(termination: Termination) -> Answer {
        locked(&ASKED).push(termination);
        *locked(&NEXT)
    }

    fn ngoài_luồng_chính_thì_báo_lỗi() {
        let outcome = std::thread::spawn(|| install(decide)).join().ok();
        assert_eq!(outcome, Some(Err(InstallError::NotOnMainThread)));
        let replied = std::thread::spawn(|| flow_quit::reply(true)).join().ok();
        assert_eq!(replied, Some(false));
    }

    fn chưa_có_delegate_thì_báo_lỗi() {
        assert_eq!(install(decide), Err(InstallError::NoDelegate));
    }

    fn delegate_đã_tự_trả_lời_thì_báo_lỗi_và_giữ_nguyên_câu_trả_lời(
        application: &NSApplication,
        main: MainThreadMarker,
    ) {
        let delegate: Retained<Answering> = unsafe { msg_send![Answering::alloc(main), init] };
        application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        assert_eq!(install(decide), Err(InstallError::AlreadyAnswered));
        assert_eq!(
            delegate.applicationShouldTerminate(application),
            NSApplicationTerminateReply::TerminateCancel
        );
        application.setDelegate(None);
    }

    fn gắn_xong_thì_appkit_nhận_đúng_từng_câu_trả_lời(
        application: &NSApplication,
        main: MainThreadMarker,
    ) {
        let delegate: Retained<Silent> = unsafe { msg_send![Silent::alloc(main), init] };
        application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        assert!(!delegate.respondsToSelector(sel!(applicationShouldTerminate:)));
        assert_eq!(install(decide), Ok(()));
        assert!(delegate.respondsToSelector(sel!(applicationShouldTerminate:)));
        assert!(application.delegate().is_some());
        for (answer, reply) in [
            (Answer::Now, NSApplicationTerminateReply::TerminateNow),
            (Answer::Cancel, NSApplicationTerminateReply::TerminateCancel),
            (Answer::Later, NSApplicationTerminateReply::TerminateLater),
        ] {
            *locked(&NEXT) = answer;
            assert_eq!(delegate.applicationShouldTerminate(application), reply);
        }
        assert_eq!(*locked(&ASKED), [Termination::Requested; 3]);
        assert_eq!(install(decide), Err(InstallError::AlreadyInstalled));
        application.setDelegate(None);
    }

    pub fn run() -> Result<(), &'static str> {
        let main = MainThreadMarker::new().ok_or("not on the main thread")?;
        let application = NSApplication::sharedApplication(main);
        ngoài_luồng_chính_thì_báo_lỗi();
        chưa_có_delegate_thì_báo_lỗi();
        delegate_đã_tự_trả_lời_thì_báo_lỗi_và_giữ_nguyên_câu_trả_lời(
            &application,
            main,
        );
        gắn_xong_thì_appkit_nhận_đúng_từng_câu_trả_lời(&application, main);
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), &'static str> {
    macos::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
