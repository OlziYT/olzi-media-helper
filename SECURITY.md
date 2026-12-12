# Sécurité · Security

**Signaler en privé** via [Report a vulnerability](https://github.com/OlziYT/olzi-media-helper/security/advisories/new). Les issues publiques sont réservées aux problèmes ordinaires. Pour une alerte antivirus, conserver la protection active et indiquer le produit, la version du compagnon, le nom de la détection et l’étape concernée. Ne jamais joindre de binaire, de clé, de jeton, de fichier média ou de journal brut.

**Report privately** using the link above for vulnerabilities, unexpected updates, mismatched checksums and antivirus detections. Include the affected version, platform, impact and redacted steps. Keep antivirus protection enabled.

## État de la bêta

Aucune version n’est approuvée pour la distribution. Le 12 décembre 2026, Kaspersky a signalé `PDM:Trojan.Win32.Generic` lors d’un test de la prévisualisation Windows 0.3.1. La cause reste indéterminée. Aucun binaire de cette version n’est publié ici.

## Contrôles de provenance

- Une tâche de compilation avec accès en lecture seule calcule les empreintes. La tâche d’attestation ne récupère que les empreintes de la même exécution sur la branche principale et ne lance aucun code du projet.
- Les mises à jour Windows sont inactives dans les préversions. Le vérificateur de version stable exige une clé publique intégrée, une signature Ed25519, le canal et la cible attendus, une version supérieure, une date d’expiration valide, une URL officielle, la bonne taille et le bon SHA-256. La clé privée de publication doit rester hors de GitHub Actions et du dépôt.
- Une future publication devra inclure une attestation portant sur **l’installateur final**, comparée au dépôt, au workflow et au commit approuvés avant signature du manifeste. Les releases immuables empêchent le remplacement d’un fichier après publication. Une attestation de provenance ne garantit pas l’absence de comportement dangereux.
- Si une clé ou une publication est suspecte, suspendre la distribution. La rotation des clés de confiance déjà intégrées demande une procédure de récupération distincte. Aucune rotation automatique ni signature à seuil n’est revendiquée.
