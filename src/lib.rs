// SPDX-License-Identifier: MIT OR Apache-2.0
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../README.md")]

/// The server half in full (adapters, limits, edge mode, TLS), for what the top level does not re-export.
pub use httpant_server as server;

/// The client half in full.
pub use httpant_client as client;

pub use httpant_client::{Client, ClientAdapter, Resolve};
pub use httpant_server::{RunningServer, ServeOptions, Server, ServerAdapter};

// Everything the two halves share: the `http` crate's types, `Body`, `Error` and `Result`, `IntoResponse`, `Handler`, `Router`, `Capabilities`.
pub use httpant_core::*;

/// Running HTTPAnt in production: routing, errors, shutdown, layers, limits, TLS and what is not offered.
#[doc = include_str!("guide.md")]
pub mod guide {}

/// Moving from `web-server-abstraction`, and what to check between releases.
#[doc = include_str!("upgrading.md")]
pub mod upgrading {}
