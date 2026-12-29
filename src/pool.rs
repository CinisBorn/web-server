//! A thread pool for processing HTTP connections concurrently.
//!
//! The pool starts a fixed number of worker threads. Incoming connections
//! are submitted as jobs through a message channel, and workers process
//! those jobs using the shared router.
//!
//! The pool owns the worker threads and coordinates their shutdown when
//! it is dropped.

use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};

use cinis_http_core::response::Response;
use cinis_http_parser::response::Serializer;
use cinis_http_router::Router;

use crate::RequestConfig;
use crate::workers::Worker;

type Workers = Vec<Worker>;

/// Protocol commucation among workers
pub(crate) enum Message<T> {
    /// Handle requests
    NewJob(T),
    /// Shutdown a worker
    Shutdown,
}

/// A thread pool for workers management.
pub(crate) struct ThreadPool {
    workers: Workers,
    sender: SyncSender<Message<TcpStream>>,
}

impl ThreadPool {
    /// Submits a message to the worker pool.
    ///
    /// # Panics
    ///
    /// Panics if all receivers have been dropped and the message cannot
    /// be sent.
    pub(crate) fn execute(&self, message: Message<TcpStream>) {
        use cinis_http_core::response::StatusCode::ServiceUnavailable;

        match self.sender.try_send(message) {
            Err(TrySendError::Full(Message::NewJob(mut stream))) => {
                let mut response = Response::default();

                response.set_status(ServiceUnavailable);
                response.set_body(b"Service Unavailable");

                let mut serializer = Serializer::new(response, cinis_http_core::Method::GET);

                _ = stream.write_all(&serializer.serialize());
            }

            Err(TrySendError::Disconnected(_)) => {
                // The receiver has disconnected.
                // Log the failure or handle it appropriately.
            }

            _ => {}
        }
    }

    /// Creates a thread pool with the specified number of workers.
    ///
    /// All workers share the provided router.
    ///
    /// # Arguments
    ///
    /// * `size` - Number of worker threads to create. Must be greater
    ///   than zero.
    /// * `router` - Router shared by all workers.
    ///
    /// # Panics
    ///
    /// Panics if `size` is zero.
    pub(crate) fn new(size: usize, router: Arc<Router>, req_config: Option<RequestConfig>) -> Self {
        assert!(size > 0);

        let (sender, receiver) = sync_channel::<Message<TcpStream>>(size);
        let receiver = Arc::new(Mutex::new(receiver));

        let mut workers: Vec<Worker> = Vec::new();
        let req_config = Arc::new(req_config.unwrap_or_default());

        for _ in 0..size {
            let receiver = Arc::clone(&receiver);
            let router = Arc::clone(&router);
            let req_config = Arc::clone(&req_config);

            let handle = std::thread::spawn(move || {
                loop {
                    let request = receiver.lock().unwrap().recv().unwrap();

                    if let Message::NewJob(mut stream) = request {
                        Worker::handle_connection(&mut stream, &router, &req_config);
                    } else {
                        break;
                    }
                }
            });

            workers.push(Worker::new(handle));
        }

        Self { workers, sender }
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        for _ in &self.workers {
            self.sender.send(Message::Shutdown).unwrap();
        }

        for worker in self.workers.drain(..) {
            worker.join().unwrap();
        }
    }
}
