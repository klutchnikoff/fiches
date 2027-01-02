app-title = fiches

tab-library = Library
tab-projects = Projects
tab-acquire = Acquire
tab-doctor = Doctor

status-help = q: quit  Tab: switch view  j/k: navigate  /: search  a: acquire  ,: prefs  ?: help
status-help-search = Enter: confirm  Esc: clear search  Backspace: delete
status-help-acquire-input = Enter: search online  Esc: cancel  Backspace: delete
status-help-acquire = i: edit query  j/k: navigate  Enter: add selected  ?: help
status-help-projects = j/k: navigate  s/Enter: inspect sync  ,: prefs  ?: help
status-help-sync = j/k: navigate  a: apply staged choices  ?: help  Esc: back
status-help-merge = j/k: field  ←/g: global  →/p: project  Enter: stage merged  Esc: cancel
status-help-overlay = j/k: navigate  ←/→/Enter: change  Esc: close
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
label-project = Project
label-project-path = Path
label-mappings = { $count ->
    [one] { $count } mapping
   *[other] { $count } mappings
}
label-status-ok = OK
label-status-missing = Missing
label-status-error = Error
label-status-conflicts = { $count ->
    [one] { $count } conflict
   *[other] { $count } conflicts
}
label-status-changes = { $count ->
    [one] { $count } change
   *[other] { $count } changes
}
label-sync-status = Status
label-used-in = Used in
empty-used-in = Not linked to any project.
label-citekey = Key
label-search = Search
empty-search = No matching references.
label-query = Query
label-provider = Source
label-possible-duplicates = Possible duplicates
label-duplicate-exact = Exact duplicate
label-duplicate-possible = Possible duplicate
label-reason-doi = DOI
label-reason-isbn = ISBN
label-reason-arxiv = arXiv
label-reason-zbmath = zbMATH
label-reason-cairn = Cairn
label-reason-hal = HAL
label-reason-metadata = title, author, year
acquire-idle = Type a DOI, Cairn ID/URL, or text query and press Enter.
acquire-loading = Searching Crossref, Cairn, and zbMATH Open...
acquire-empty = No candidates found.
acquire-added = Added reference to the library.
acquire-duplicate-refused = Refused: a duplicate or possible duplicate already exists in the library.
sync-title = Sync
sync-summary = { $unchanged } unchanged · { $merged } merged · { $pull } pull · { $push } push · { $conflicts } conflicts · { $new } new
sync-clean = Project and library are in sync.
sync-applied = Sync plan applied successfully.
sync-conflict-refused = Refused: resolve every conflict with g, p, or i before applying.
sync-label-base = Base
sync-label-library = Global
sync-label-project = Project
sync-badge-to-global = → Global
sync-badge-to-project = → Project
sync-badge-merged = Merge
sync-badge-conflict = Conflict
sync-badge-ignored = Ignored
sync-badge-new = New
sync-badge-missing-project = Missing (project)
sync-badge-missing-library = Missing (global)
sync-action-ignore = Ignore for this sync
sync-action-merge-fields = Merge field by field
sync-merge-result = Result
sync-merge-unselected = (choose ← or →)
sync-action-merged = Merged (disjoint fields)
sync-action-conflict = Conflict
sync-action-new = New in project
sync-action-missing-project = Missing from project
sync-action-missing-library = Missing from library

label-untitled = (untitled)

help-title = Keyboard shortcuts
help-global-heading = Global
help-tab-heading = Current view
help-quit = Quit
help-tabs = Switch tab
help-nav = Move selection
help-search = Search library
help-acquire = Open Acquire tab
help-prefs = Open preferences
help-help = Toggle this help
help-sync-open = Inspect project sync
help-sync-apply = Apply staged choices
help-sync-global = Keep Global version
help-sync-project = Take Project version
help-sync-ignore = Ignore entry
help-sync-merge = Open 3-way field merge
help-acquire-edit = Edit search query
help-acquire-add = Add selected candidate
help-back = Back / close

prefs-title = Preferences
prefs-theme = Theme
prefs-language = Language
prefs-lang-auto = Auto (system)
prefs-lang-en = English
prefs-lang-fr = Français
