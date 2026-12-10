//! Catégories : un nom et un dossier de destination par type de téléchargement.

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::require_absolute;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub folder: PathBuf,
}

/// Noms nettoyés et uniques (sans tenir compte de la casse), dossiers absolus, identifiants
/// valides et uniques (tirés du nom au besoin).
pub(super) fn normalize(categories: &mut [Category]) -> Result<(), String> {
    let mut names = HashSet::new();
    let mut ids = HashSet::new();
    for (i, category) in categories.iter_mut().enumerate() {
        category.name = category.name.trim().to_owned();
        let label = format!("Catégorie {}", i + 1);
        if category.name.is_empty() || category.name.chars().count() > 40 {
            return Err(format!("{label} : nom de 1 à 40 caractères."));
        }
        if !names.insert(category.name.to_lowercase()) {
            return Err(format!("La catégorie « {} » existe déjà.", category.name));
        }
        require_absolute(&category.folder, &format!("Dossier de la catégorie « {} »", category.name))?;
        if !valid_id(&category.id) {
            category.id = slug(&category.name);
        }
        while !ids.insert(category.id.clone()) {
            category.id.push('-');
            category.id.push_str(&(i + 1).to_string());
        }
    }
    Ok(())
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// « Films HD » → « films-hd »
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let c = match c {
            'à' | 'â' | 'ä' | 'á' | 'À' | 'Â' | 'Ä' | 'Á' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'î' | 'ï' | 'í' | 'Î' | 'Ï' => 'i',
            'ô' | 'ö' | 'ó' | 'Ô' | 'Ö' => 'o',
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            c => c.to_ascii_lowercase(),
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out: String = out.trim_matches('-').chars().take(40).collect();
    if out.is_empty() { "categorie".into() } else { out }
}
