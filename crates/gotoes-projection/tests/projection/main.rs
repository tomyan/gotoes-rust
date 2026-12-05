//! Go's projection tests (`projection/` at d9c89c7), through the crate's
//! public items, over `gotoes-memorystore`. Each module is marked
//! `#[cfg(test)]` so that clippy reads its helpers as test code.

#[cfg(test)]
mod adversary;
#[cfg(test)]
mod counter;
#[cfg(test)]
mod errors;
#[cfg(test)]
mod fold;
#[cfg(test)]
mod fold_refusing;
#[cfg(test)]
mod loader;
#[cfg(test)]
mod public_api;
#[cfg(test)]
mod scripted;
#[cfg(test)]
mod support;
#[cfg(test)]
mod traits;
#[cfg(test)]
mod writer;
