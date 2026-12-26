//! Typed constants for the names in a mod's data file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{env, fs};

use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use serde_json::Value;
use syn::{Error, Ident, LitStr};

const FILE: &str = "hellforge-data.json";

pub fn expand(arguments: TokenStream) -> syn::Result<TokenStream> {
    let argument: Option<LitStr> = if arguments.is_empty() { None } else { Some(syn::parse2(arguments)?) };
    let file = argument.as_ref().map_or_else(|| FILE.to_owned(), LitStr::value);
    let span = argument.map_or_else(Span::call_site, |argument| argument.span());
    let folder =
        env::var("CARGO_MANIFEST_DIR").map_err(|error| Error::new(span, format!("no crate folder: {error}")))?;
    let path = Path::new(&folder).join(&file);
    let json = fs::read_to_string(&path)
        .map_err(|error| Error::new(span, format!("{} could not be read: {error}", path.display())))?;
    let constants = constants(&json).map_err(|error| Error::new(span, format!("{file}: {error}")))?;
    let path = path.to_str().ok_or_else(|| Error::new(span, "the path of the crate is not UTF-8"))?;
    Ok(quote! {
        #constants
        // Builds the crate again when the file changes.
        const _: &::core::primitive::str = ::core::include_str!(#path);
    })
}

/// A folder of names: the constants in it, by their names, and its own folders.
#[derive(Default)]
struct Folder {
    constants: BTreeMap<String, Constant>,
    folders: BTreeMap<String, Folder>,
}

struct Constant {
    resource: String,
    /// A type of `hellforge::content`.
    kind: &'static str,
}

fn constants(json: &str) -> Result<TokenStream, String> {
    let names = names(json)?;
    let own = own_folders(&names);
    let mut root = Folder::default();
    for (name, kinds) in &names {
        let (folders, last) = name.rsplit_once('/').expect("a name has a folder");
        let folder = folders
            .split('/')
            .skip(own)
            .fold(&mut root, |folder, part| folder.folders.entry(identifier(part, false)).or_default());
        for &kind in kinds {
            // A material and its texture can share a name.
            let suffix = if kinds.len() > 1 { format!("_{}", snake_case(kind)) } else { String::new() };
            let constant = identifier(&format!("{last}{suffix}"), true);
            let resource = Constant { resource: name.clone(), kind };
            if let Some(other) = folder.constants.insert(constant.clone(), resource) {
                return Err(format!("{:?} and {name:?} would both be the constant {constant}", other.resource));
            }
        }
    }
    Ok(root.tokens())
}

impl Folder {
    fn tokens(&self) -> TokenStream {
        let constants = self.constants.iter().map(|(constant, Constant { resource, kind })| {
            let (constant, kind) = (ident(constant), format_ident!("{kind}"));
            let doc = format!("`{resource}` in the mod's data.");
            quote! {
                #[doc = #doc]
                #[allow(dead_code)]
                pub const #constant: ::hellforge::content::Resource<::hellforge::content::#kind> =
                    ::hellforge::content::Resource::new(#resource);
            }
        });
        let folders = self.folders.iter().map(|(name, folder)| {
            let (doc, name, contents) = (format!("In `{name}/`."), ident(name), folder.tokens());
            quote! {
                #[doc = #doc]
                #[allow(dead_code)]
                pub mod #name { #contents }
            }
        });
        quote! { #(#constants)* #(#folders)* }
    }
}

/// How many folders to leave out: `yourname/your_mod/` when every name starts with it.
fn own_folders(names: &BTreeMap<String, BTreeSet<&'static str>>) -> usize {
    let folders = |name: &str| {
        let mut parts = name.splitn(3, '/').map(str::to_owned);
        let own = (parts.next()?, parts.next()?);
        parts.next().map(|_| own)
    };
    let mut all = names.keys().map(|name| folders(name));
    match all.next() {
        Some(Some(first)) if all.all(|own| own.as_ref() == Some(&first)) => 2,
        _ => 0,
    }
}

/// What the file names, with the kinds of each name.
fn names(json: &str) -> Result<BTreeMap<String, BTreeSet<&'static str>>, String> {
    let json = json.strip_prefix('\u{FEFF}').unwrap_or(json);
    let file: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut names = BTreeMap::<_, BTreeSet<_>>::new();
    for (p, patch) in list(&file, "patches", "")?.iter().enumerate() {
        let patch_at = format!("patches[{p}]: ");
        for (r, resource) in list(patch, "resources", &patch_at)?.iter().enumerate() {
            let at = format!("patches[{p}].resources[{r}]");
            let Some(kind) = kind(resource) else { continue };
            let name = resource["name"].as_str().ok_or_else(|| format!("{at}: no name"))?;
            if !is_name(name) {
                return Err(format!("{at}: {name:?} is not a resource path, such as \"yourname/your_mod/rifle\""));
            }
            names.entry(name.to_owned()).or_default().insert(kind);
        }
    }
    Ok(names)
}

fn list<'a>(value: &'a Value, key: &str, at: &str) -> Result<&'a [Value], String> {
    value[key].as_array().map(Vec::as_slice).ok_or_else(|| format!("{at}no list of {key}"))
}

