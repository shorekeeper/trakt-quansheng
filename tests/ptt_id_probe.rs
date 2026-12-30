#![deny(warnings)]

//! Windows execution of the production MDC1200 and TID16 codecs.
//! The production module contains independent bit-level recovery tests, CRC reference calculations and exhaustive station-number checks. No modem, RF register, audio source or external dependency is linked.

#[path = "../src/ptt_id.rs"]
mod ptt_id;