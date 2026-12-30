#![deny(warnings)]

//! Execute the production inspection request parser on the Windows host. No serial port, external Flash device, or firmware image is required.

#[path = "../src/flash_request.rs"]
mod flash_request;