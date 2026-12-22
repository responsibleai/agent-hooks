// Copyright (c) Microsoft. All rights reserved.

//! The numbered spec 0.8 CTK, exercised as an external consumer of the SDK.

mod assert;
mod declaration;
mod harness;
mod runner;
mod scripts;
mod vector;

pub use runner::{run_vector, Status};
pub use vector::{load_vectors, Vector};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
