use crate::error::Result;
use crate::models::ToolManifest;

pub struct CatalogLoader;

/// Embedded manifests (installable tools).
const RAW_MANIFESTS: &[&str] = &[
    include_str!("manifests/bun.json"),
    include_str!("manifests/composer.json"),
    include_str!("manifests/deno.json"),
    include_str!("manifests/git.json"),
    include_str!("manifests/go.json"),
    include_str!("manifests/java.json"),
    include_str!("manifests/mailpit.json"),
    include_str!("manifests/mysql.json"),
    include_str!("manifests/nginx.json"),
    include_str!("manifests/node.json"),
    include_str!("manifests/php.json"),
    include_str!("manifests/postgresql.json"),
    include_str!("manifests/python.json"),
];

impl CatalogLoader {
    /// Loads all embedded tool manifests into memory.
    pub fn load_embedded() -> Result<Vec<ToolManifest>> {
        RAW_MANIFESTS
            .iter()
            .map(|raw| Ok(serde_json::from_str::<ToolManifest>(raw)?))
            .collect()
    }

    /// Find an embedded tool manifest by ID.
    pub fn find_embedded(id: &str) -> Result<Option<ToolManifest>> {
        let manifests = Self::load_embedded()?;
        Ok(manifests
            .into_iter()
            .find(|m| m.id.eq_ignore_ascii_case(id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_manifests_parse_and_have_spec() {
        let all = CatalogLoader::load_embedded().unwrap();
        assert_eq!(all.len(), RAW_MANIFESTS.len());
        for m in &all {
            assert!(
                crate::discovery::ToolSpec::find(&m.id).is_some(),
                "manifest {} has no discovery spec",
                m.id
            );
            assert!(!m.allowed_hosts.is_empty(), "{} has no allowed hosts", m.id);
        }
    }
}
