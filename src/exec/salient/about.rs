//! What each command does, for the SE Executive's [?] menu.

use crate::catalog::Service;

/// One sentence or two on a command, where its words don't say it all.
pub fn about(context: Option<Service>, words: &str) -> &'static str {
    match context {
        None => server(words),
        Some(Service::Clearinghouse) => clearinghouse(words),
        Some(Service::Mail) => mail(words),
        Some(_) => "",
    }
}

fn server(words: &str) -> &'static str {
    match words {
        "Enable" => "Lets you use your System Administrator privileges, which most commands that change something need.",
        "Disable" => "Gives up your System Administrator privileges until you enable again.",
        "Install Service" => "Adds a service to this server.  It runs once it is started.",
        "Expunge Service" => "Takes a service off this server, with all it keeps.",
        "Activate Service" => "Has a service start whenever the server does.",
        "Deactivate Service" => "Keeps a service from starting when the server does.",
        "Run Service" | "Start Service" => "Starts a service that is installed.",
        "Stop Service" | "Unload Service" => "Stops a service.  Nobody can use it until it is started again.",
        "List Services" => "Lists the services on this server and the state each is in.",
        "List Executives" => "Lists who is administering this server, and from where.",
        "List Stations" => "Lists the machines heard on the network.",
        "Change Profile" => "Changes the server's name, network and other settings.",
        "Show Profile" => "Shows the server's name, network and other settings.",
        "Register Server" => "Writes the server's entry in the Clearinghouse.",
        "Stop Server" => "Stops every service and the server itself.",
        "Show Logged On User" => "Shows who you are logged on as and whether you are enabled.",
        "Show Connection Statistics" => "Shows the connections to this server and what went over them.",
        "Show Server Log" => "Shows what the server and its services have logged.",
        "Scavenge" | "Run Scavenger" => "Checks a volume's files and repairs what is damaged.",
        "Copy Volume" => "Copies all of one volume to another.",
        "Add Management Token" => "Makes a secret by which a program may use the management interface.",
        "Delete Management Token" => "Takes back a management secret: programs that use it are refused.",
        "Set Remote Directory" => "Sets the File Service folder that files are retrieved from and stored in.",
        "Retrieve Files" => "Copies files from the remote directory to this server.",
        "Store Files" => "Copies files from this server to the remote directory.",
        "Run Files" => "Runs files of commands that are on this server.",
        _ => "",
    }
}

fn clearinghouse(words: &str) -> &'static str {
    match words {
        "Backup" => "Copies this Clearinghouse's database to the file drawer \"Clearinghouse\" on a File Service.",
        "Restore" => "Replaces this Clearinghouse's database with a copy made by Backup.",
        "Enable Manual Registration" => "Lets services be added by hand, for those that do not register themselves.",
        "Compare Databases" => "Compares this Clearinghouse with another that serves the same domains, and gives each what it lacks.",
        "Add Alias" => "Gives something in the Clearinghouse a second name.",
        "Add Domain" => "Has this Clearinghouse serve a domain: a copy, if another Clearinghouse has it, or a new one.",
        "Delete Domain" => "Takes a domain off this Clearinghouse.",
        "Add Group" => "Adds a group, to which users and other groups can belong.",
        "Add Member" => "Adds a user, a group or a pattern such as * to a group.",
        "Delete Member" => "Takes a member out of a group.",
        "Add User" => "Adds a user, who can then log on.",
        "Change User" => "Changes a user's description and home File Service.",
        "Change Password" => "Gives a user a new password.  The old one need not be known.",
        "Add Workstation" => "Adds a workstation's entry: its network and processor numbers and description.",
        "Change Workstation" => "Changes a workstation's entry, and the workarounds the services use for that machine.",
        "Add Moderator" => "Adds someone to those who may mail to a moderated group.",
        "Delete Moderator" => "Takes someone off those who may mail to a moderated group.",
        "Change Group Moderation" => "Makes a group moderated, so that only its moderators may mail to it, or ends that.",
        "Change Default" => "Changes the domain and organization that names typed short are completed with.",
        "Change Domain Access" => "Makes a user or group an administrator of a domain, or ends that.",
        "Change Organization Access" => "Makes a user or group an administrator of an organization, or ends that.",
        "Change Group Access" => "Lets a user or group change who belongs to a group, or add and remove themselves.",
        "Delete" => "Deletes a user, group, workstation or service, with its aliases.",
        "Delete Alias" => "Deletes an alias.  What it stands for stays.",
        "List Domains" => "Lists an organization's domains.",
        "List Local Domains" => "Lists the domains this Clearinghouse serves.",
        "List Local Organizations" => "Lists the organizations this Clearinghouse serves.",
        "Show Status" => "Shows how this Clearinghouse is doing.",
        "List Members" => "Lists a group's members.",
        "List Moderators" => "Lists those who may mail to a moderated group.",
        w if w.starts_with("Add ") => "Adds the entry of a service that does not register itself.",
        w if w.starts_with("Change ") => "Changes the entry of a service that does not register itself.",
        w if w.starts_with("List ") => "Lists the names that fit a pattern: * stands for any characters.",
        w if w.starts_with("Show ") => "Shows what the Clearinghouse knows of it.",
        _ => "",
    }
}

fn mail(words: &str) -> &'static str {
    match words {
        "Add Mailboxes" => "Gives a user or group in the Clearinghouse a mailbox, and a second one if wanted.",
        "Delete Mailboxes" => "Deletes a user's mailboxes and the mail in them.",
        "List Mailboxes" => "Lists the mailboxes on this Mail Service that fit a pattern: * stands for any characters.",
        "Set Backup Parameters" => "Sets where, when and how often the mail is backed up.",
        "Show Backup Parameters" => "Shows where, when and how often the mail is backed up.",
        "Force Backup" => "Backs the mail up now.",
        "Restore Mail Service" => "Replaces the mail with a copy made by a backup.",
        "Shutdown Mail Service" => "Stops the Mail Service, at once or when those using it have finished.",
        "Show Delays" => "Shows how long messages took to be delivered.",
        "Show Other Servers" => "Shows the other Mail Services this one sends to.",
        _ => "",
    }
}
