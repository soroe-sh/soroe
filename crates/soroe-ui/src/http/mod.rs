mod deadline;
mod request;
mod response;

pub use deadline::{BoundedStream, Deadline};
pub use request::{HostCheck, Method, Request, Unreadable, read_request};
pub use response::{CSS, HTML, Response, SVG, Status};
