//! The list of every rule, so a test can run them all over every crate.

use crate::rule::Rule;
use crate::rules::{
    DocCodeBlocks, FileHeaders, ForbiddenModuleNames, FreeFunctions, ImplLocation,
    LintSuppressions, MacroDefinitions, MethodLength, MissingDocs, Names, PanicsInProduction,
    SingleImplementerTraits, UnsafeSites,
};
use crate::workspace::Workspace;

/// Every rule of the guard crate, in the order of the design table.
pub struct RuleCatalog;

impl RuleCatalog {
    /// One instance of every rule.
    pub fn all() -> Vec<Box<dyn Rule>> {
        vec![
            Box::new(FreeFunctions),
            Box::new(MethodLength),
            Box::new(MissingDocs),
            Box::new(FileHeaders),
            Box::new(DocCodeBlocks),
            Box::new(Names::load(&Workspace::locate())),
            Box::new(LintSuppressions),
            Box::new(MacroDefinitions),
            Box::new(ForbiddenModuleNames),
            Box::new(PanicsInProduction),
            Box::new(UnsafeSites),
            Box::new(ImplLocation),
            Box::new(SingleImplementerTraits),
        ]
    }
}
