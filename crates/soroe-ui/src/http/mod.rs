mod request;
mod response;

pub use request::{HostCheck, Method, Request, Unreadable, read_request};
pub use response::{CSS, HTML, Response, SVG, Status};
