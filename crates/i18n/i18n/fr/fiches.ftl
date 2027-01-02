app-title = fiches

tab-library = Bibliothèque
tab-projects = Projets
tab-acquire = Acquérir
tab-doctor = Diagnostic

status-help = q : quitter  Tab : changer de vue  j/k : naviguer  / : rechercher  a : acquérir
status-help-search = Entrée : valider  Échap : effacer  Retour : supprimer
status-help-acquire-input = Entrée : rechercher  Échap : annuler  Retour : supprimer
status-help-acquire = i : éditer la requête  j/k : naviguer  Entrée : ajouter  Tab : vue
status-help-projects = j/k : naviguer  s/Entrée : voir synchro  Tab : vue  q : quitter
status-help-sync = j/k : naviguer  a : appliquer les choix  Échap : retour
status-help-merge = j/k : champ  ←/g : globale  →/p : projet  Entrée : valider  Échap : annuler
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
label-status-error = Erreur
label-status-conflicts = { $count ->
    [one] { $count } conflit
   *[other] { $count } conflits
}
label-status-changes = { $count ->
    [one] { $count } diff.
   *[other] { $count } diffs.
}
label-sync-status = État
label-used-in = Utilisée dans
empty-used-in = Liée à aucun projet.
label-citekey = Clé
label-search = Recherche
empty-search = Aucune référence correspondante.
label-query = Requête
label-provider = Source
label-possible-duplicates = Doublons détectés
label-duplicate-exact = Doublon certain
label-duplicate-possible = Doublon potentiel
label-reason-doi = DOI
label-reason-isbn = ISBN
label-reason-arxiv = arXiv
label-reason-zbmath = zbMATH
label-reason-cairn = Cairn
label-reason-hal = HAL
label-reason-metadata = titre, auteur, année
acquire-idle = Saisissez un DOI, un identifiant/URL Cairn ou une recherche puis Entrée.
acquire-loading = Recherche sur Crossref, Cairn et zbMATH Open...
acquire-empty = Aucun résultat trouvé.
acquire-added = Référence ajoutée à la bibliothèque.
acquire-duplicate-refused = Refusé : un doublon certain ou potentiel existe déjà dans la bibliothèque.
sync-title = Synchro
sync-summary = { $unchanged } inchangées · { $merged } fusionnées · { $pull } pull · { $push } push · { $conflicts } conflits · { $new } nouvelles
sync-clean = Le projet et la bibliothèque sont synchronisés.
sync-applied = Plan de synchronisation appliqué.
sync-conflict-refused = Refusé : tranchez chaque conflit (g, p ou i) avant d'appliquer.
sync-resolved-library = Version globale conservée et .bib du projet mis à jour.
sync-resolved-project = Version projet retenue et bibliothèque globale mise à jour.
sync-label-base = Base
sync-label-library = Globale
sync-label-project = Projet
sync-badge-to-global = → Globale
sync-badge-to-project = → Projet
sync-badge-merged = Fusion
sync-badge-conflict = Conflit
sync-badge-ignored = Ignorée
sync-badge-new = Nouvelle
sync-badge-missing-project = Absente (projet)
sync-badge-missing-library = Absente (globale)
sync-action-ignore = Ignorer pour cette synchro
sync-action-merge-fields = Fusionner champ par champ
sync-merge-result = Résultat retenu
sync-merge-unselected = (choisir ← ou →)
sync-action-pull = Importer du projet
sync-action-push = Envoyer vers le projet
sync-action-merged = Fusionnée (champs disjoints)
sync-action-conflict = Conflit
sync-action-new = Nouvelle dans le projet
sync-action-missing-project = Absente du projet
sync-action-missing-library = Absente de la bibliothèque
