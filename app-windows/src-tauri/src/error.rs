//! Typed backend errors for the Freefall Windows companion.
//! User-facing messages never expose raw filesystem paths, keys, or stack traces.

use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Fournisseur non reconnu : {0}")]
    InvalidProvider(String),

    #[error("La clé API fournie est vide ou invalide.")]
    InvalidSecret,

    #[error("Impossible d'accéder au gestionnaire d'identifiants Windows : {0}")]
    CredentialStore(String),

    #[error("Le moteur Freefall (brain) n'est pas démarré.")]
    BrainNotRunning,

    #[error("Impossible de démarrer le moteur Freefall : {0}")]
    BrainStart(String),

    #[error("Impossible d'exécuter la tâche : {0}")]
    Runner(String),

    #[error("Consentement requis avant d'activer le mode Drive sur Windows.")]
    ConsentRequired,

    #[error("Entropie système indisponible.")]
    EntropyUnavailable,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
