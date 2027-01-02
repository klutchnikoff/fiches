app-title = fiches

tab-library = Library
tab-projects = Projects
tab-doctor = Doctor

status-help = q: quit  Tab: switch view  j/k: navigate  /: search
status-help-search = Enter: confirm  Esc: clear search  Backspace: delete
status-healthy = Healthy: { $entries } entries, { $projects } projects
status-issues = { $count ->
    [one] { $count } issue found
   *[other] { $count } issues found
}

empty-library = No references in the library yet.
empty-projects = No linked projects yet.
empty-selection = Select an item to inspect its details.

label-title = Title
label-authors = Authors
label-year = Year
label-type = Type
label-doi = DOI
label-pages = Pages
label-project-path = Path
label-mappings = { $count ->
    [one] { $count } mapping
   *[other] { $count } mappings
}
label-status-ok = OK
label-status-missing = Missing
label-used-in = Used in
empty-used-in = Not linked to any project.
label-citekey = Key
label-search = Search
empty-search = No matching references.
