//! The Print Service's printers coming and going: each has a Clearinghouse
//! entry from when it is added, whether or not the service is started, and
//! the entry goes with it.

use super::Server;
use crate::chs::{property, Name};
use crate::exec::selfreg::Refused;
use crate::print::settings::Model;

/// Why a printer was not added.
#[derive(Debug)]
pub enum NotAdded {
    Exists,
    /// Its name cannot be registered.
    Clearinghouse(Refused),
    Spooler(crate::prefix::Error),
}

impl std::fmt::Display for NotAdded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotAdded::Exists => f.write_str("A printer of that name already exists."),
            NotAdded::Clearinghouse(e) => write!(f, "{e}"),
            NotAdded::Spooler(e) => write!(f, "{e}"),
        }
    }
}

impl Server {
    /// Add a printer and register it as a print service.
    pub fn add_printer(&self, name: &str, description: &str) -> Result<(), NotAdded> {
        let (n, me) = (Name::parse(name, &self.chs.default), Name::parse(&self.name(), &Name::default()));
        if self.spool.printer(name).map_err(NotAdded::Spooler)?.is_some() {
            return Err(NotAdded::Exists);
        }
        if crate::xns::is_another_object(&self.chs, &n, &me, property::PRINT_SERVICE, &[self.processor()]) {
            return Err(NotAdded::Clearinghouse(Refused::InUse));
        }
        if !self.spool.add_printer(name).map_err(NotAdded::Spooler)? {
            return Err(NotAdded::Exists);
        }
        if let Err(e) = self.register_printer(&n, &me, description) {
            let _ = self.spool.delete_printer(name);
            return Err(NotAdded::Clearinghouse(e.into()));
        }
        self.refresh_services();
        Ok(())
    }

    /// The server's own entry is the services' to make.
    fn register_printer(&self, n: &Name, me: &Name, description: &str) -> crate::chs::Result<()> {
        if n.same(me) {
            return Ok(());
        }
        let at = self.service_address(n, property::PRINT_SERVICE);
        crate::xns::register_service(&self.chs, n, at, property::PRINT_SERVICE)?;
        if !description.is_empty() {
            crate::xns::enter_service(&self.chs, n, at, property::PRINT_SERVICE, description)?;
        }
        crate::xns::set_print_color(&self.chs, n, Model::default().has_color())
    }

    /// Make a printer another model, and say in its Clearinghouse entry
    /// whether it has color.
    pub fn set_printer_model(&self, name: &str, model: Model) -> Result<(), crate::prefix::Error> {
        self.spool.set_model(name, model)?;
        let me = Name::parse(&self.name(), &Name::default());
        // Set again when the services are next made, if it fails.
        let _ = crate::xns::set_print_color(&self.chs, &Name::parse(name, &me), model.has_color());
        Ok(())
    }

    /// Delete a printer, with its documents and its print service entry.
    pub fn delete_printer(&self, name: &str) -> Result<(), crate::prefix::Error> {
        self.spool.delete_printer(name)?;
        self.unregister("Print Service", name, property::PRINT_SERVICE);
        self.refresh_services();
        Ok(())
    }

    /// The address the entry of a service of this server's gives: the
    /// server's, or a printer's own.
    pub fn service_address(&self, n: &Name, prop: u32) -> crate::xns::idp::Addr {
        let at = self.courier_address();
        if prop != property::PRINT_SERVICE {
            return at;
        }
        let me = Name::parse(&self.name(), &Name::default());
        let printers = self.spool.printers().unwrap_or_default();
        printers.iter().find(|p| Name::parse(&p.name, &me).same(n)).map_or(at, |p| crate::xns::printing::address(&printers, p, &me, at))
    }
}
