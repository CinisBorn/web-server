# Description 

A web server written in Rust for learning purposes.

The project is still under active development; however, it is not production-ready.

The project is built upon several independently developed crates, created as part of the same learning journey. The goal is to develop a web server from the ground up while understanding the underlying concepts and mechanisms of HTTP servers.

The parser, router, and connection components are now standalone crates. You can find their repositories here:
[parser](https://github.com/CinisBorn/http-parser)
[router](https://github.com/CinisBorn/http-router)
[tcp-connection](https://github.com/CinisBorn/tcp-connection)

# Organization

The project is organized in modules with defined roles. In the present moment, the
server contains three main modules:

## lib.rs 

The server library.

The library provides every necessary tool for server management, including
many utilities, types, configurations and so on...

## pool.rs

The thread pool.

The server processes requests concurrently with OS threads (workers) managed by
the thread pool.

A summary of thread pool role:

- The thread pool creates and manages workers.
- Workers are operating system threads.
- Workers receive and execute jobs.

## workers.rs

The server workers.

A worker processes a request, handle possible errors, and sends back a response to
the client. 

# A close look

The following sections will describe in details the aspect of each module and why
certain decisions was made.

## The thread pool

The thread pool allows the server to process multiple connections concurrently. The maximum number of simultaneously processed jobs is determined by the number of workers.

The role of thread pool is spawn a number of OS thread specificied by the caller (if none value is provided, a default value is used) named of `Workers` and manage it.

## Thread-safety

The server uses thread-safe synchronization mechanisms to coordinate access to shared resources and safely communicate between threads. This prevents data races and ensures that shared data is accessed according to the synchronization rules.

## Communication

When a TCP connection is accepted, the server creates a new job containing the connection's TcpStream and sends it to the thread pool. An available worker receives the job and processes the connection.

## Server shutdown

Before to shutdown the server, a `Message::Shutdown` is send to every worker, then the following process starts:

1. Stop accepting new connections.
2. Send shutdown messages to the workers.
3. Workers finish their current jobs.
4. Workers receive their shutdown messages and terminate.
5. The thread pool joins the worker threads.
6. The server finishes shutting down.

### Why sync_channel instead of channel?

`std::sync::mpsc::channel` provides an unbounded queue. This means incoming jobs can accumulate indefinitely when the workers cannot process them fast enough, potentially exhausting server resources.

`std::sync::mpsc::sync_channel` have a internal queue where a number of request is queued until a worker is free for processing the request. If the queue is already full, an HTTP response with status code of `503`(Service Unavailable) is returned to the client.

Note that the server `try_send` before to returns a response with status code `503`.

# Workers

A worker is merely a OS thread managed by the thread pool. Once the worker starts processing a request, several steps occurs:

- the worker parser the request with [http - parser](https://github.com/CinisBorn/http-parser), a crate developed by me for this project.

- The worker checks whether the request contains the `Connection: close` directive. When present, the connection is closed after the current HTTP exchange. Otherwise, the connection remains open for subsequent requests, provided the client doesn't close it.

- The worker will try match the route against a registered route with [http-router](https://github.com/CinisBorn/http-router) developed by me for this project. If a route isn't found, an HTTP response is send to the client with the status code of `404`.

- A corresponding HTTP response is send to the client. The exact response depend on handle registered with the router.

You can see an usage exemplo of this project cloning the project with:

```shell
gh repo clone CinisBorn/web-server
```

# Library

The library exposes utilities, types, and configurations for managing the server. Before starting the server, the caller must register the routes that will handle incoming requests:
```rust
use web_server::{Router, Response};

fn main() {
    let mut router = Router::new();

    router.get("/test", |req, params| {
        // By default, the response status code is `200 OK`.
        let mut response = Response::new();
        // A handle must return a response
        response
    })
}
```

It's possible to define a serie of policy configuration as:

- *timeouts*: 
    - Read timeout: The server fails to receive data within the configured period. Depending on the request state, it may respond with 408 Request Timeout.
    - Write timeout: The server fails to write data to the client within the configured period. The server generally cannot guarantee to send a 408 response because writing to the client is precisely what failed.
- *listener*: The caller can define a listener to the server. If no listener is provided, the server will create one and use it.
- *worker*: The caller can define the number of workers will be spawned. There is no limit, but note that too much worker can consume a large amount of memory.

Other configuration options are available but are not covered here for the sake of simplicity. Refer to the API documentation for additional information.