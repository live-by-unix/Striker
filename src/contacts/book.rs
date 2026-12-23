use crate::database::repo;
use crate::email::model::Contact;
use crate::utils::{EmailAddress, Result};
use sqlx::SqlitePool;

/// Add/update a contact from an address.
pub async fn learn(
    pool: &SqlitePool,
    addr: &EmailAddress,
    source: &str,
    account_id: Option<&str>,
) -> Result<()> {
    if addr.email.is_empty() {
        return Ok(());
    }
    repo::upsert_contact(pool, &addr.name, &addr.email, source, account_id).await
}

/// Search contacts for autocomplete.
pub async fn search(pool: &SqlitePool, query: &str, limit: i64) -> Result<Vec<Contact>> {
    repo::search_contacts(pool, query, limit).await
}

/// All contacts matching prefix (for composer autocomplete).
pub async fn autocomplete(pool: &SqlitePool, query: &str) -> Result<Vec<EmailAddress>> {
    let contacts = repo::search_contacts(pool, query, 20).await?;
    Ok(contacts
        .into_iter()
        .map(|c| EmailAddress::new(c.name, c.email))
        .collect())
}
