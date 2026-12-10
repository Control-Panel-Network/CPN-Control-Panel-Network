use crate::account::{now_unix, with_test_data_dir};
use crate::theme_entitlements::{
    ThemeLicenseEntry, ThemeLicenseFile, load_theme_licenses, local_theme_entitled,
    save_theme_licenses, theme_is_paid,
};

#[test]
fn paid_pricing_helper() {
    assert!(theme_is_paid("paid"));
    assert!(theme_is_paid("Premium"));
    assert!(!theme_is_paid("free"));
}

#[test]
fn local_entitlement_requires_unexpired_verification() {
    with_test_data_dir(|| {
        assert!(!local_theme_entitled("obsidian-pro"));
        let mut file = ThemeLicenseFile {
            schema_version: 1,
            license_email: "ops@example.com".into(),
            entries: vec![ThemeLicenseEntry {
                theme_id: "obsidian-pro".into(),
                grant_plugin: "cpn-theme-obsidian-pro".into(),
                activation_key: "TEST-KEY".into(),
                entitled: true,
                verified_at_unix: now_unix(),
                expires_at_unix: now_unix().saturating_add(60),
                instance_id: "test-instance".into(),
                via: "test".into(),
            }],
        };
        save_theme_licenses(&file).unwrap();
        assert!(local_theme_entitled("obsidian-pro"));

        file.entries[0].expires_at_unix = now_unix().saturating_sub(1);
        save_theme_licenses(&file).unwrap();
        assert!(!local_theme_entitled("obsidian-pro"));
        assert_eq!(load_theme_licenses().entries.len(), 1);
    });
}
