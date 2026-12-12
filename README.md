# olzi Media Helper

[![Build and verify](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml/badge.svg)](https://github.com/OlziYT/olzi-media-helper/actions/workflows/verify.yml)

Compagnon de téléchargement et de conversion locale pour **olzi Super Duper Tool Box**. Ce dépôt permet d’examiner le code Rust, les moteurs utilisés, les scripts d’installation et les contrôles de mise à jour.

**Bêta d’audit · Aucun installateur officiel disponible.** Une alerte comportementale Kaspersky a interrompu un test Windows de la version 0.3.1. La cause reste à établir. La création d’installateurs et les mises à jour automatiques sont désactivées dans cette bêta. Conservez votre protection antivirus active.

[Signaler un problème](https://github.com/OlziYT/olzi-media-helper/issues/new/choose) · [Signaler une faille en privé](https://github.com/OlziYT/olzi-media-helper/security/advisories/new) · [Règles et exemples](CONTRIBUTING.md)

## Quoi vérifier dans le code

| Sujet | Fichiers à consulter |
| --- | --- |
| Connexion à la page, autorisations et arrêt | [main.rs](src/main.rs) |
| Liens reconnus et formats | [source.rs](src/source.rs), [media.rs](src/media.rs) |
| Fichier temporaire et lien de retrait à usage unique | [transfer.rs](src/transfer.rs) |
| Démarrage avec Windows et préférences | [windows.nsi](packaging/windows.nsi), [desktop.rs](src/desktop.rs) |
| Signature et contrôle des mises à jour | [update.rs](src/update.rs), [windows-update.mjs](windows-update.mjs) |
| Versions, empreintes et provenance des moteurs | [runtime-lock.json](runtime-lock.json), [prepare-engines.mjs](prepare-engines.mjs) |
| Compilation et provenance | [verify.yml](.github/workflows/verify.yml) |

Le compagnon écoute sur la boucle locale. Il utilise la connexion de l’appareil pour joindre les plateformes et les serveurs qui hébergent les médias. L’analyse, la conversion et la préparation des fichiers sont locales. Le site et les clés privées ne figurent pas dans ce dépôt.

## Ce que GitHub vérifie

Le workflow teste les sources sur Windows, macOS et Linux avec les dépendances de `Cargo.lock`. Sur la branche principale, les empreintes SHA-256 des trois exécutables compilés sans les moteurs sont transmises à une tâche d’attestation distincte. Seules les empreintes sont proposées dans les artefacts de test. Une empreinte de cet exécutable seul ne permet pas de vérifier un futur installateur. La compilation reproductible octet pour octet n’est pas établie.

Consultez la [politique de sécurité](SECURITY.md) pour les limites de ces vérifications.

## English

This is a **source review beta**. No official installer is available. Automatic updates and packaging are disabled pending investigation of a Windows antivirus alert. Please keep security software enabled. Use the [issue forms](https://github.com/OlziYT/olzi-media-helper/issues/new/choose) for ordinary bugs and [private reporting](https://github.com/OlziYT/olzi-media-helper/security/advisories/new) for security concerns.

## Droits

© 2026 OlziYT. Tous droits réservés sur le code original. Code publié pour consultation et audit de sécurité. Aucune licence de réutilisation n’est accordée. Voir [NOTICE.md](NOTICE.md).
