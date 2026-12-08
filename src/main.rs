use std::net::TcpListener;
use server::{
    Router,
    Response,
    Server
};

const DEFAULT_ADDR: &'static str = "0.0.0.0:7878";

fn main() {
    let mut router = Router::new();
    let listener = TcpListener::bind(DEFAULT_ADDR).unwrap();

    router.get("/test", |_,_| {
        Response::default()
    });

    router.head("/test", |_,_| {
        Response::default()
    });

    router.head("/test", |_, _| {
        Response::default()
    });

    let mut server = Server::new(DEFAULT_ADDR);

    server.set_listener(listener);
    server.start(router, None).unwrap();
}