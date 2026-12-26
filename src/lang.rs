//! Langue de l'interface : français ou anglais.
//!
//! Le français est écrit dans le code. L'anglais est à côté pour les textes contenant des
//! valeurs (macro t!), et dans la table ci-dessous pour les autres (fonction tr).

use crate::backend::config_dir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{env, fs};

static EN: AtomicBool = AtomicBool::new(false);

/// Comme format!, avec le texte français puis le texte anglais.
macro_rules! t {
    ($fr:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::en() { format!($en $(, $arg)*) } else { format!($fr $(, $arg)*) }
    };
}

pub fn en() -> bool {
    EN.load(Ordering::Relaxed)
}

/// Texte dans la langue choisie ; celui qui n'est pas dans la table est le même dans les deux.
pub fn tr(fr: &str) -> &str {
    if !en() {
        return fr;
    }
    TABLE.iter().find(|(key, _)| *key == fr).map_or(fr, |(_, text)| text)
}

fn path() -> PathBuf {
    config_dir().with_file_name("podcontrol").join("langue.conf")
}

/// Langue choisie, ou celle du compte.
pub fn load() {
    let en = match fs::read_to_string(path()).unwrap_or_default().trim() {
        "en" => true,
        "fr" => false,
        _ => {
            let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| env::var(v).ok().filter(|v| !v.is_empty()));
            !locale.is_some_and(|l| l.starts_with("fr"))
        }
    };
    EN.store(en, Ordering::Relaxed);
}

fn save() -> Result<(), String> {
    let path = path();
    fs::create_dir_all(path.with_file_name(""))
        .and_then(|_| fs::write(&path, if en() { "en\n" } else { "fr\n" }))
        .map_err(|e| e.to_string())
}

/// Note la langue du compte au premier lancement : systemd, qui envoie les alertes, peut en avoir une autre.
pub fn keep() {
    if !path().exists() {
        let _ = save();
    }
}

pub fn toggle() -> Result<(), String> {
    EN.store(!en(), Ordering::Relaxed);
    save()
}

