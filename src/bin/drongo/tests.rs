use super::*;

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

fn runs(s: &str) -> Option<(Startup, Shows)> {
    match parse(&words(s))? {
        Command::Run { startup, shows, .. } => Some((startup, shows)),
        Command::Help | Command::Version | Command::AddToken { .. } => None,
    }
}

#[test]
fn the_executive_is_on_the_terminal_only_when_asked_for() {
    assert_eq!(runs("prefix"), Some((Startup::Normal, Shows::Events)));
    assert_eq!(runs("prefix --executive"), Some((Startup::Normal, Shows::Executive)));
    assert_eq!(runs("prefix --interrupt --executive"), Some((Startup::Interrupted, Shows::Executive)));
    for bad in ["", "--executive", "prefix --exec", "prefix other", "prefix --add-token name"] {
        assert_eq!(parse(&words(bad)), None, "{bad}");
    }
}

/// The unit in packaging/ starts the server as a service needs it: with
/// no terminal, on the folder systemd makes for it, not as root.
#[test]
fn the_sample_systemd_unit_runs_the_server_this_program_understands() {
    let unit = include_str!("../../../packaging/drongo.service");
    let value = |key: &str| unit.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).unwrap_or_default();
    let (program, args) = value("ExecStart").split_once(' ').unwrap();
    assert!(program.ends_with("/drongo"), "{program}");
    assert_eq!(runs(args), Some((Startup::Normal, Shows::Events)));
    assert_eq!(args, format!("/var/lib/{}", value("StateDirectory")));
    assert_eq!(value("DynamicUser"), "yes");
}
