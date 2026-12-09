use tw_core::Lru;

#[test]
fn lru_miss_returns_none() {
    let mut cache: Lru<String, i32> = Lru::new(2);
    assert!(cache.is_empty());
    assert_eq!(cache.get(&"a".to_string()), None);
}

#[test]
fn lru_hit_refreshes_recency() {
    let mut cache = Lru::new(2);
    cache.insert("a".to_string(), 1);
    cache.insert("b".to_string(), 2);
    assert_eq!(cache.get(&"a".to_string()), Some(&1));

    cache.insert("c".to_string(), 3);
    assert_eq!(cache.get(&"a".to_string()), Some(&1));
    assert_eq!(cache.get(&"b".to_string()), None);
    assert_eq!(cache.get(&"c".to_string()), Some(&3));
}

#[test]
fn lru_evicts_least_recently_used() {
    let mut cache = Lru::new(2);
    cache.insert("a", 1);
    cache.insert("b", 2);
    cache.insert("c", 3);
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get(&"a"), None);
    assert_eq!(cache.get(&"b"), Some(&2));
    assert_eq!(cache.get(&"c"), Some(&3));
}

#[test]
fn lru_update_existing_key_without_growing() {
    let mut cache = Lru::new(2);
    cache.insert("a", 1);
    cache.insert("b", 2);
    cache.insert("a", 10);
    assert_eq!(cache.len(), 2);

    cache.insert("c", 3);
    assert_eq!(cache.get(&"a"), Some(&10));
    assert_eq!(cache.get(&"b"), None);
}
