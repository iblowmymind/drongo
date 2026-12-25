use super::super::gateway::tests::{free_address, run, server};
use crate::catalog::Service;
use crate::mail::gateway::x400::Reach;
use crate::server::Server;
use std::sync::Arc;

/// Set a server's own info with the Mail Service stopped.
fn with_info(tag: &str, private: &str, address: &str) -> Arc<Server> {
    let s = server(tag);
    let _ = s.stop_service(Service::Mail);
    let out = run(&s, &format!("mail service\radd mail gateway info\rsel\r{address}\rUS\r{private}\r{private}\rsecret\r"));
    s.start_service(Service::Mail).unwrap();
    assert!(out.contains("Enter local TSAP selector (CR for NULL):  sel\nEnter local NSAP:  "), "{out}");
    assert!(out.contains("Enter your MTA password (CR for NULL):  ******\nDone.\n"), "{out}");
    s
}

#[test]
fn a_gateways_own_info_is_added_changed_shown_and_deleted_with_what_it_leads_to() {
    let at = free_address();
    let s = with_info("x400-info", "ACME", &at);
    let out = run(&s, "mail service\rshow mail gateway info\r");
    assert!(out.contains(&format!("Country name: US\nAdministration Management Domain name: (NULL)\nPrivate Management Domain name: ACME\nTSAP Selector: sel\nNSAP: {at}\nMTA name: ACME\nMTA password: ******\nDone.\n")), "{out}");
    run(&s, "mail service\radd partner\rBell\r\rbell:102\r\r\r");
    let _ = s.stop_service(Service::Mail);
    let out = run(&s, "mail service\radd mail gateway info\rchange mail gateway info\r\r\r\rACME2\r\r\rshow mail gateway info\rdelete mail gateway info\ry\rlist partners\r*\rshow mail gateway info\r");
    assert!(out.contains("ERROR: No Change Was Made\n") && out.contains("Private Management Domain name: ACME2\nTSAP Selector: sel\n"), "{out}");
    assert!(out.contains("Warning: The associated partners and domains will be deleted.\nConfirm (Y/N):  y\nDone.\n"), "{out}");
    assert!(out.contains("Pattern:  *\nNone found.\nDone.\n") && out.contains("ERROR: No mail gateway initialized.\n"), "{out}");
}

#[test]
fn partners_and_message_domains_are_kept_by_code_names() {
    let s = with_info("x400-names", "ACME", &free_address());
    let out = run(&s, "mail service\radd partner\rBell\r\rnowhere\rbell:102\rBELLMTA\r\radd partner\rBell\r\rbell:102\r\r\r");
    assert!(out.contains("Enter remote NSAP:  nowhere\nInvalid address\n") && out.contains("ERROR: Code name already known to this Mail Service.\n"), "{out}");
    let out = run(&s, "mail service\radd message domain\rAtt\r1\rBell\rUS\rATTMAIL\radd message domain\rGe\r2\rBell\rUS\r\rGE\radd message domain\rLabs\r3\rBell\rLabs of Acme\radd message domain\rSprint\r1\radd message domain\rOwn\r2\rBell\rUS\r\rACME\r");
    assert!(out.contains("        Select one of the following\n        1    Administration Management Domain\n        2    Private Management Domain\n        3    Foreign Organization\n"), "{out}");
    assert!(out.contains("The local gateway Administration Management Domain has been replaced.\nDone.\n"), "{out}");
    assert!(out.contains("ERROR: An Administration Management Domain already exists.\n") && out.contains("ERROR: Message domain is served locally.\n"), "{out}");
    let out = run(&s, "mail service\rlist partners\rb*\rshow message domain\rlabs\rshow message domain\rGe\r");
    assert!(out.contains("Bell:\n        Message domains served:\n             Att:  Administration Management Domain\n             Ge:  Private Management Domain\n             Labs:  Foreign Organization\nDone.\n"), "{out}");
    assert!(out.contains("Foreign Organization name: Labs of Acme\n\nPrivate Management Domain name: ACME\nAdministration Management Domain name: ATTMAIL\nCountry name: US\nServed by: Bell\nDone.\n"), "{out}");
    assert!(out.contains("Private Management Domain name: GE\n\nAdministration Management Domain name: (NULL)\nCountry name: US\n"), "{out}");
    let out = run(&s, "mail service\rchange partner\rBell\r1\rtop\rother:102\rchange code name\rBell\rAT&T\rchange code name\rBell\rX\rshow partner\rAT&T\rshow status\r");
    assert!(out.contains("ERROR: Cannot find existing code name.\n"), "{out}");
    assert!(out.contains("TSAP Selector: top\nNSAP: other:102\nMTA name: BELLMTA\nMTA password: (NULL)\nMessage domains served:\n        Att\n        Ge\n        Labs\nLast attempted transfer: None\nLast Successful Transfer: None\nDone.\n"), "{out}");
    assert!(out.contains("Gateway Status:\n        Last attempted transfer: None\n"), "{out}");
    let out = run(&s, "mail service\rdelete partner\rGe\ry\rdelete message domain\rAT&T\ry\rdelete message domain\rGe\ry\rdelete partner\rAT&T\ry\rn\r");
    assert!(out.contains("ERROR: Code name must be a partner.\n") && out.contains("ERROR: Code name must be a message domain.\n"), "{out}");
    assert!(out.contains("Warning: There are still message domains attached.\nConfirm (Y/N):  n\nCommand Cancelled\n"), "{out}");
    assert!(s.mail.x400_domains().unwrap().iter().all(|d| !matches!(d.reach, Reach::Private { .. })));
    run(&s, "mail service\rdelete partner\rAT&T\ry\ry\r");
    assert_eq!((s.mail.x400_partners().unwrap().len(), s.mail.x400_domains().unwrap().len()), (0, 0));
}

#[test]
fn only_a_gateway_with_its_own_info_takes_partners() {
    let s = server("x400-none");
    let out = run(&s, "mail service\radd partner\radd message domain\rshow partner\rBell\r");
    assert_eq!(out.matches("ERROR: No mail gateway initialized.\n").count(), 2, "{out}");
    assert!(out.contains("ERROR: No such partner is known to this mail service.\n"), "{out}");
}
