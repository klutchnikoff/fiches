app-title = fiches

tab-library = Bibliothèque
tab-projects = Projets
tab-acquire = Acquérir
tab-doctor = Diagnostic

status-help = q : quitter  Tab : vue  j/k : naviguer  / : rechercher  a : acquérir  , : prefs  ? : aide
status-help-search = Entrée : valider  Échap : effacer  Retour : supprimer
status-help-acquire-input = Entrée : rechercher  Échap : annuler  Retour : supprimer
status-help-acquire = i : éditer la requête  j/k : naviguer  Entrée : ajouter  ? : aide
status-help-projects = j/k : naviguer  s/Entrée : voir synchro  , : prefs  ? : aide
status-help-sync = j/k : naviguer  a : appliquer les choix  ? : aide  Échap : retour
status-help-merge = j/k : champ  ←/g : globale  →/p : projet  Entrée : valider  Échap : annuler
status-help-pdf-input = Tab : compléter  Entrée : attacher le PDF  Échap : annuler  Retour : supprimer
status-help-overlay = j/k : naviguer  ←/→/Entrée : changer  Échap : fermer
status-healthy = Sain : { $entries ->
    [0] aucune référence
    [one] { $entries } référence
   *[other] { $entries } références
}, { $projects ->
    [0] aucun projet
    [one] { $projects } projet
   *[other] { $projects } projets
}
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
label-pdfs = PDF
label-notes = Notes
library-add-pdf = Ajouter un PDF
library-new-note = Nouvelle note
library-pdf-prompt = Chemin du PDF (saisir ou glisser-déposer)
library-pdf-empty = Aucun PDF joint.
library-notes-empty = Aucune note.
label-project = Projet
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
project-entries-count = { $count ->
    [0] Aucune fiche
    [one] { $count } fiche
   *[other] { $count } fiches
}
project-entries-linked = { $count ->
    [one] { $count } dans la bibliothèque globale
   *[other] { $count } dans la bibliothèque globale
}
project-entries-duplicates = { $count ->
    [one] { $count } doublon potentiel
   *[other] { $count } doublons potentiels
}
project-entries-new = { $count ->
    [one] { $count } nouvelle
   *[other] { $count } nouvelles
}
project-status-action-needed = Action requise (s / Entrée pour ouvrir la synchro)
project-action-conflicts = { $count ->
    [one] { $count } conflit à trancher
   *[other] { $count } conflits à trancher
}
project-action-pull = { $count ->
    [one] { $count } modification à importer du projet vers la globale
   *[other] { $count } modifications à importer du projet vers la globale
}
project-action-push = { $count ->
    [one] { $count } modification à exporter de la globale vers le projet
   *[other] { $count } modifications à exporter de la globale vers le projet
}
project-action-merged = { $count ->
    [one] { $count } fusion automatique prête
   *[other] { $count } fusions automatiques prêtes
}
project-action-missing-project = { $count ->
    [one] { $count } fiche absente du projet
   *[other] { $count } fiches absentes du projet
}
project-action-missing-library = { $count ->
    [one] { $count } fiche absente de la bibliothèque globale
   *[other] { $count } fiches absentes de la bibliothèque globale
}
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
sync-action-merged = Fusionnée (champs disjoints)
sync-action-conflict = Conflit
sync-action-new = Nouvelle dans le projet
sync-action-missing-project = Absente du projet
sync-action-missing-library = Absente de la bibliothèque

label-untitled = (sans titre)

help-title = Raccourcis clavier
help-global-heading = Global
help-tab-heading = Vue courante
help-quit = Quitter
help-tabs = Changer d'onglet
help-nav = Déplacer la sélection
help-search = Rechercher dans la bibliothèque
help-acquire = Ouvrir l'onglet Acquérir
help-prefs = Ouvrir les préférences
help-help = Afficher/masquer cette aide
help-sync-open = Ouvrir la synchro du projet
help-sync-apply = Appliquer les choix
help-sync-global = Garder la version Globale
help-sync-project = Prendre la version Projet
help-sync-ignore = Ignorer l'entrée
help-sync-merge = Ouvrir la fusion 3 voies
help-acquire-edit = Éditer la requête
help-acquire-add = Ajouter le résultat sélectionné
help-open-pdf = Ouvrir le PDF joint
help-open-note = Ouvrir ou créer la note Markdown
help-back = Retour / fermer

prefs-title = Préférences
prefs-theme = Thème
prefs-language = Langue
prefs-lang-auto = Auto (système)
prefs-lang-en = English
prefs-lang-fr = Français
