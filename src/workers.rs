use std::thread::JoinHandle;
use std::net::TcpStream;
use std::io::Write;
use std::collections::HashMap;

use crate::{
    Router, 
    RequestConfig, 
    Parser, 
    Method,
    ResponseData,
    SerializeResponse,
    Response
};
/// A `Worker` for handling
/// incoming jobs.
/// 
/// `Workers` doesn't do anything by itself until the
/// `ThreadPool` send a [`Message`] containing
///  necessary data for performing its task.
pub(crate) struct Worker {
    handle: JoinHandle<()>
}

impl Worker {
    /// Creates a new instance of `Worker` with a given
    /// handle.
    pub(crate) fn new(handle: JoinHandle<()>) -> Self {
        Self { handle }
    }

    /// Waits the `Worker` to finish its 
    /// current task.
    /// 
    /// Internally it calls [`JoinHandle::join`] and
    /// panics if adjancent errors occurs.
    pub(crate) fn join(self) {
        self.handle.join().unwrap();
    }

    pub(crate) fn handle_connection(
        stream: &mut TcpStream,
        router: &Router,
        config: &RequestConfig,
    ) {
        loop {
            let request = match Parser::request(stream, config) {
                Ok(request) => request,
                Err(err) => {
                    let mut res = err.new_response_err();
                    Self::finish_worker(stream, &mut res, &Method::GET);

                    break;
                }
            };

            let req_method = request.request_line().method();
            let should_close_conn = request
                .headers()
                .map(|header| header
                    .get("connection")
                    .map(|value| value.as_str())
                    .unwrap_or_default()
                )
                .unwrap_or_default();
  
  
            let finish_work = Self::should_finish_worker(should_close_conn);
            let mut res = router.match_route(&request);

            if finish_work {
                Self::finish_worker(stream, &mut res, &req_method);
                break;
            }

            _ = stream.write_all(&res.serialize(&req_method));
        }
    }

    fn should_finish_worker(value: &str) -> bool {
        if value.to_lowercase() == "close" {
            return true;
        }

         false
    }

    fn finish_worker(stream: &mut TcpStream, res: &mut Response, method: &Method) {
        let mut headers = HashMap::new();

        headers.insert("Connection".to_string(), "close".to_string());
        res.set_headers(headers);

        _ = stream.write_all(&res.serialize(&method));
        stream.shutdown(std::net::Shutdown::Write).unwrap();
    }
}