use std::io::Write;
use std::net::TcpStream;

use cinis_http_core::Method;
use cinis_http_core::response::Response;

use cinis_http_parser::response::Serializer;

/// Serializes an HTTP response and writes it to the client's TCP stream.
///
/// The response is serialized according to the provided HTTP method
/// before being transmitted through the connection.
///
/// # Errors
///
/// Returns a [`std::io::Error`] if writing the serialized response
/// to the TCP stream fails.
pub fn send_response(
    stream: &mut TcpStream,
    response: Response,
    method: Method,
) -> std::io::Result<()> {
    let mut serializer = Serializer::new(response, method);
    let serialized = serializer.serialize();

    stream.write_all(&serialized)
}

/// Shuts down the writing half of the TCP connection.
///
/// After shutdown, no further data can be written to the connection.
/// The reading half remains available.
///
/// # Errors
///
/// Prints an error to stderr if shutting down the writing half fails.
pub fn shutdown_write(stream: &mut TcpStream) {
    if let Err(error) = stream.shutdown(std::net::Shutdown::Write) {
        eprintln!("Couldn't shutdown the connection: {error}");
    }
}
