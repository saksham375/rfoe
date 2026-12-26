pub mod app;
pub mod grpc;
pub mod models;
pub mod routes;
pub mod state;
pub mod store;
pub mod weather_ingest;

include!(concat!(env!("OUT_DIR"), "/rfoe.rs"));
