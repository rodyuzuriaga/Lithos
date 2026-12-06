use bitflags::bitflags;
use serde::{Deserialize, Serialize};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(transparent)]
    pub struct NodeFlags: u32 {
        const DIR = 1 << 0;
        const HIDDEN = 1 << 1;
        const SYSTEM = 1 << 2;
        const SYMLINK = 1 << 3;
        const REPARSE_POINT = 1 << 4;
        const CLOUD_PLACEHOLDER = 1 << 5;
        const HARDLINK_DUP = 1 << 6;
        const ACCESS_DENIED = 1 << 7;
        const APP_BUNDLE = 1 << 8;
        const ARCHIVE = 1 << 9;
        const INSTALLER = 1 << 10;
        const VIRTUAL_DISK = 1 << 11;
        const DEV_CACHE = 1 << 12;
    }
}

impl NodeFlags {
    pub fn to_labels(self) -> Vec<&'static str> {
        let mut labels = Vec::new();
        if self.contains(Self::HIDDEN) {
            labels.push("OCULTO");
        }
        if self.contains(Self::SYSTEM) {
            labels.push("SISTEMA");
        }
        if self.contains(Self::CLOUD_PLACEHOLDER) {
            labels.push("NUBE");
        }
        if self.contains(Self::SYMLINK) || self.contains(Self::REPARSE_POINT) {
            labels.push("ENLACE");
        }
        if self.contains(Self::HARDLINK_DUP) {
            labels.push("HARDLINK");
        }
        if self.contains(Self::ACCESS_DENIED) {
            labels.push("SIN ACCESO");
        }
        if self.contains(Self::VIRTUAL_DISK) {
            labels.push("DISCO VIRTUAL");
        }
        if self.contains(Self::DEV_CACHE) {
            labels.push("CACHE DEV");
        }
        if self.contains(Self::APP_BUNDLE) {
            labels.push("APLICACION");
        }
        if self.contains(Self::INSTALLER) {
            labels.push("INSTALADOR");
        }
        if self.contains(Self::ARCHIVE) {
            labels.push("COMPRIMIDO");
        }
        labels
    }
}
