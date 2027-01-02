app-title = fiches

tab-library = Bibliothèque
tab-projects = Projets
tab-doctor = Diagnostic

status-help = q : quitter  Tab : changer de vue  j/k : naviguer  / : rechercher
status-help-search = Entrée : valider  Échap : effacer  Retour : supprimer
status-healthy = Sain : { $entries } références, { $projects } projets
status-issues = { $count ->
    [0] Aucun problème détecté
    [one] { $count } problème détecté
   *[other] { $count } problèmes détectés
}

empty-library = Aucune référence dans la bibliothèque pour le moment.
empty-projects = Aucun projet lié pour le moment.
empty-selection = Sélectionnez un élément pour consulter ses détails.

label-title = Titre
label-authors = Auteurs
label-year = Année
label-type = Type
label-doi = DOI
label-pages = Pages
label-project-path = Chemin
label-mappings = { $count ->
    [0] Aucune correspondance
    [one] { $count } correspondance
   *[other] { $count } correspondances
}
label-status-ok = OK
label-status-missing = Introuvable
label-used-in = Utilisée dans
empty-used-in = Liée à aucun projet.
label-citekey = Clé
label-search = Recherche
empty-search = Aucune référence correspondante.
