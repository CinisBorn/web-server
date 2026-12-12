use std::thread::JoinHandle;
use std::net::TcpStream;
use std::io::Write;
use std::collections::HashMap;

use cinis_logger::file::LogFile;
use cinis_logger::records::{LogLevel, Record};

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
        let mut log = LogFile::new("log/", 5);
        
        loop {
            let request = match Parser::request(stream, config) {
                Ok(request) => request,
                Err(err) => {
                    let mut record = Record::new(); 

                    record.set_level(LogLevel::Error);
                    record.set_message(&format!("{}", err.to_string()));
                    
                    log.push(record);
                    log.flush();
                    
                    let mut res = err.new_response_err();
                    Self::close_conn(stream, &mut res, &Method::GET);

                    break;
                }
            };

            let req_method = request.request_line().method();
            let result = request.headers().map(|header| header
                .get("connection")
                .map(|value| value.as_str())
                .unwrap_or_default()
            );
  
            let mut res = router.match_route(&request);

            if Self::should_close_conn(result.unwrap_or_default()) {
                Self::close_conn(
                    stream, 
                    &mut res, 
                    &req_method
                );
                break;
            }

            _ = stream.write_all(&res.serialize(&req_method));
            
            let mut record = Record::new(); 

            record.set_level(LogLevel::Info);
            record.set_message("Request processed successfully");
            
            log.push(record);
            log.flush();
        }
    }

    fn should_close_conn(value: &str) -> bool {
        if value.to_lowercase() == "close" {
            return true;
        }

         false
    }

    fn close_conn(
        stream: &mut TcpStream, 
        res: &mut Response, 
        method: &Method
    ) {
        let mut headers = HashMap::new();

        headers.insert("Connection".to_string(), "close".to_string());
        res.set_headers(headers);

        _ = stream.write_all(&res.serialize(&method));
        if let Err(error) = stream.shutdown(std::net::Shutdown::Write) {
            eprintln!("Couldn't shutdown the connection: {error}");
        }
    }
}