## The Alarms page: every open alarm on every server (src/ui/pages/alarms.rs).

alarms-page-title = Alarms
alarms-page-acknowledge-all = Acknowledge All
alarms-page-copy-csv = Copy as CSV
alarms-page-tab-open = Open
alarms-page-acknowledge = Acknowledge

# Table columns, also the headers of the CSV copy.
alarms-page-column-severity = Severity
alarms-page-column-server = Server
alarms-page-column-source = Source
alarms-page-column-condition = Condition
alarms-page-column-since = Since
alarms-page-column-cleared = Cleared
alarms-page-column-acknowledged = Acknowledged
alarms-page-filter = Filter
alarms-page-none-open = No open alarms
alarms-page-tab-cleared = Cleared
alarms-page-all-severities = All severities
alarms-page-open-page = Open { $page }
alarms-page-status = { $open } open, { $acknowledged } acknowledged

# For a damaged database of the server's. $database is its name, such as
# "Clearinghouse Service"; $made a date and time.
alarms-page-restore = Put Back Last Good Copy…
alarms-page-restore-title = Put Back { $database }
alarms-page-restore-text = The copy of { $made } is put back when the server next starts. Changes made since then are lost.
alarms-page-restore-button = Put Back
alarms-page-restore-done = Restart the server to put back { $database }