/// What a resource of the file is, as a type of `hellforge::content`. `None` for one that makes nothing with a name of
/// its own: `include` and `edit` are the game's, and `animations` are for a unit that has one.
fn kind(resource: &Value) -> Option<&'static str> {
    let has = |key| resource.get(key).is_some();
    if has("copy") {
        return Some(match resource["type"].as_str() {
            Some("unit") => "Unit",
            Some("particles") => "Particles",
            Some("material") => "Material",
            Some("texture") => "Texture",
            _ => "Other",
        });
    }
    let kinds = [("model", "Unit"), ("texture", "Texture"), ("icon", "Icon"), ("sounds", "SoundBank")];
    let kind = kinds.into_iter().find(|(key, _)| has(key)).map(|(_, kind)| kind);
    // A copy can have shaders too, but alone it is the unit that draws one.
    kind.or_else(|| has("shader").then_some("Unit"))
}

/// HellForge's own rule for a name.
fn is_name(name: &str) -> bool {
    let part = |part: &str| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    name.len() <= 200 && name.contains('/') && name.split('/').all(part)
}

/// A part of a name as Rust can have it.
fn identifier(part: &str, constant: bool) -> String {
    let mut name = part.replace(['.', '-'], "_");
    if constant {
        name.make_ascii_uppercase();
    } else {
        name.make_ascii_lowercase();
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) || name == "_" {
        name.insert(0, '_');
    }
    name
}

/// A part can also be a keyword: `r#type`, or `self_` where Rust has no such form.
fn ident(name: &str) -> Ident {
    let raw = matches!(name, "self" | "super" | "crate");
    syn::parse_str(name)
        .unwrap_or_else(|_| if raw { format_ident!("{name}_") } else { Ident::new_raw(name, Span::call_site()) })
}

