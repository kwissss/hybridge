use super::Core;
use super::setting::Key;
use crate::config::Source;

impl Core {
    // The value in the store's text, or None for the default.
    pub(super) fn value(&self, key: Key) -> Option<String> {
        key.stored(&self.settings.get(key))
    }

    pub(super) fn source(&self, key: Key) -> &Source {
        self.settings
            .sources
            .iter()
            .find(|(source_key, _)| *source_key == key)
            .map_or(&Source::Default, |(_, source)| source)
    }

    pub(super) fn set_source(&mut self, key: Key, source: Source) {
        self.settings
            .sources
            .retain(|(source_key, _)| *source_key != key);
        self.settings.sources.push((key, source));
    }

    // The variable that sets this setting, which the panel then cannot change.
    pub(super) fn locked(&self, key: Key) -> Option<&str> {
        match self.source(key) {
            Source::Env { var } | Source::SecretFile { var, .. } => Some(var),
            Source::Default | Source::Discord => None,
        }
    }
}
