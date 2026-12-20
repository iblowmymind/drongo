## The server pages' names, the page shown before a server answers, and the Go To palette (src/ui/pages/mod.rs).

# A server's pages, in the sidebar and in page headers.
pages-overview = Overview
pages-services = Services
pages-clearinghouse = Clearinghouse
pages-files = File Service
pages-print = Print Service
pages-mail = Mail Service
pages-communication = External Communication
pages-routing = Internetwork Routing
pages-boot = Boot Service
pages-server-monitor = Server Monitor
pages-interactive-terminal = Interactive Terminal
pages-librarian = Librarian
pages-remote-batch = Remote Batch
pages-gateway = 850/860 Gateway
pages-comms-monitoring = Comms Monitoring
pages-adobe = Adobe
pages-network = Network & Sessions
pages-configuration = Configuration
pages-executive = Executive
pages-log = Event Log
pages-security = Security

# A server page before the first poll has answered.
pages-connecting = Connecting…
pages-not-set-up = This server has not been set up yet.
pages-not-connected = Not connected
pages-not-connected-hint = The manager keeps trying. Check that the server is running and that its address and token are right (File › Edit Server…).

# The fleet-wide pages, as the Go To palette lists them.
pages-dashboard = Dashboard
pages-alarms = Alarms
pages-activity = Activity
pages-console = API Console
pages-preferences = Preferences

# Go To palette entries. $server is the server's name; $page a page's name.
pages-goto-page = { $server } › { $page }
# $name is the printer's name.
pages-goto-printer = { $server } › Printer { $name }
# $name is the file drawer's name, $volume its volume's.
pages-goto-drawer = { $server } › Drawer { $name } on { $volume }
pages-goto-mailbox = { $server } › Mailbox { $name }
pages-goto-port = { $server } › Port { $name }
# $name is the service's name, as the server gives it.
pages-goto-service = { $server } › { $name }
