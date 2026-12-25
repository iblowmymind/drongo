### The PC File Service page: net shares, sessions and open files

## Net shares: directories PCs may use.
pc-file-service-shares = Net Shares
pc-file-service-no-shares = No net shares
pc-file-service-col-name = Name
pc-file-service-col-directory = Directory
pc-file-service-col-rights = Permissions
pc-file-service-col-password = Password
pc-file-service-col-users = In use by
pc-file-service-password-yes = Yes
pc-file-service-password-no = No
pc-file-service-rights-read = Read
pc-file-service-rights-write = Write
pc-file-service-rights-read-write = Read and write
pc-file-service-rights-write-create = Write and create
pc-file-service-rights-read-write-create = Read, write and create

pc-file-service-add-ask = Add Net Share…
pc-file-service-add-title = Add Net Share
pc-file-service-add-button = Add
# $name is where the directory is, as "Office: Tom/Reports".
pc-file-service-added = Added a net share for { $name }
pc-file-service-change-ask = Change…
# $name is the net share's name.
pc-file-service-change-title = Change { $name }
pc-file-service-change-button = Change
pc-file-service-changed = Changed net share { $name }
pc-file-service-remove-ask = Remove…
pc-file-service-remove-title = Remove Net Share
# $count is how many PCs use it.
pc-file-service-remove-text = { $count ->
    [0] Remove net share { $name }?
    [one] Remove net share { $name }? { $count } PC is using it and will be disconnected from it.
   *[other] Remove net share { $name }? { $count } PCs are using it and will be disconnected from it.
}
pc-file-service-remove-button = Remove
pc-file-service-removed = Removed net share { $name }

pc-file-service-row-volume = Volume
pc-file-service-row-pathname = Directory
pc-file-service-pathname-hint = Drawer/Folder
pc-file-service-row-share-name = Name
pc-file-service-share-name-hint = Same as the directory
pc-file-service-row-rights = Permissions
pc-file-service-row-password = Password
pc-file-service-password-none = None
pc-file-service-password-keep = Keep
pc-file-service-password-set = Set

## The service's name and limit.
pc-file-service-settings = Settings
pc-file-service-row-name = Name on the PC network
pc-file-service-row-limit = Sessions at once
# $most is the highest number allowed.
pc-file-service-limit-hint = 1 to { $most }
pc-file-service-saved-settings = Saved the PC File Service's settings
pc-file-service-settings-title = Save Settings
pc-file-service-settings-text = { $count ->
    [one] The service starts again and disconnects { $count } PC.
   *[other] The service starts again and disconnects { $count } PCs.
}
pc-file-service-settings-button = Save

## Who is connected, and the files they have open.
pc-file-service-sessions = Sessions
pc-file-service-no-sessions = No PCs connected
pc-file-service-col-pc = PC
pc-file-service-col-start = Connected
pc-file-service-col-last = Last active
pc-file-service-files = Open Files
pc-file-service-no-files = No open files
pc-file-service-col-file = File
pc-file-service-col-locks = Locks
pc-file-service-close-ask = Close File…
pc-file-service-close-title = Close File
# $name is where the file is; $users the PCs that have it open.
pc-file-service-close-text = Close { $name }? { $users } may lose changes.
pc-file-service-close-button = Close File
pc-file-service-closed = Closed { $name }

## Statistics.
pc-file-service-statistics = Statistics
pc-file-service-no-statistics = The PC File Service is not started
pc-file-service-operations = Operations
pc-file-service-col-what = Statistic
pc-file-service-col-value = Value
pc-file-service-operation-connections = Net shares connected
pc-file-service-operation-opened = Files opened
pc-file-service-operation-listed = Directories listed
pc-file-service-operation-created = Files created
pc-file-service-operation-deleted = Files deleted
pc-file-service-operation-written = Writes
pc-file-service-operation-read = Reads
pc-file-service-sessions-ended = Sessions
pc-file-service-shortest = Shortest
pc-file-service-longest = Longest
pc-file-service-average = Average
pc-file-service-reset = Reset
pc-file-service-reset-done = Statistics reset
# $time is a date and time.
pc-file-service-since = Since { $time }

pc-file-service-status-shares = { $count ->
    [one] { $count } net share
   *[other] { $count } net shares
}
pc-file-service-status-sessions = { $count ->
    [one] { $count } PC connected
   *[other] { $count } PCs connected
}
