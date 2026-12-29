use std::net::TcpStream;
use std::thread::JoinHandle;

use cinis_http_parser::error::ParserErr;
use cinis_logger::file::LogFile;
use cinis_logger::records::{LogLevel, Record};

use crate::{Method, Parser, RequestConfig, Router, http};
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
    pub(crate) fn join(self) -> std::thread::Result<()> {
        self.handle.join()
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
                    Self::handle_parsing_error(err, &mut log, stream);
                    break;
                }
            };

            let method = request.request_line().method();
            let result = request.headers().get("connection");

            let mut response = router.match_route(&request);

            if Self::should_close_conn(result.unwrap_or_default()) {
                log.new_record(LogLevel::Info, "Closing the connection");
                response
                    .headers_mut()
                    .insert_header(("Connection", "close"));

                if http::send_response(stream, response, method).is_err() {
                    log.new_record(
                        LogLevel::Error,
                        "Couldn't send a complete response to the client",
                    );
                };

                http::shutdown_write(stream);

                break;
            }

            if let Err(error) = http::send_response(stream, response, method) {
                log.new_record(
                    LogLevel::Error,
                    &format!("Couldn't send response: {error}"),
                );
            
                break;
            }

            log.new_record(LogLevel::Info, "Request completed successfully");
        }
    }

    fn should_close_conn(value: &str) -> bool {
        value.to_lowercase() == "close"
    }

    fn handle_parsing_error(err: ParserErr, log: &mut LogFile, stream: &mut TcpStream) {
        log.new_record(LogLevel::Error, &err.to_string());

        let mut response = err.new_response_err();
        response
            .headers_mut()
            .insert_header(("Connection", "close"));

        if http::send_response(stream, response, Method::GET).is_err() {
            log.new_record(
                LogLevel::Error,
                "Couldn't send a complete response to the client",
            );
        };

        http::shutdown_write(stream);
    }
}
