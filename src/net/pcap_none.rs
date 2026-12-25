//! `pcap` in a browser, where there is no Ethernet adapter.

use super::Port;

fn none<T>() -> Result<T, String> {
    Err("There are no Ethernet adapters here.".into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub description: String,
}

impl Device {
    pub fn label(&self) -> String {
        self.name.clone()
    }
}

pub fn adapters() -> Result<Vec<Device>, String> {
    none()
}

pub fn device(_name: &str) -> Result<Device, String> {
    none()
}

pub fn port(_device: &str, _local: [u8; 6]) -> Result<Port, String> {
    none()
}
