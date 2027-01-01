use crate::scheduler::{Error, Job};
use std::collections::HashMap;

pub type BuildFn = Box<dyn Fn(toml::Table) -> Result<Box<dyn Job>, Error>>;

#[derive(Default)]
pub struct Registry {
    types: HashMap<String, BuildFn>,
}

impl Registry {
    pub fn register(&mut self, kind: &str, build: BuildFn) {
        self.types.insert(kind.to_string(), build);
    }

    pub fn build(&self, kind: &str, with: toml::Table) -> Result<Box<dyn Job>, Error> {
        let build = self
            .types
            .get(kind)
            .ok_or(format!("unknown job type {kind:?} (or not compiled in)"))?;

        build(with)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::Context;

    struct FakeJob;

    impl Job for FakeJob {
        fn run(&self, _ctx: &Context) -> Result<(), Error> {
            Ok(())
        }
    }

    fn build_fake(_with: toml::Table) -> Result<Box<dyn Job>, Error> {
        Ok(Box::new(FakeJob))
    }

    fn error_of(registry: &Registry, kind: &str) -> String {
        let result = registry.build(kind, toml::Table::new());
        result.err().unwrap().to_string()
    }

    #[test]
    fn build_creates_a_registered_type() {
        let mut registry = Registry::default();
        registry.register("fake", Box::new(build_fake));

        assert!(registry.build("fake", toml::Table::new()).is_ok());
    }

    #[test]
    fn build_rejects_an_unknown_type() {
        let registry = Registry::default();

        assert_eq!(
            error_of(&registry, "nope"),
            "unknown job type \"nope\" (or not compiled in)"
        );
    }

    #[test]
    fn build_functions_can_carry_their_own_data() {
        let path = "plugin.wasm".to_string();
        let mut registry = Registry::default();
        registry.register(
            "plugin",
            Box::new(move |_with| Err(format!("cannot load {path}").into())),
        );

        assert_eq!(error_of(&registry, "plugin"), "cannot load plugin.wasm");
    }
}
