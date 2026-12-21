//! Foreign domains in the Clearinghouse, which tells every Mail Service of
//! the internetwork which of them is the gateway to one (SDS 14
//! `MGWCHImplA` and `MGWCHImplB`; Services 11.2 uses the same properties).
//!
//! A domain's entry is the object `<domain><organization>`, cut to 40
//! characters, of the domain "..." of the organization "...": property
//! 10011 is a comment, 20006 the group of its gateways' Mail Services, and
//! 20007 the domain's own name, since two may be cut to the same entry.

use crate::chs::{self, name_item, property, string_item, Database, Name};

/// The domain and organization the entries are in, which SDS 14's
/// Clearinghouse makes at its cold start (`CHServerColdStart`).
const RESERVED: &str = "...";

/// The longest object name.
const MAX_OBJECT: usize = 40;

/// The entry of a foreign domain (`MakeSquashedName`).
pub fn entry(domain: &str, organization: &str) -> Name {
    let object: String = domain.chars().chain(organization.chars()).take(MAX_OBJECT).collect();
    Name::new(&object, RESERVED, RESERVED)
}

/// What property 20007 holds: the foreign domain as a name with no object.
pub fn own_name(domain: &str, organization: &str) -> Vec<u16> {
    name_item(&Name::new("", domain, organization))
}

/// Whether an entry found is this domain's (`DoubleCheckXNSRoutingInfo`).
pub fn is_of(item: &[u16], domain: &str, organization: &str) -> bool {
    let bytes = |w: &[u16]| w.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
    bytes(item).eq_ignore_ascii_case(&bytes(&own_name(domain, organization)))
}

fn already(r: chs::Result<Name>) -> chs::Result<()> {
    match r {
        Ok(_) | Err(chs::Error::Update { .. }) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Register `gateway` as a gateway to a foreign domain (`AddMapping`).
pub fn add(db: &Database, domain: &str, organization: &str, gateway: &Name) -> chs::Result<()> {
    db.create_organization(RESERVED)?;
    db.create_domain(RESERVED, RESERVED)?;
    let e = entry(domain, organization);
    already(db.create_object(&e))?;
    db.set_item(&e, property::MAIL_GATEWAY, &string_item(&format!("Mail Gateway to {domain}:{organization}")))?;
    if db.retrieve_members(&e, property::FOREIGN_DOMAIN_GATEWAYS).is_ok() {
        already(db.add_member(&e, property::FOREIGN_DOMAIN_GATEWAYS, gateway))?;
    } else {
        db.add_group(&e, property::FOREIGN_DOMAIN_GATEWAYS, std::slice::from_ref(gateway))?;
    }
    db.set_item(&e, property::FOREIGN_DOMAIN_NAME, &own_name(domain, organization))?;
    Ok(())
}

/// Take `gateway` off a foreign domain's entry, and the entry away with the
/// last gateway (`DeleteMapping`).
pub fn delete(db: &Database, domain: &str, organization: &str, gateway: &Name) -> chs::Result<()> {
    let e = entry(domain, organization);
    let Ok((_, gateways)) = db.retrieve_members(&e, property::FOREIGN_DOMAIN_GATEWAYS) else { return Ok(()) };
    if gateways.iter().all(|g| g.same(gateway)) {
        return db.delete_object(&e).map(|_| ());
    }
    already(db.delete_member(&e, property::FOREIGN_DOMAIN_GATEWAYS, gateway))
}

/// The gateways to a domain (`LookupRoutingInfo`), None if it is not
/// registered as foreign.
pub fn gateways(db: &Database, domain: &str, organization: &str) -> Option<Vec<Name>> {
    let e = entry(domain, organization);
    let (_, item) = db.retrieve_item(&e, property::FOREIGN_DOMAIN_NAME).ok()?;
    let (_, gateways) = db.retrieve_members(&e, property::FOREIGN_DOMAIN_GATEWAYS).ok()?;
    is_of(&item, domain, organization).then_some(gateways)
}

#[cfg(test)]
mod tests;
