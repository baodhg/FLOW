use flow_local::error::Result;
use flow_local::output::{Failure, Request};

pub(crate) type Answer<T> = std::result::Result<T, Box<Failure>>;

pub(crate) fn answer<T>(command: &str, run: impl FnOnce(&Request) -> Result<T>) -> Answer<T> {
    let request = Request::start(command);
    run(&request).map_err(|error| {
        Box::new(Failure {
            error: (&error).into(),
            meta: request.meta(None, None),
        })
    })
}
