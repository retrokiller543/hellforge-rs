//! The file in the crate's folder that a macro reads.

use std::path::{Path, PathBuf};
use std::{env, fs};

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{Error, LitStr};

pub struct File {
    /// As the macro was given it.
    pub name: String,
    pub text: String,
    /// The whole path.
    path: String,
    span: Span,
}

impl File {
    /// Reads the file that the literal names, with a path in the crate's folder.
    pub fn read(name: String, span: Span) -> syn::Result<Self> {
        let folder =
            env::var("CARGO_MANIFEST_DIR").map_err(|error| Error::new(span, format!("no crate folder: {error}")))?;
        let path = Path::new(&folder).join(&name);
        let text = fs::read_to_string(&path)
            .map_err(|error| Error::new(span, format!("{} could not be read: {error}", path.display())))?;
        let path = path.to_str().ok_or_else(|| Error::new(span, "the path of the crate is not UTF-8"))?.to_owned();
        Ok(Self { name, text, path, span })
    }

    pub fn read_literal(literal: &LitStr) -> syn::Result<Self> {
        Self::read(literal.value(), literal.span())
    }

    /// The path of another file in the same folder.
    pub fn beside(&self, name: &str) -> PathBuf {
        Path::new(&self.path).with_file_name(name)
    }

    /// What is wrong in the file.
    pub fn error(&self, error: &str) -> Error {
        Error::new(self.span, format!("{}: {error}", self.name))
    }

    /// The file's text as a constant. With it, Cargo builds the crate again when the file changes.
    pub fn include(&self) -> TokenStream {
        let path = &self.path;
        quote! { ::core::include_str!(#path) }
    }
}
