use std::net::TcpStream;
use std::thread::JoinHandle;

use cinis_http_core::request::Request;
use cinis_http_core::response::Response;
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

            let (response, method, should_close) = Self::process_request(&request, router);

            if should_close {
                Self::try_send_response(stream, response, method, &mut log);
                http::shutdown_write(stream);

                break;
            }

            if !Self::try_send_response(stream, response, method, &mut log) {
                break;
            }

            log.new_record(LogLevel::Info, "Request completed successfully");
        }
    }

    fn should_close_conn(value: &str) -> bool {
        value
            .split(',')
            .any(|token| token.trim().eq_ignore_ascii_case("close"))
    }

    fn handle_parsing_error(err: ParserErr, log: &mut LogFile, stream: &mut TcpStream) {
        log.new_record(LogLevel::Error, &err.to_string());

        let mut response = err.new_response_err();
        response
            .headers_mut()
            .insert_header(("Connection", "close"));

        Self::try_send_response(stream, response, Method::GET, log);
        http::shutdown_write(stream);
    }

    fn log_response_error(log: &mut LogFile, error: &std::io::Error) {
        log.new_record(LogLevel::Error, &format!("Couldn't send response: {error}"));
    }

    fn try_send_response(
        stream: &mut TcpStream,
        response: Response,
        method: Method,
        log: &mut LogFile,
    ) -> bool {
        match http::send_response(stream, response, method) {
            Ok(()) => true,
            Err(error) => {
                Self::log_response_error(log, &error);
                false
            }
        }
    }

    fn process_request(request: &Request, router: &Router) -> (Response, Method, bool) {
        let should_close =
            Self::should_close_conn(request.headers().get("connection").unwrap_or_default());

        let mut response = router.match_route(request);

        if should_close {
            response
                .headers_mut()
                .insert_header(("Connection", "close"));
        }

        let method = request.request_line().method();

        (response, method, should_close)
    }
}
