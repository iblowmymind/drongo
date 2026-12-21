## The Activity page: every change made through the manager (src/ui/pages/activity.rs).

activity-title = Activity
activity-copy-csv = Copy as CSV
# Table columns, also the headers of the CSV copy.
activity-column-time = Time
activity-column-server = Server
# The outcome of a change that worked, in the table.
activity-done = Done
# The outcome of a change that worked, in the CSV copy.
activity-filter = Server or change
activity-column-change = Change
activity-column-result = Result
activity-all-results = All results
activity-failed = Failed
activity-status = { $count ->
    [one] { $count } change
   *[other] { $count } changes
}, { $failed } failed