#[rustfmt::skip]
const TABLE: &[(&str, &str)] = &[
    ("Aide", "Help"),
    ("Créer", "New"),
    ("Recette", "Recipe"),
    ("Fabriquer", "Build"),
    ("Mettre à jour", "Update"),
    ("Journal", "Log"),
    ("Suppr.", "Delete"),
    ("Quitter", "Quit"),
    ("Éditer", "Edit"),
    ("Texte", "Text"),
    ("Activer", "Enable"),
    ("Suspendre", "Suspend"),
    ("Exécuter", "Run"),
    ("Connecter", "Log in"),
    ("Modifier", "Edit"),
    ("Déconnecter", "Log out"),
    (" Onglet", " Tab"),
    ("Remplacer", "Replace"),
    ("Lancer", "Start"),
    ("Arrêter", "Stop"),
    ("Relancer", "Restart"),
    ("Échap", "Esc"),
    ("Entrée", "Enter"),
    ("Fin", "End"),
    ("o", "y"),
    (" Retour", " Back"),
    (" Période", " Period"),
    (" Adresse", " Address"),
    (" Arrêter la surveillance", " Stop monitoring"),
    (" Activer la surveillance", " Start monitoring"),
    (" Essayer", " Test"),
    (" Défiler", " Scroll"),
    (" Ajouter", " Add"),
    (" Modifier", " Edit"),
    (" Relancer", " Restart"),
    (" Valider", " Confirm"),
    (" Délier", " Unlink"),
    (" Annuler", " Cancel"),
    (" Valider le code", " Apply the code"),
    (" Élément", " Item"),
    (" Teinte", " Hue"),
    (" Luminosité", " Brightness"),
    (" Thème", " Theme"),
    (" Enregistrer", " Save"),
    (" Décaler", " Shift"),
    (" Suivre", " Follow"),
    (" Choisir", " Choose"),
    (" Choisir dans la liste", " Pick from the list"),
    (" Ajouter une ligne", " Add a line"),
    (" Champ", " Field"),
    (" Ajouter une ligne (•)", " Add a line (•)"),
    (" Effacer les données", " Erase the data"),
    (" Supprimer le fichier seulement", " Delete the file only"),
    (" Effacer aussi les données", " Erase the data too"),
    (" Se déconnecter", " Log out"),
    (" Supprimer", " Delete"),
    (" Corriger", " Fix"),
    (" Abandonner", " Discard"),
    (" Fichiers", " Files"),
    ("conteneurs", "containers"),
    ("réseaux", "networks"),
    ("registres", "registries"),
    ("1 heure", "1 hour"),
    ("6 heures", "6 hours"),
    ("24 heures", "24 hours"),
    ("7 jours", "7 days"),
    ("Fond", "Background"),
    ("Noms et titres", "Names and titles"),
    ("Texte discret", "Dim text"),
    ("Jauges vides", "Empty gauges"),
    ("Touches", "Keys"),
    ("Informations", "Information"),
    ("Actif, réussi", "Active, succeeded"),
    ("Attention", "Warning"),
    ("Erreur", "Error"),
    ("Ligne choisie", "Selected line"),
    ("Colonne mémoire", "Memory column"),
    ("Cadre cpu", "Cpu frame"),
    ("Cadre mémoire", "Memory frame"),
    ("Cadre détail", "Detail frame"),
    ("Cadre liste", "List frame"),
    ("Courbe cpu, bas", "Cpu graph, low"),
    ("Courbe cpu, milieu", "Cpu graph, middle"),
    ("Courbe mémoire, bas", "Memory graph, low"),
    ("Courbe mémoire, milieu", "Memory graph, middle"),
    ("clair", "light"),
    ("personnalisées", "custom"),
    ("Nom", "Name"),
    ("Port hôte:conteneur", "Port host:container"),
    ("Variable NOM=valeur", "Variable NAME=value"),
    ("Réseau", "Network"),
    ("Commande", "Command"),
    ("Redémarrage", "Restart policy"),
    ("Mémoire max (512M)", "Max memory (512M)"),
    ("Cpu max (50%)", "Max cpu (50%)"),
    ("Lancé au boot par", "Started at boot by"),
    ("Dans le conteneur", "In the container"),
    ("Copier du serveur", "Copy from server"),
    ("Modèle", "Template"),
    ("Image de départ", "Base image"),
    ("Programmes à ajouter", "Programs to add"),
    ("Nom chez Podman", "Name in Podman"),
    ("Type (ex. nfs)", "Type (e.g. nfs)"),
    ("Options de montage", "Mount options"),
    ("Sous-réseau", "Subnet"),
    ("Passerelle", "Gateway"),
    ("Serveur DNS", "DNS server"),
    ("Sans Internet (true)", "No Internet (true)"),
    ("Valeur", "Value"),
    ("Valeur, à nouveau", "Value, again"),
    ("Registre", "Registry"),
    ("Utilisateur", "User"),
    ("Mot de passe / jeton", "Password / token"),
    ("Conteneur", "Container"),
    ("Horaire", "Schedule"),
    ("Délai après le boot", "Delay after boot"),
    ("Rattraper si éteint", "Catch up if off"),
    ("Serveur web nginx", "nginx web server"),
    ("Base de données MariaDB", "MariaDB database"),
    ("Base de données PostgreSQL", "PostgreSQL database"),
    ("Cache Redis", "Redis cache"),
    ("Interface web pour bases de données", "Web interface for databases"),
    ("Surveillance de sites web", "Website monitoring"),
    ("Gestionnaire de mots de passe (à placer derrière du HTTPS)", "Password manager (to be placed behind HTTPS)"),
    ("*-*-* 03:00  — chaque nuit à 3 h", "*-*-* 03:00  — every night at 3:00"),
    ("hourly  — toutes les heures", "hourly  — every hour"),
    ("*:0/15  — toutes les 15 minutes", "*:0/15  — every 15 minutes"),
    ("Mon *-*-* 08:00  — chaque lundi à 8 h", "Mon *-*-* 08:00  — every Monday at 8:00"),
    ("*-*-01 04:00  — le 1er du mois à 4 h", "*-*-01 04:00  — on the 1st of the month at 4:00"),
    ("Rien à exporter", "Nothing to export"),
    ("Pas encore de journal pour cette image", "No log for this image yet"),
    ("Nom invalide : lettres, chiffres, « - », « _ » et « . » seulement", "Invalid name: only letters, digits, \"-\", \"_\" and \".\""),
    ("XDG_RUNTIME_DIR absent", "XDG_RUNTIME_DIR is not set"),
    ("Dans un pod, les ports se déclarent sur le pod : retirez-les de ce conteneur", "In a pod, ports are declared on the pod: remove them from this container"),
    ("Registre invalide : écrivez par exemple docker.io ou registre.local:5000, sans https://", "Invalid registry: write for example docker.io or registry.local:5000, without https://"),
    ("L'utilisateur et le mot de passe sont obligatoires", "User and password are required"),
    ("en cours", "running"),
    ("jamais", "never"),
    ("réussi", "succeeded"),
    ("échec", "failed"),
    ("invalide", "invalid"),
    ("suspendu", "suspended"),
    ("Indiquez un horaire ou un délai après le boot", "Enter a schedule or a delay after boot"),
    ("La valeur est vide", "The value is empty"),
    ("Les deux valeurs sont différentes", "The two values are different"),
    ("Mémoire max : un nombre suivi de M ou G, par exemple 512M ou 2G", "Max memory: a number followed by M or G, for example 512M or 2G"),
    ("Cpu max : un pourcentage, par exemple 50% ; 200% correspond à deux cœurs", "Max cpu: a percentage, for example 50%; 200% means two cores"),
    ("Choisissez un conteneur avec F3", "Choose a container with F3"),
    ("Rien à choisir : créez-en un d'abord dans son onglet (Tab)", "Nothing to choose: create one first in its tab (Tab)"),
    ("Chargement…", "Loading…"),
    ("Surveillance arrêtée, l'historique est gardé", "Monitoring stopped, the history is kept"),
    ("Surveillance activée", "Monitoring started"),
    ("Envoi…", "Sending…"),
    ("Alerte d'essai envoyée", "Test alert sent"),
    ("Relance", "Restart"),
    ("Lancement", "Start"),
    ("Arrêt", "Stop"),
    ("Couleurs enregistrées", "Colors saved"),
    ("Adresse enregistrée", "Address saved"),
    ("Export en cours…", "Exporting…"),
    ("L'éditeur a échoué", "The editor failed"),
    ("L'éditeur a échoué, fichier inchangé", "The editor failed, file unchanged"),
    ("modifié", "changed"),
    ("inchangé", "unchanged"),
    ("Réseau par défaut de Podman, impossible à supprimer", "Podman's default network cannot be deleted"),
    ("Fabrication", "Building"),
    ("Téléchargement", "Downloading"),
    ("Aucune modification", "No change"),
    ("Aucune mesure sur cette période.\n\nLes mesures sont prises chaque minute quand la surveillance est active (touche A dans la liste).", "No data for this period.\n\nData is recorded every minute while monitoring is active (A key in the list)."),
    ("surveillance et alertes", "monitoring and alerts"),
    ("Surveillance  ", "Monitoring    "),
    ("active, une mesure par minute", "active, one measurement per minute"),
    ("arrêtée", "stopped"),
    ("Alertes vers  ", "Alerts to     "),
    ("aucune adresse (ntfy, Discord, Slack…)", "no address (ntfy, Discord, Slack…)"),
    ("ÉVÉNEMENTS", "EVENTS"),
    ("Aucun pour l'instant", "None yet"),
    ("Aucun fichier relié.\n\nF2 : choisir un fichier du conteneur pour le modifier, ou en ajouter un nouveau.\nIl sera gardé sur le serveur, donc la modification restera après une relance.", "No linked file.\n\nF2: choose a file of the container to edit it, or add a new one.\nIt will be kept on the server, so your changes survive a restart."),
    ("DANS LE CONTENEUR", "IN THE CONTAINER"),
    ("SUR LE SERVEUR", "ON THE SERVER"),
    ("valider", "confirm"),
    ("supprimer", "delete"),
    (" (en direct)", " (live)"),
    ("nouveau conteneur", "new container"),
    ("nouveau pod", "new pod"),
    ("nouvelle image", "new image"),
    ("nouveau volume", "new volume"),
    ("nouveau réseau", "new network"),
    ("nouveau secret", "new secret"),
    ("connexion à un registre", "log in to a registry"),
    ("nouveau timer", "new timer"),
    ("adresse des alertes : ntfy, Discord, Slack… (vide pour aucune)", "alert address: ntfy, Discord, Slack… (empty for none)"),
    ("importer une archive", "import an archive"),
    ("modèles", "templates"),
    ("détail", "detail"),
    ("personne", "nobody"),
    ("Taille", "Size"),
    ("Créée", "Created"),
    ("oui, F3 pour la modifier", "yes, F3 to edit it"),
    ("non, téléchargée", "no, downloaded"),
    ("Par", "Used by"),
    ("État    ", "State   "),
    ("État", "State"),
    ("Fichier", "File"),
    ("aucun", "none"),
    ("Lance", "Runs"),
    ("Suivant", "Next"),
    ("Dernier", "Last"),
    ("conservée au redémarrage", "kept after a reboot"),
    ("perdue au redémarrage", "lost after a reboot"),
    ("Compte", "Account"),
    ("Utilisé", "Used by"),
    ("Modifié", "Changed"),
    ("Dossier", "Folder"),
    ("manuel", "manual"),
    ("en cours…", "running…"),
    ("à fabriquer", "to build"),
    ("à relancer", "to restart"),
    ("prête", "ready"),
    ("recette", "recipe"),
    ("actif", "active"),
    ("enregistré", "saved"),
    ("créé", "created"),
    ("pas encore", "not yet"),
    ("SOUS-RÉSEAU", "SUBNET"),
    ("MODIFIÉ", "CHANGED"),
    ("UTILISATEUR", "USER"),
    ("NOM PODMAN", "PODMAN NAME"),
    ("NOM", "NAME"),
    ("ÉTAT", "STATE"),
    ("CONTENEURS", "CONTAINERS"),
    ("CONTENEUR", "CONTAINER"),
    ("TAILLE", "SIZE"),
    ("CRÉÉE", "CREATED"),
    ("UTILISÉE PAR", "USED BY"),
    ("UTILISÉ PAR", "USED BY"),
    ("PROCHAINE", "NEXT"),
    ("DERNIÈRE", "LAST"),
    ("MÉM", "MEM"),
    ("Moy", "Avg"),
    ("Charge ", "Load   "),
    ("mémoire", "memory"),
    ("Utilisée", "Used"),
    ("Depuis", "Since"),
    ("démarrage…", "starting…"),
    ("arrêt…", "stopping…"),
    ("dégradé", "degraded"),
    ("échec, relance", "failed, retry"),
    ("en échec", "failed"),
    ("arrêté", "stopped"),
    ("Connexion au registre…", "Logging in to the registry…"),
    ("choisir", "choose"),
    ("F5 pour lancer", "F5 to start it"),
    ("F7 pour appliquer", "F7 to apply"),
    ("à choisir dans le champ « Pod » de ses conteneurs (F3)", "choose it in the Pod field of its containers (F3)"),
    ("F3 sur « Secret » dans un conteneur pour l'utiliser", "F3 on Secret in a container to use it"),
    ("F7 sur les conteneurs qui l'utilisent pour appliquer", "F7 on the containers using it to apply"),
    ("sera créé au lancement d'un conteneur qui l'utilise", "will be created when a container using it starts"),
    ("s'il existe déjà chez Podman, il n'est pas modifié", "if it already exists in Podman, it is not changed"),
    ("Aucun fichier à valider", "No file to confirm"),
    (" (détail avec F8)", " (F8 for details)"),
    ("Recette introuvable", "Recipe not found"),
    ("Indiquez un chemin complet vers un fichier, par exemple /etc/nginx/nginx.conf", "Enter the full path of a file, for example /etc/nginx/nginx.conf"),
    ("Nom invalide : minuscules, chiffres et « - » seulement", "Invalid name: only lowercase letters, digits and \"-\""),
    ("Indiquez l'image de départ (F3 pour choisir)", "Enter the base image (F3 to choose)"),
    ("Programmes : des noms séparés par des espaces", "Programs: names separated by spaces"),
    ("fabriquée", "built"),
    ("à jour", "up to date"),
    ("Indiquez une adresse complète, par exemple https://ntfy.sh/mon-sujet", "Enter a full address, for example https://ntfy.sh/my-topic"),
    ("Aucune adresse d'alerte : F2 pour en choisir une", "No alert address: F2 to set one"),
    ("L'espace disque est rétabli", "Disk space is back to normal"),
    ("+%d/%m %H:%M", "+%m-%d %H:%M"),
    ("lancement demandé par le superviseur", "start requested by the supervisor"),
    ("arrêt demandé par le superviseur", "stop requested by the supervisor"),
    ("relance demandée par le superviseur", "restart requested by the supervisor"),
    ("podcontrol est rootless : lancez-le avec le compte des conteneurs, pas en root.", "podcontrol is rootless: run it with the account that owns the containers, not as root."),
    ("Pas de session systemd utilisateur : connectez-vous directement en SSH à ce compte (pas via su).", "No systemd user session: log in directly to this account over SSH (not through su)."),
    ("podcontrol a besoin d'un terminal : ajoutez -t à ssh (ssh -t compte@serveur .local/bin/podcontrol).", "podcontrol needs a terminal: add -t to ssh (ssh -t account@server .local/bin/podcontrol)."),
    ("sans nom ", "unnamed "),
    ("Aucun outil pour installer des programmes dans cette image", "No tool to install programs in this image"),
    ("Mesures et alertes de podcontrol", "podcontrol measurements and alerts"),
    ("Disposition enregistrée", "Layout saved"),
    (" Panneau", " Panel"),
    (" Placer", " Move"),
    (" Taille", " Size"),
    (" Part", " Share"),
    (" Ordre", " Order"),
    ("Espace", "Space"),
    (" Masquer", " Hide"),
    (" Origine", " Reset"),
    ("masqué", "hidden"),
    ("disposition", "layout"),
    ("en haut", "top"),
    ("en bas", "bottom"),
    ("à gauche", "left"),
    ("à droite", "right"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_translated() {
        let sources = [
            include_str!("archive.rs"),
            include_str!("backend.rs"),
            include_str!("files.rs"),
            include_str!("form.rs"),
            include_str!("images.rs"),
            include_str!("main.rs"),
            include_str!("registries.rs"),
            include_str!("timers.rs"),
            include_str!("watch.rs"),
        ];
        for source in sources {
            for (at, _) in source.match_indices("tr(\"") {
                let text = &source[at + 4..];
                let end = text.match_indices('"').find(|(i, _)| !text[..*i].ends_with('\\')).unwrap().0;
                let text = text[..end].replace("\\n", "\n").replace("\\\"", "\"");
                assert!(TABLE.iter().any(|(fr, _)| *fr == text), "sans traduction : {text}");
            }
        }
    }

    #[test]
    fn no_text_is_listed_twice() {
        for (i, (fr, _)) in TABLE.iter().enumerate() {
            assert!(TABLE[..i].iter().all(|(other, _)| other != fr), "en double : {fr}");
        }
    }
}
