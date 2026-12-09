use std::cell::RefCell;

use tw_core::{
    CandidateSet, Language, Lru, TranslateError, TranslationRequest, Translator,
    DEFAULT_CACHE_CAPACITY,
};

type CacheKey = (String, Option<Language>, Language);

pub struct CachedTranslator<T: Translator> {
    inner: T,
    // RefCell dùng trong worker đơn luồng để đáp ứng &self của trait Translator mà không cần Mutex.
    cache: RefCell<Lru<CacheKey, CandidateSet>>,
}

impl<T: Translator> CachedTranslator<T> {
    pub fn new(inner: T) -> Self {
        Self::with_capacity(inner, DEFAULT_CACHE_CAPACITY)
    }

    pub fn with_capacity(inner: T, capacity: usize) -> Self {
        Self {
            inner,
            cache: RefCell::new(Lru::new(capacity)),
        }
    }

    pub fn cache_len(&self) -> usize {
        self.cache.try_borrow().map_or(0, |c| c.len())
    }
}

impl<T: Translator> Translator for CachedTranslator<T> {
    fn translate(&self, req: &TranslationRequest) -> Result<CandidateSet, TranslateError> {
        let src = (!req.detect_source).then_some(req.pair.source);
        let key = (req.text.clone(), src, req.pair.target);
        if let Ok(mut cache) = self.cache.try_borrow_mut() {
            if let Some(hit) = cache.get(&key) {
                return Ok(hit.clone());
            }
        }
        let set = self.inner.translate(req)?;
        if let Ok(mut cache) = self.cache.try_borrow_mut() {
            cache.insert(key, set.clone());
        }
        Ok(set)
    }
}
