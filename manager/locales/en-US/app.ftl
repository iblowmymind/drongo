## The manager's window: src/ui/mod.rs

app-title = Drongo Manager
app-no-window = cannot open a window ({ $error })
app-settings-unreadable = Your saved servers could not be read, so none are shown. Nothing was overwritten. ({ $error })
app-settings-no-home = Settings can't be saved: there is no home folder.
app-settings-not-saved = Settings could not be saved: { $error }
# A change made on a server, as a note in the corner. $change says what it did ("Started Mail Service").
app-change-done = { $server }: { $change }
app-change-failed = { $server }: { $change } failed. { $error }
# A new server was set up. $name is its Clearinghouse name, $network its network number.
app-set-up-kept = { $server } is set up as { $name } on network { $network }; its admin token is saved in place of the setup token.
app-set-up-this-run = { $server } is set up as { $name } on network { $network }; its admin token is used for this run only; add the server to keep it.
app-removed-server = Removed { $server }. Nothing on the server changed.
app-copied-alarms = Copied the open alarms as CSV.
app-about-title = About Drongo Manager
app-about-version = Drongo Manager { $version }
app-about-text = Drongo Manager looks after your Drongo servers. To add one you need its address and a token, which you make at the server's Executive with Add Management Token.

## Toolbar
app-add-server = Add Server
app-refresh = Refresh
app-refresh-hint = Refresh every server now (F5)
app-search = Search
# The alarm count at the toolbar's right.
app-alarm-count = { $alarms ->
    [0] { $warnings ->
        [0] No alarms
        [one] { $warnings } warning
       *[other] { $warnings } warnings
    }
    [one] { $warnings ->
        [0] { $alarms } alarm
        [one] { $alarms } alarm, { $warnings } warning
       *[other] { $alarms } alarm, { $warnings } warnings
    }
   *[other] { $warnings ->
        [0] { $alarms } alarms
        [one] { $alarms } alarms, { $warnings } warning
       *[other] { $alarms } alarms, { $warnings } warnings
    }
}

## Sidebar
app-sidebar-overview = Overview
app-sidebar-servers = Servers
app-sidebar-tools = Tools
app-dashboard = Dashboard
app-alarms = Alarms
app-activity = Activity
app-api-console = API Console
app-preferences = Preferences
app-edit-server = Edit Server…
app-remove-server = Remove Server…
app-no-servers = No servers yet.

## Status bar
app-servers-online = { $total ->
    [one] { $online } of { $total } server online
   *[other] { $online } of { $total } servers online
}
app-calls-running = { $count ->
    [one] { $count } call running
   *[other] { $count } calls running
}
# $span is a span of time, such as "4 s".
app-updated-ago = Updated { $span } ago

## Add Server and Edit Server
app-add-server-title = Add Server
app-edit-server-title = Edit Server
app-server-name = Name
app-server-address = Address
app-server-token = Token
app-save = Save
app-add = Add
app-bad-address = The address is host:port, like localhost:3335.
app-server-name-taken = A server is already called { $server }.

## Go To palette
app-nothing-matches = Nothing matches.
