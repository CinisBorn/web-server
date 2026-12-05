use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, sync::OnceLock};

use server::{
    RequestConfig, Response, ResponseData, Router, Server, StatusCode
};

static SIGNAL: OnceLock<bool> = OnceLock::new();
static ADDR: &'static str = "127.0.0.1:8080";

fn run() {
    SIGNAL.get_or_init(|| {
        let mut router = Router::new();
        let listener = TcpListener::bind(ADDR).unwrap();
        let mut req_config = RequestConfig::default();

        req_config.set_request_line_max_size(50); // bytes
        req_config.set_header_max_size(128); // 128 bytes
        req_config.set_max_body_size(1024); // 1 kib
        req_config.set_max_num_headers(5);
        
        router.get("/test", |_,_| {
            let mut res = Response::default();
            res.set_status(StatusCode::Ok);

            res
        });

        std::thread::spawn(move || {
            let mut server = Server::new(ADDR);

            server.set_listener(listener);
            server.start(router, Some(req_config)).unwrap();
        });

        true
    });
}

#[test]
fn only_request_line() {
    run();
    
    let mut src = TcpStream::connect(ADDR).unwrap();
    src.write_all(b"GET /test HTTP/1.1\r\n\r\n").unwrap();

    let mut buf = String::new();
    src.read_to_string(&mut buf).unwrap();

    assert!(buf.starts_with("HTTP/1.1 200"));
}