fn snake_case(kind: &str) -> String {
    let mut name = String::new();
    for (i, c) in kind.char_indices() {
        if c.is_ascii_uppercase() && i > 0 {
            name.push('_');
        }
        name.push(c);
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(resources: &str) -> String {
        format!(r#"{{ "format": 1, "patches": [{{ "archives": [], "resources": [{resources}] }}] }}"#)
    }

    /// Each constant's path, type and name.
    fn read(resources: &str) -> Result<Vec<String>, String> {
        fn collect(items: Vec<syn::Item>, path: &str, all: &mut Vec<String>) {
            for item in items {
                match item {
                    syn::Item::Const(item) => {
                        let (kind, value) = (&item.ty, &item.expr);
                        let text = quote!(#kind = #value).to_string().replace(' ', "");
                        let text = text.replace("::hellforge::content::", "").replace("Resource::new", "");
                        all.push(format!("{path}{}: {text}", item.ident));
                    }
                    syn::Item::Mod(item) => {
                        collect(item.content.unwrap().1, &format!("{path}{}::", item.ident), all);
                    }
                    _ => unreachable!(),
                }
            }
        }
        let mut all = Vec::new();
        collect(syn::parse2::<syn::File>(constants(&file(resources))?).unwrap().items, "", &mut all);
        Ok(all)
    }

    #[test]
    fn names_are_constants_in_modules_like_their_folders() {
        let constants = read(
            r#"{ "type": "unit", "copy": "0x1", "name": "me/mod/rifle" },
               { "type": "material", "copy": "0x1", "name": "me/mod/rifle/m_weapon" },
               { "type": "particles", "copy": "0x1", "name": "me/mod/rifle/fx/bolt-blue.2" },
               { "type": "unit", "include": ["0x2"] },
               { "type": "texture", "edit": "0x3" },
               { "animations": "a.json", "unit": "me/mod/rifle" }"#,
        );
        assert_eq!(
            constants.unwrap(),
            [
                r#"RIFLE: Resource<Unit>=("me/mod/rifle")"#,
                r#"rifle::M_WEAPON: Resource<Material>=("me/mod/rifle/m_weapon")"#,
                r#"rifle::fx::BOLT_BLUE_2: Resource<Particles>=("me/mod/rifle/fx/bolt-blue.2")"#,
            ]
        );
    }

    #[test]
    fn every_kind_that_hellforge_makes_has_a_type() {
        let constants = read(
            r#"{ "model": "a.glb", "name": "me/mod/model" },
               { "texture": "a.png", "name": "me/mod/texture" },
               { "icon": "a.png", "name": "me/mod/icon" },
               { "sounds": [], "name": "me/mod/sounds" },
               { "shader": "decal", "name": "me/mod/shader" },
               { "type": "material", "copy": "0x1", "shader": [], "name": "me/mod/material" },
               { "type": "physics", "copy": "0x1", "name": "me/mod/physics" }"#,
        );
        let kinds = ["Icon", "Material", "Unit", "Other", "Unit", "SoundBank", "Texture"];
        for (constant, kind) in constants.unwrap().iter().zip(kinds) {
            assert!(constant.contains(&format!("Resource<{kind}>")), "{constant}");
        }
    }

    #[test]
    fn names_that_rust_does_not_have_are_changed() {
        let constants = read(
            r#"{ "icon": "a.png", "name": "me/mod/type/40k" },
               { "icon": "a.png", "name": "me/mod/self/_" }"#,
        );
        let names: Vec<_> = constants.unwrap().iter().map(|line| line.split(": ").next().unwrap().to_owned()).collect();
        assert_eq!(names, ["self_::__", "r#type::_40K"]);
    }

    #[test]
    fn folders_that_are_not_the_mods_own_stay() {
        let constants = read(
            r#"{ "icon": "a.png", "name": "me/mod/a" },
               { "icon": "a.png", "name": "me/other/a" }"#,
        );
        assert_eq!(
            constants.unwrap(),
            [r#"me::r#mod::A: Resource<Icon>=("me/mod/a")"#, r#"me::other::A: Resource<Icon>=("me/other/a")"#]
        );
    }

    #[test]
    fn a_name_can_be_of_two_kinds_and_in_two_patches() {
        let constants = read(
            r#"{ "type": "texture", "copy": "0x1", "name": "me/mod/skin" },
               { "type": "material", "copy": "0x1", "name": "me/mod/skin" },
               { "type": "material", "copy": "0x1", "name": "me/mod/skin" }"#,
        );
        assert_eq!(
            constants.unwrap(),
            [
                r#"SKIN_MATERIAL: Resource<Material>=("me/mod/skin")"#,
                r#"SKIN_TEXTURE: Resource<Texture>=("me/mod/skin")"#,
            ]
        );
    }

    #[test]
    fn mistakes_in_the_file_say_where_they_are() {
        assert_eq!(read(r#"{ "icon": "a.png" }"#).unwrap_err(), "patches[0].resources[0]: no name");
        assert_eq!(
            read(r#"{ "icon": "a.png", "name": "rifle" }"#).unwrap_err(),
            r#"patches[0].resources[0]: "rifle" is not a resource path, such as "yourname/your_mod/rifle""#
        );
        assert_eq!(
            read(r#"{ "icon": "a", "name": "me/mod/a.b" }, { "icon": "a", "name": "me/mod/a-b" }"#).unwrap_err(),
            r#""me/mod/a-b" and "me/mod/a.b" would both be the constant A_B"#
        );
        assert_eq!(constants("{}").unwrap_err(), "no list of patches");
        assert!(constants("{").unwrap_err().contains("line 1"));
    }
}
