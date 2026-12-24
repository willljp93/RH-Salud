use argon2::{
    password_hash::{generate_salt, phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};

use crate::core::model::NavPage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Reader,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Admin => "Administrador",
            Role::Reader => "Solo lectura",
        }
    }
}

#[derive(Debug, Clone)]
pub struct UserAccount {
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub recovery_hash: String,
    pub must_change_password: bool,
    pub role: Role,
    pub can_export: bool,
    pub active: bool,
}

pub fn is_argon2_hash(raw: &str) -> bool {
    raw.trim_start().starts_with("$argon2")
}

pub fn hash_secret(secret: &str) -> Result<String, String> {
    if secret.is_empty() {
        return Err("La clave o código no puede estar vacío.".to_string());
    }
    Argon2::default()
        .hash_password(secret.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| format!("No se pudo derivar hash Argon2id: {e}"))
}

pub fn verify_secret(secret: &str, phc_hash: &str) -> bool {
    if secret.is_empty() || phc_hash.trim().is_empty() {
        return false;
    }
    let Ok(parsed) = PasswordHash::new(phc_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(secret.as_bytes(), &parsed)
        .is_ok()
}

pub fn normalize_recovery_code(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

pub fn generate_recovery_code() -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let bytes = generate_salt();
    let mut code = String::with_capacity(19);
    for (idx, b) in bytes.iter().take(16).enumerate() {
        if idx > 0 && idx % 4 == 0 {
            code.push('-');
        }
        code.push(ALPHABET[usize::from(*b) % ALPHABET.len()] as char);
    }
    code
}

pub fn verify_recovery_for_user(user: &UserAccount, raw_code: &str) -> bool {
    if !user.active || user.recovery_hash.trim().is_empty() {
        return false;
    }
    let normalized = normalize_recovery_code(raw_code);
    !normalized.is_empty() && verify_secret(&normalized, &user.recovery_hash)
}

pub fn authenticate<'a>(
    users: &'a [UserAccount],
    username: &str,
    password: &str,
) -> Option<&'a UserAccount> {
    let uname = username.trim().to_lowercase();
    users
        .iter()
        .find(|u| u.active && u.username.to_lowercase() == uname && verify_secret(password, &u.password_hash))
}

/// Determina si un rol puede ver una pantalla en la barra lateral y acceder a ella.
pub fn can_access_page(role: Role, page: NavPage) -> bool {
    match (role, page) {
        (Role::Admin, _) => true,
        (Role::Reader, NavPage::Escalas | NavPage::ImportarExportar | NavPage::Usuarios) => false,
        (Role::Reader, _) => true,
    }
}

/// Determina si el usuario activo puede exportar archivos.
pub fn can_user_export(user: &UserAccount) -> bool {
    match user.role {
        Role::Admin => true,
        Role::Reader => user.can_export,
    }
}

/// Determina si el usuario activo puede crear o editar trabajadores.
pub fn can_user_edit_workers(user: &UserAccount) -> bool {
    user.role == Role::Admin
}
