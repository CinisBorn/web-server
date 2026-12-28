use std::io::Write;
use std::net::TcpStream;
use std::thread::JoinHandle;

use cinis_http_parser::response::Serializer;
use cinis_logger::file::LogFile;
use cinis_logger::records::{LogLevel, Record};

use crate::{Method, Parser, RequestConfig, Router};
/// A `Worker` for handling
/// incoming jobs.
///
/// `Workers` doesn't do anything by itself until the
/// `ThreadPool` send a [`Message`] containing
///  necessary data for performing its task.
pub(crate) struct Worker {
    handle: JoinHandle<()>,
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
        let mut log = LogFile::new("log/", 5);

        loop {
            let mut record = Record::new();

            record.set_level(LogLevel::Info);
            record.set_message("Request Started");

            log.push(record);
            log.flush();
            
            let request = match Parser::request(stream, config) {
                Ok(request) => request,
                Err(err) => {
                    let mut record = Record::new();

                    record.set_level(LogLevel::Error);
                    record.set_message(&format!("{}", err));

                    log.push(record);
                    log.flush();

                    let mut res = err.new_response_err();
                    res.headers_mut().insert_header(("Connection", "close"));

                    let mut serializer = Serializer::new(res, Method::GET);
                    _ = stream.write_all(&serializer.serialize());
                    
                    if let Err(error) = stream.shutdown(std::net::Shutdown::Write) {
                        eprintln!("Couldn't shutdown the connection: {error}");
                    }

                    break;
                }
            };

            let req_method = request.request_line().method();
            let result = request.headers().get("connection");

            let mut res = router.match_route(&request);

            if Self::should_close_conn(result.unwrap_or_default()) {
                let mut record = Record::new();
    
                record.set_level(LogLevel::Info);
                record.set_message("Closing the connection");
    
                log.push(record);
                log.flush();
                
                res.headers_mut().insert_header(("Connection", "close"));

                let mut serializer = Serializer::new(res, req_method);
                _ = stream.write_all(&serializer.serialize()).unwrap();

                if let Err(error) = stream.shutdown(std::net::Shutdown::Write) {
                    eprintln!("Couldn't shutdown the connection: {error}");
                }

                break;
            }

            let mut serializer = Serializer::new(res, req_method);
            _ = stream.write_all(&serializer.serialize());

            let mut record = Record::new();

            record.set_level(LogLevel::Info);
            record.set_message("Request processed successfully");

            log.push(record);
            log.flush();
        }
    }

    fn should_close_conn(value: &str) -> bool {
        value.to_lowercase() == "close"
    }
}
