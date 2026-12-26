//! Reading small PDFs that the tests write themselves, and the PDFs of the cases.

// `cfg(test)` tells the lints that helpers in here may unwrap too.
#[cfg(test)]
mod broken;
#[cfg(test)]
mod document;
#[cfg(test)]
mod encrypted;
#[cfg(test)]
mod images;
#[cfg(test)]
mod object_streams;
#[cfg(test)]
mod properties;
#[cfg(test)]
mod referee;
#[cfg(test)]
mod repeat;
#[cfg(test)]
mod shadings;
#[cfg(test)]
mod spaced;
#[cfg(test)]
mod support;
#[cfg(test)]
mod vertical;
