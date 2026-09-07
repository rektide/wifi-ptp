//! Read-only Linux PHC discovery and finite, provenance-preserving observations.

#[cfg(not(all(
    target_os = "linux",
    target_pointer_width = "64",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
compile_error!("wiptpn-phc currently verifies only 64-bit Linux x86_64 and aarch64 ABIs");

pub mod abi;
pub mod device;
pub mod inventory;
pub mod metadata;
pub mod observation;
pub mod status;
