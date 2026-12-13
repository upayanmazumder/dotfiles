//! Automatic sign-in for the open campus Wi-Fi captive portal on this laptop.
//!
//! The daemon signs in only on open networks with a campus name, and only when
//! the intercept points at the campus portal. It never leaves a network that
//! the user chose.

pub mod config;
pub mod credentials;
pub mod daemon;
pub mod http;
pub mod nm;
pub mod policy;
pub mod portal;
pub mod schedule;
pub mod ssid;
pub mod status;
