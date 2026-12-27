//! `define!`: definitions as lists of settings, which become the traits of `hellforge::content`.

use std::collections::{BTreeMap, BTreeSet};

use proc_macro2::{Delimiter, Group, Spacing, Span, TokenStream, TokenTree};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit_mut::{self, VisitMut};
use syn::{Attribute, Error, Expr, ExprPath, Ident, Path, Result, Token, Type, TypePath, Visibility, braced, token};

use crate::register;
use crate::settings::TRAITS;

/// How a trait has a setting.
#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    /// `Option<&'static str>`.
    Text,
    /// `&'static str`.
    Name,
    /// Its type, and it must be there.
    Required,
    /// `Option<Use<...>>`.
    Uses,
    /// `Option<&'static [...]>`.
    List,
    /// `Option<...>`.
    Setting,
}

/// One of the traits of `hellforge::content`.
pub struct Trait {
    pub name: &'static str,
    /// The trait of all kinds, which a type of this one implements too, and which kind this is.
    pub kind_of: Option<(&'static str, &'static str)>,
    /// The trait that the kinds of this one implement.
    pub kinds: Option<&'static str>,
    /// Whether it has a `tune` function.
    pub tune: bool,
    /// The constant, its form and its type.
    pub settings: &'static [(&'static str, Form, &'static str)],
}

/// The settings that are not constants of a trait, but become its `tune` function.
const TUNING: [&str; 3] = ["copy", "set", "tune"];

/// What stands for a `$value` that a variant does not have.
const MISSING: &str = "__hellforge_missing";

/// `Cluster { title: "Cluster", scale: 1.0 }`.
struct Variant {
    name: Ident,
    values: BTreeMap<String, TokenStream>,
}

/// `pub Rifle: Gun(item::AR23_LIBERATOR) { fire_rate: 900.0 }`.
struct Definition {
    attributes: Vec<Attribute>,
    visibility: Visibility,
    name: Ident,
    word: Ident,
    base: Option<TokenStream>,
    /// The variants that have it, if not all.
    variants: Vec<Ident>,
    settings: TokenStream,
}

struct Input {
    variants: Vec<Variant>,
    definitions: Vec<Definition>,
}

impl Parse for Input {
    fn parse(input: ParseStream) -> Result<Self> {
        let mut variants = Vec::new();
        if input.peek(Ident) && input.peek2(token::Brace) {
            let word: Ident = input.parse()?;
            if word != "variants" {
                return Err(Error::new(word.span(), "a definition is `Name: Kind(base) { ... }`"));
            }
            let content;
            braced!(content in input);
            while !content.is_empty() {
                let name = content.parse()?;
                let settings;
                braced!(settings in content);
                let mut values = BTreeMap::new();
                for (key, value) in settings.call(entries)? {
                    if has_dollar(&value) {
                        return Err(Error::new(value.span(), "a variant's value cannot have another in it"));
                    }
                    if values.insert(key.to_string(), one_token(value)).is_some() {
                        return Err(Error::new(key.span(), format!("`{key}` is set twice")));
                    }
                }
                content.parse::<Option<Token![,]>>()?;
                variants.push(Variant { name, values });
            }
        }
        let mut definitions = Vec::new();
        while !input.is_empty() {
            definitions.push(input.parse()?);
        }
        Ok(Self { variants, definitions })
    }
}

impl Parse for Definition {
    fn parse(input: ParseStream) -> Result<Self> {
        let attributes = input.call(Attribute::parse_outer)?;
        let visibility = input.parse()?;
        let name = input.parse()?;
        input.parse::<Token![:]>()?;
        let word = input.parse()?;
        let base = if input.peek(token::Paren) { Some(input.parse::<Group>()?.stream()) } else { None };
        let mut variants = Vec::new();
        if input.parse::<Option<Token![for]>>()?.is_some() {
            loop {
                variants.push(input.parse()?);
                if input.parse::<Option<Token![,]>>()?.is_none() {
                    break;
                }
            }
        }
        let content;
        braced!(content in input);
        Ok(Self { attributes, visibility, name, word, base, variants, settings: content.parse()? })
    }
}

/// `key: value, ...`, each value as it is in the source.
fn entries(input: ParseStream) -> Result<Vec<(Ident, TokenStream)>> {
    let mut entries = Vec::new();
    while !input.is_empty() {
        let key = input.call(Ident::parse_any)?;
        input.parse::<Token![:]>()?;
        let value = if input.peek(token::Bracket) {
            // It can have what is no expression, such as `a => b`.
            input.parse::<TokenTree>()?.into()
        } else {
            input.parse::<Expr>()?.into_token_stream()
        };
        entries.push((key, value));
        if !input.is_empty() {
            input.parse::<Token![,]>()?;
        }
    }
    Ok(entries)
}

fn is_colon(token: Option<&TokenTree>) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == ':' && punct.spacing() == Spacing::Joint)
}

fn has_dollar(tokens: &TokenStream) -> bool {
    tokens.clone().into_iter().any(|token| match token {
        TokenTree::Punct(punct) => punct.as_char() == '$',
        TokenTree::Group(group) => has_dollar(&group.stream()),
        _ => false,
    })
}

/// So that `$a.and($b)` takes the whole of a value.
fn one_token(value: TokenStream) -> TokenStream {
    if value.clone().into_iter().count() < 2 {
        return value;
    }
    TokenTree::Group(Group::new(Delimiter::None, value)).into()
}

/// Puts a variant's values where the definitions have `$value`, and its types' names where they have those of the block.
struct Fill<'a> {
    variant: Option<&'a Variant>,
    /// Every value that some variant has.
    known: BTreeSet<&'a str>,
    /// Those that the definitions have.
    used: BTreeSet<String>,
    /// The types of the block that this variant has.
    types: BTreeSet<String>,
}

impl Fill<'_> {
    fn fill(&mut self, tokens: TokenStream) -> Result<TokenStream> {
        let mut out = TokenStream::new();
        let mut tokens = tokens.into_iter().peekable();
        // Whether the token before is `.` or `:`, after which a name is not one of the block's types.
        let mut path = false;
        while let Some(token) = tokens.next() {
            let after_path = std::mem::take(&mut path);
            match token {
                TokenTree::Group(group) => {
                    let mut filled = Group::new(group.delimiter(), self.fill(group.stream())?);
                    filled.set_span(group.span());
                    out.extend([TokenTree::Group(filled)]);
                }
                TokenTree::Punct(punct) if punct.as_char() == '$' => {
                    let Some(TokenTree::Ident(name)) = tokens.next() else {
                        return Err(Error::new(punct.span(), "a variant's value is `$name`"));
                    };
                    let key = name.to_string();
                    if !self.known.contains(key.as_str()) {
                        return Err(Error::new(name.span(), format!("no variant has a `{key}`")));
                    }
                    match self.variant.and_then(|variant| variant.values.get(&key)) {
                        Some(value) => out.extend(self.fill(value.clone())?),
                        None => out.extend([TokenTree::Ident(Ident::new(MISSING, name.span()))]),
                    }
                    self.used.insert(key);
                }
                TokenTree::Punct(punct) => {
                    // `slot: Round` has one colon, and `kind::Round` two.
                    path = match punct.as_char() {
                        '.' => true,
                        ':' => punct.spacing() == Spacing::Joint || after_path,
                        _ => false,
                    };
                    out.extend([TokenTree::Punct(punct)]);
                }
                // `Round::X` is a path to something else, such as a component of that name.
                TokenTree::Ident(name) if !after_path && !is_colon(tokens.peek()) => {
                    out.extend([TokenTree::Ident(self.name(name))]);
                }
                token => out.extend([token]),
            }
        }
        Ok(out)
    }

    fn name(&self, name: Ident) -> Ident {
        match self.variant {
            Some(variant) if self.types.contains(&name.to_string()) => {
                format_ident!("{}{}", variant.name, name, span = name.span())
            }
            _ => name,
        }
    }
}

pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let Input { variants, definitions } = syn::parse2(input)?;
    for definition in &definitions {
        for name in &definition.variants {
            if !variants.iter().any(|variant| variant.name == *name) {
                return Err(Error::new(name.span(), format!("there is no variant `{name}`")));
            }
        }
    }
    let each: Vec<_> = if variants.is_empty() { vec![None] } else { variants.iter().map(Some).collect() };
    let known: BTreeSet<_> = variants.iter().flat_map(|variant| variant.values.keys().map(String::as_str)).collect();
    let mut used = BTreeSet::new();
    let mut out = TokenStream::new();
    let mut errors: Option<Error> = None;
    for (index, variant) in each.into_iter().enumerate() {
        let of_variant = |definition: &&Definition| {
            variant.is_none_or(|variant| definition.variants.is_empty() || definition.variants.contains(&variant.name))
        };
        let types = definitions.iter().filter(of_variant).map(|definition| definition.name.to_string()).collect();
        let mut fill = Fill { variant, known: known.clone(), used: BTreeSet::new(), types };
        for definition in definitions.iter().filter(of_variant) {
            match expand_one(definition, &mut fill, index as u32) {
                Ok(tokens) => out.extend(tokens),
                // Each variant would repeat it.
                Err(error) if index == 0 => match &mut errors {
                    Some(errors) => errors.combine(error),
                    None => errors = Some(error),
                },
                Err(error) => {
                    errors.get_or_insert(error);
                }
            }
        }
        used.append(&mut fill.used);
    }
    if let Some(errors) = errors {
        return Err(errors);
    }
    if let Some((variant, name)) = variants
        .iter()
        .find_map(|variant| variant.values.keys().find(|name| !used.contains(*name)).map(|name| (variant, name)))
    {
        return Err(Error::new(variant.name.span(), format!("no definition uses the `{name}` of this variant")));
    }
    Ok(out)
}

fn trait_of(word: &Ident) -> Result<(&'static Trait, &'static str)> {
    // An entity of `kind::Parts` has no trait of its own.
    let (name, kind) = if word == "Parts" { ("EntityDef".to_owned(), "Parts") } else { (format!("{word}Def"), "Any") };
    if let Some(found) = TRAITS.iter().find(|known| known.name == name) {
        return Ok((found, found.kind_of.map_or(kind, |(_, kind)| kind)));
    }
    let words = TRAITS.iter().map(|known| known.name.trim_end_matches("Def"));
    let hint = nearest(&word.to_string(), words).map_or_else(
        || {
            "the kinds are those of `hellforge::content` with a trait, such as `Projectile` for `ProjectileDef`"
                .to_owned()
        },
        |word| format!("did you mean `{word}`?"),
    );
    Err(Error::new(word.span(), format!("there is no kind of content `{word}`: {hint}")))
}

fn expand_one(definition: &Definition, fill: &mut Fill, index: u32) -> Result<TokenStream> {
    let Definition { attributes, visibility, word, .. } = definition;
    let (own, kind) = trait_of(word)?;
    let all = match own.kind_of {
        Some((all, _)) => TRAITS.iter().find(|known| known.name == all).expect("a kind is of a known trait"),
        None => own,
    };
    let is_kind = own.kind_of.is_some();
    let name = fill.name(definition.name.clone());
    let span = name.span();

    let mut constants = TokenStream::new();
    let mut constants_of_kind = TokenStream::new();
    let mut tuning: [Option<TokenStream>; 3] = Default::default();
    let mut seen = BTreeSet::new();

    let base = definition.base.as_ref().map(|base| fill.fill(base.clone())).transpose()?;
    let base_setting = all.settings.iter().find(|(name, ..)| *name == "BASE");
    match (base, all.kinds) {
        (Some(base), _) if is_missing(&base) => {
            return Err(Error::new(word.span(), format!("`{name}` has no base: its variant does not have the value")));
        }
        (Some(base), Some(kinds)) if kind != "Parts" => {
            let kinds = format_ident!("{kinds}");
            let kind = format_ident!("{kind}");
            constants.extend(quote_spanned! {base.span()=>
                const BASE: <::hellforge::content::kind::#kind as ::hellforge::content::#kinds>::Base = #base;
            });
        }
        (Some(base), None) if base_setting.is_some() => {
            let setting = base_setting.expect("it is there");
            constants.extend(constant(&Ident::new("BASE", base.span()), setting, base)?.unwrap_or_default());
        }
        (Some(base), _) => {
            return Err(Error::new(base.span(), format!("a definition of `{word}` has no base")));
        }
        (None, Some(_)) if kind == "Parts" => constants.extend(quote! {
            const BASE: ::hellforge::content::NoBase = ::hellforge::content::NoBase;
        }),
        (None, Some(_)) => {
            return Err(Error::new(word.span(), format!("name the base that it copies: `{word}(...)`")));
        }
        (None, None) => {}
    }

    for (key, value) in entries.parse2(fill.fill(definition.settings.clone())?)? {
        let text = key.to_string();
        if !seen.insert(text.clone()) {
            return Err(Error::new(key.span(), format!("`{text}` is set twice")));
        }
        if let Some(place) = TUNING.iter().position(|name| *name == text).filter(|_| all.tune) {
            tuning[place] = tune(place, value)?;
            continue;
        }
        let constant_name = text.to_uppercase();
        let find = |of: &'static Trait| of.settings.iter().find(|(name, ..)| *name == constant_name && text != "base");
        let ident = Ident::new(&constant_name, key.span());
        if let Some(setting) = find(all) {
            constants.extend(constant(&ident, setting, value)?);
        } else if let Some(setting) = is_kind.then_some(own).and_then(find) {
            constants_of_kind.extend(constant(&ident, setting, value)?);
        } else {
            return Err(Error::new(key.span(), unknown(&text, word, all, own)));
        }
    }

    let tune = tuning.iter().any(Option::is_some).then(|| {
        quote! {
            fn tune(
                hf: &::hellforge::Mod<::hellforge::Init>,
                entity: ::hellforge::id::ResourceId,
            ) -> ::core::result::Result<(), ::hellforge::Error> {
                #(#tuning)*
                ::core::result::Result::Ok(())
            }
        }
    });
    let kind = all.kinds.map(|_| {
        let kind = format_ident!("{kind}");
        quote!(type Kind = ::hellforge::content::kind::#kind;)
    });

    let cfgs: Vec<_> = attributes.iter().filter(|attribute| attribute.path().is_ident("cfg")).collect();
    let (marks, others): (Vec<_>, Vec<_>) =
        attributes.iter().partition(|attribute| attribute.path().is_ident("register"));
    let mut entries = TokenStream::new();
    for mark in marks {
        let arguments = match &mark.meta {
            syn::Meta::List(list) => list.tokens.clone(),
            _ => TokenStream::new(),
        };
        let optional = register::is_optional(arguments)?;
        entries.extend(register::entry(&quote!(#name), &line(definition.name.span()), index, optional, &cfgs));
    }

    let trait_name = format_ident!("{}", all.name, span = word.span());
    let of_kind = is_kind.then(|| {
        let trait_name = format_ident!("{}", own.name, span = word.span());
        quote_spanned! {span=>
            #(#cfgs)*
            impl ::hellforge::content::#trait_name for #name { #constants_of_kind }
        }
    });
    Ok(quote_spanned! {span=>
        #(#others)*
        #visibility struct #name;

        #(#cfgs)*
        impl ::hellforge::content::#trait_name for #name {
            #kind
            #constants
            #tune
        }
        #of_kind
        #entries
    })
}

/// Where in its file it is, for the order of the content and for errors.
fn line(span: Span) -> TokenStream {
    if proc_macro::is_available() {
        let line = u32::try_from(span.unwrap().start().line()).unwrap_or_default();
        quote!(#line)
    } else {
        quote!(::core::line!())
    }
}

fn unknown(name: &str, word: &Ident, all: &'static Trait, own: &'static Trait) -> String {
    let names: Vec<_> = all
        .settings
        .iter()
        .chain(own.settings)
        .map(|(name, ..)| name.to_lowercase())
        .chain(TUNING.iter().filter(|_| all.tune).map(|name| (*name).to_owned()))
        .collect();
    let hint = match nearest(name, names.iter().map(String::as_str)) {
        Some(near) => format!("did you mean `{near}`?"),
        None => format!("see the constants of `{}`", own.name),
    };
    format!("`{word}` has no setting `{name}`: {hint}")
}

/// The one that differs by a letter or two.
fn nearest<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    names.map(|other| (distance(name, other), other)).filter(|(distance, _)| *distance <= 2).min().map(|(_, near)| near)
}

fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, a) in a.bytes().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in b.bytes().enumerate() {
            let changed = before + usize::from(a != b);
            before = row[j + 1];
            row[j + 1] = changed.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

fn is_missing(tokens: &TokenStream) -> bool {
    tokens.clone().into_iter().any(|token| match token {
        TokenTree::Ident(name) => name == MISSING,
        TokenTree::Group(group) => is_missing(&group.stream()),
        _ => false,
    })
}

/// A setting as a constant of its trait, or nothing when its variant does not have the value.
fn constant(name: &Ident, setting: &(&str, Form, &str), value: TokenStream) -> Result<Option<TokenStream>> {
    let &(_, form, of) = setting;
    if form == Form::List || is_flags(of) {
        return list(name, form, of, value);
    }
    if is_missing(&value) {
        return Ok(None);
    }
    let some = quote!(::core::option::Option::Some);
    let option = quote!(::core::option::Option);
    let text = quote!(&'static ::core::primitive::str);
    let span = value.span();
    let (of, value) = match form {
        Form::Text => (quote!(#option<#text>), quote_spanned!(span=> #some(#value))),
        Form::Name => (text, value),
        Form::Uses => {
            let value = used(expression(value, of)?);
            let of = path_of(of)?;
            (quote!(#option<::hellforge::content::Use<#of>>), quote_spanned!(span=> #some(#value)))
        }
        Form::Required | Form::Setting | Form::List => {
            let mut value = expression(value, of)?;
            if of.starts_with("Use<") {
                value = used(value);
            }
            let of = path_of(of)?;
            match form {
                Form::Required => (quote!(#of), quote!(#value)),
                _ => (quote!(#option<#of>), quote_spanned!(span=> #some(#value))),
            }
        }
    };
    Ok(Some(quote_spanned!(name.span()=> const #name: #of = #value;)))
}

/// Sets of flags, which a list puts together.
fn is_flags(of: &str) -> bool {
    matches!(of, "Traits" | "Factions")
}

/// `a`, or `a => b`.
struct Item {
    value: TokenStream,
    to: Option<TokenStream>,
}

fn items(tokens: TokenStream) -> Result<Vec<Item>> {
    let parser = |input: ParseStream| {
        Punctuated::<Item, Token![,]>::parse_terminated_with(input, |input| {
            let value: Expr = input.parse()?;
            let to = match input.parse::<Option<Token![=>]>>()? {
                Some(_) => Some(input.parse::<Expr>()?.into_token_stream()),
                None => None,
            };
            Ok(Item { value: value.into_token_stream(), to })
        })
    };
    let mut out = Vec::new();
    for item in parser.parse2(tokens)? {
        // What its variant does not have is left out. A list in it, such as a variant's, is part of this one.
        if is_missing(&item.value) || item.to.as_ref().is_some_and(is_missing) {
            continue;
        }
        match (&item.to, bracketed(&item.value)) {
            (None, Some(inner)) => out.extend(items(inner)?),
            _ => out.push(item),
        }
    }
    Ok(out)
}

/// What is in `[...]`, if that is all there is.
fn bracketed(value: &TokenStream) -> Option<TokenStream> {
    let mut tokens = value.clone().into_iter();
    match (tokens.next(), tokens.next()) {
        (Some(TokenTree::Group(group)), None) => match group.delimiter() {
            Delimiter::Bracket => Some(group.stream()),
            Delimiter::None => bracketed(&group.stream()),
            _ => None,
        },
        _ => None,
    }
}

fn list(name: &Ident, form: Form, of: &str, value: TokenStream) -> Result<Option<TokenStream>> {
    let of_path = path_of(of)?;
    let some = quote!(::core::option::Option::Some);
    let Some(inner) = bracketed(&value) else {
        // One that is a constant elsewhere.
        if is_missing(&value) {
            return Ok(None);
        }
        let value = expression(value, of)?;
        return Ok(Some(match form {
            Form::List => quote_spanned! {name.span()=>
                const #name: ::core::option::Option<&'static [#of_path]> = #some(#value);
            },
            Form::Required => quote_spanned!(name.span()=> const #name: #of_path = #value;),
            _ => quote_spanned!(name.span()=> const #name: ::core::option::Option<#of_path> = #some(#value);),
        }));
    };
    let had_items = !inner.is_empty();
    let items = items(inner)?.into_iter().map(|item| element(item, of)).collect::<Result<Vec<_>>>()?;
    if items.is_empty() && had_items {
        return Ok(None);
    }
    if is_flags(of) {
        let mut items = items.into_iter();
        let first = items.next().ok_or_else(|| Error::new(value.span(), "the list is empty"))?;
        let flags = items.fold(first, |flags, item| quote!(#flags.and(#item)));
        return Ok(Some(match form {
            Form::Required => quote_spanned!(name.span()=> const #name: #of_path = #flags;),
            _ => quote_spanned!(name.span()=> const #name: ::core::option::Option<#of_path> = #some(#flags);),
        }));
    }
    Ok(Some(quote_spanned! {name.span()=>
        const #name: ::core::option::Option<&'static [#of_path]> = #some(&[#(#items),*]);
    }))
}

/// One of a list, whose type says how it is written.
fn element(Item { value, to }: Item, of: &str) -> Result<TokenStream> {
    let content = quote!(::hellforge::content);
    let span = value.span();
    if let Some(to) = to {
        let to = expression(to, "")?;
        return match of {
            "EditorEntity" => {
                let value = used(expression(value, "")?);
                Ok(quote_spanned!(span=> #content::EditorEntity::new(#value, #to)))
            }
            "Mount" => {
                let to = used(to);
                Ok(quote_spanned!(span=> #content::Mount::new(#value, #to)))
            }
            "TextureSwap" => Ok(quote_spanned!(span=> #content::TextureSwap::new(#value, #to))),
            "Part" => {
                let to = used(to);
                Ok(quote_spanned!(span=> #content::Part::of::<::hellforge::fields::#value>(#to)))
            }
            _ => Err(Error::new(span, "`=>` is not for this list")),
        };
    }
    let mut value = expression(value, of)?;
    match (of, &mut value) {
        ("Color", Expr::Lit(_)) => return Ok(quote_spanned!(span=> ::hellforge::Color::rgb(#value))),
        ("Part", Expr::Lit(_)) => return Ok(quote_spanned!(span=> #content::Part::numbered(#value))),
        ("&'static dyn Settings<ResourceId>", Expr::Struct(settings)) => {
            settings_of(settings);
            return Ok(quote_spanned!(span=> &#value));
        }
        _ => {}
    }
    if is_flags(of)
        && let Expr::Path(ExprPath { path, .. }) = &value
        && let Some(flag) = path.get_ident()
    {
        let of = format_ident!("{of}");
        return Ok(quote!(#content::#of::#flag));
    }
    Ok(value.into_token_stream())
}

/// `WeaponMagazine { ... }`, as one of `fields::settings` whose other fields are not set.
fn settings_of(settings: &mut syn::ExprStruct) {
    if let Some(name) = settings.path.get_ident() {
        settings.path = syn::parse_quote!(::hellforge::fields::settings::#name);
    }
    if settings.rest.is_none() && settings.dot2_token.is_none() {
        let path = &settings.path;
        settings.rest = Some(syn::parse_quote!(#path::BASE));
        settings.dot2_token = Some(Default::default());
        if !settings.fields.empty_or_trailing() {
            settings.fields.push_punct(Default::default());
        }
    }
}

/// The enums whose variants can stand alone, because the setting says which enum it is.
const ENUMS: [&str; 7] = ["Direction", "MissionRule", "Category", "Beacon", "Size", "SquadKind", "Burst"];

/// The value of a setting of this type, with `own(Type)` for `own(&Type)`, and with the setting's type and the crate's
/// functions in scope.
fn expression(value: TokenStream, of: &str) -> Result<Expr> {
    let mut value = ungrouped(value)?;
    if let Expr::Path(ExprPath { qself: None, path, .. }) = &value
        && let Some(name) = path.get_ident()
        && ENUMS.contains(&of)
        && name.to_string().contains(|c: char| c.is_ascii_lowercase())
    {
        let of = format_ident!("{of}", span = name.span());
        return Ok(syn::parse_quote!(::hellforge::content::#of::#name));
    }
    let name = of.split('<').next().unwrap_or(of);
    if name.starts_with("settings::")
        && let Expr::Struct(settings) = &mut value
    {
        settings_of(settings);
    }
    InScope { of: name }.visit_expr_mut(&mut value);
    Ok(value)
}

/// The expression, out of the group that a variant's value is in.
fn ungrouped(value: TokenStream) -> Result<Expr> {
    let mut value: Expr = syn::parse2(value)?;
    while let Expr::Group(group) = value {
        value = *group.expr;
    }
    Ok(value)
}

struct InScope<'a> {
    of: &'a str,
}

impl VisitMut for InScope<'_> {
    fn visit_expr_mut(&mut self, value: &mut Expr) {
        if let Expr::Call(call) = value
            && let Expr::Path(ExprPath { qself: None, path, .. }) = &*call.func
            && let Some(name) = path.get_ident()
            && (name == "own" || name == "provided" || name == "vanilla")
        {
            let span = name.span();
            let is_own = name == "own";
            *call.func = syn::parse_quote_spanned!(span=> ::hellforge::content::#name);
            if is_own
                && let Some(argument) = call.args.first_mut()
                && matches!(argument, Expr::Path(_))
            {
                *argument = syn::parse_quote!(&#argument);
            }
            return;
        }
        visit_mut::visit_expr_mut(self, value);
    }

    fn visit_path_mut(&mut self, path: &mut Path) {
        visit_mut::visit_path_mut(self, path);
        if path.leading_colon.is_none()
            && path.segments.len() < 3
            && let Some(first) = path.segments.first()
            && !self.of.is_empty()
            && first.ident == self.of
        {
            *path = syn::parse_quote!(::hellforge::__private::ty::#path);
        }
    }
}

fn is_call_of(value: &Expr, names: &[&str]) -> bool {
    matches!(value, Expr::Call(call) if matches!(&*call.func, Expr::Path(path)
        if path.path.segments.last().is_some_and(|last| names.iter().any(|name| last.ident == name))))
}

/// As a `Use`: `own(...)`, `provided(...)` and `vanilla(...)` are, and an id is one of the game's.
fn used(value: Expr) -> Expr {
    if is_call_of(&value, &["own", "provided", "vanilla"]) {
        return value;
    }
    syn::parse_quote_spanned!(value.span()=> ::hellforge::content::vanilla(#value))
}

/// The type of a setting, from anywhere.
fn path_of(of: &str) -> Result<Type> {
    struct Whole;
    impl VisitMut for Whole {
        fn visit_path_mut(&mut self, path: &mut Path) {
            visit_mut::visit_path_mut(self, path);
            let is_primitive =
                path.get_ident().is_some_and(|name| name.to_string().starts_with(|c: char| c.is_lowercase()));
            *path = if is_primitive {
                syn::parse_quote!(::core::primitive::#path)
            } else {
                syn::parse_quote!(::hellforge::__private::ty::#path)
            };
        }
        fn visit_type_path_mut(&mut self, of: &mut TypePath) {
            self.visit_path_mut(&mut of.path);
        }
    }
    let mut of: Type = syn::parse_str(of)?;
    Whole.visit_type_mut(&mut of);
    Ok(of)
}

/// The part of the `tune` function for `copy`, `set` or `tune`.
fn tune(place: usize, value: TokenStream) -> Result<Option<TokenStream>> {
    if is_missing(&value) && bracketed(&value).is_none() {
        return Ok(None);
    }
    if TUNING[place] == "tune" {
        return Ok(Some(quote_spanned! {value.span()=>
            let tune: fn(
                &::hellforge::Mod<::hellforge::Init>,
                ::hellforge::id::ResourceId,
            ) -> ::core::result::Result<(), ::hellforge::Error> = #value;
            tune(hf, entity)?;
        }));
    }
    let is_copy = TUNING[place] == "copy";
    let form = if is_copy { "`entity::OTHER => Component::FIELD`" } else { "`Component::FIELD => value`" };
    let Some(inner) = bracketed(&value) else {
        return Err(Error::new(value.span(), format!("this is a list of {form}")));
    };
    let mut lines = TokenStream::new();
    for Item { value, to } in items(inner)? {
        let to = to.ok_or_else(|| Error::new(value.span(), format!("this is {form}")))?;
        let (field, other) = if is_copy { (to, value) } else { (value, to) };
        let mut field = ungrouped(field)?;
        FieldsInScope.visit_expr_mut(&mut field);
        let span = field.span();
        let other = ungrouped(other)?;
        lines.extend(if is_copy {
            quote_spanned!(span=> ::hellforge::__private::Copied::copy(#field, hf, entity, #other)?;)
        } else if let Expr::Call(call) = &other
            && is_call_of(&other, &["own"])
            && let Some(own) = call.args.first()
        {
            quote_spanned!(span=> hf.set(entity, #field, ::hellforge::__private::Number::number(hf.add(&#own)?))?;)
        } else if let Expr::Call(call) = &other
            && is_call_of(&other, &["provided"])
            && let Some(content) = call.args.first()
        {
            quote_spanned!(span=> hf.set(entity, #field, ::hellforge::__private::Number::number(hf.provided(#content)?))?;)
        } else {
            quote_spanned!(span=> hf.set(entity, #field, #other)?;)
        });
    }
    Ok(Some(lines).filter(|lines| !lines.is_empty()))
}

/// `WeaponMagazine::CAPACITY` is one of `hellforge::fields`.
struct FieldsInScope;

impl VisitMut for FieldsInScope {
    fn visit_expr_path_mut(&mut self, value: &mut ExprPath) {
        let path = &value.path;
        if path.leading_colon.is_none()
            && path.segments.len() == 2
            && path.segments[0].ident.to_string().starts_with(|c: char| c.is_ascii_uppercase())
        {
            value.path = syn::parse_quote!(::hellforge::fields::#path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(input: TokenStream) -> String {
        expand(input).unwrap_err().to_string()
    }

    fn text(input: TokenStream) -> String {
        expand(input).unwrap().to_string().replace(' ', "")
    }

    #[test]
    fn wrong_uses_say_what_is_wrong() {
        let cases = [
            (quote!(Round: Projectil(base) {}), "there is no kind of content `Projectil`: did you mean `Projectile`?"),
            (
                quote!(Gun: Sentry(base) { fire_rat: 1.0 }),
                "`Sentry` has no setting `fire_rat`: did you mean `fire_rate`?",
            ),
            (
                quote!(Gun: Sentry(base) { wings: 2 }),
                "`Sentry` has no setting `wings`: see the constants of `SentryDef`",
            ),
            (quote!(Gun: Sentry(base) { title: "a", title: "b" }), "`title` is set twice"),
            (quote!(Gun: Sentry {}), "name the base that it copies: `Sentry(...)`"),
            (quote!(Top: Heading(base) {}), "a definition of `Heading` has no base"),
            (quote!(Round { base: 1 }), "a definition is `Name: Kind(base) { ... }`"),
            (quote!(Gun: Sentry(base) { magazine: $rounds }), "no variant has a `rounds`"),
            (quote!(Gun: Sentry(base) for Gas {}), "there is no variant `Gas`"),
            (quote!(Gun: Sentry(base) { copy: [other] }), "this is `entity::OTHER => Component::FIELD`"),
            (quote!(#[register(maybe)] Gun: Sentry(base) {}), "the only option is `optional`"),
            (
                quote!(variants { Gas { title: "Gas" } } Gun: Sentry(base) {}),
                "no definition uses the `title` of this variant",
            ),
            (
                quote!(variants { Gas { like: gas } Fire {} } Gun: Sentry($like) {}),
                "`FireGun` has no base: its variant does not have the value",
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(error(input), expected);
        }
    }

    #[test]
    fn a_variant_has_types_of_its_own() {
        let text = text(quote! {
            variants { Gas { rounds: 5 } Fire {} }
            Round: Projectile(kind::Round) {}
            Gun: Sentry(base) { projectile: own(Round), magazine: $rounds }
        });
        assert!(text.contains("structGasRound;") && text.contains("structFireGun;"), "{text}");
        assert!(text.contains("own(&GasRound)") && text.contains("own(&FireRound)"), "{text}");
        // A path's last name is not the block's type.
        assert!(text.contains("kind::Round") && !text.contains("kind::GasRound"), "{text}");
        // What a variant does not have is as if it were not set.
        assert_eq!(text.matches("constMAGAZINE").count(), 1, "{text}");
    }

    #[test]
    fn a_definition_can_be_for_some_variants() {
        let text = text(quote! {
            variants { Gas {} Fire {} }
            Gun: Sentry(one) for Gas {}
            Gun: Sentry(two) for Fire {}
        });
        assert_eq!(text.matches("structGasGun").count(), 1);
        assert_eq!(text.matches("structFireGun").count(), 1);
    }

    #[test]
    fn lists_take_a_variants_list() {
        let text = text(quote! {
            variants { Gas { effect: [GAS, STUN] } Plain {} }
            Call: Stratagem(base) { name: "call", traits: [ORBITAL, $effect] }
        });
        let flags = "::hellforge::content::Traits::";
        assert!(text.contains(&format!("{flags}ORBITAL.and({flags}GAS).and({flags}STUN)")), "{text}");
        assert!(text.contains(&format!("Some({flags}ORBITAL)")), "{text}");
    }

    #[test]
    fn a_value_can_be_provided_by_another_mod() {
        let text = text(quote!(
            Gun: Sentry(base) { projectile: provided(core::ROUND), set: [Fires::ROUND => provided(core::ROUND)] }
        ));
        assert!(text.contains("Some(::hellforge::content::provided(core::ROUND))"), "{text}");
        assert!(text.contains("hf.provided(core::ROUND)?"), "{text}");
    }

    #[test]
    fn a_variants_value_can_be_the_mods_own() {
        let text = text(quote! {
            variants { Gas { fires: own(Round) } }
            Round: Projectile(base) {}
            Gun: Sentry(base) { projectile: $fires }
            Rack: Entity(base) { set: [HellpodRack::SLOT0_ITEM => $fires] }
        });
        assert!(text.contains("Some(::hellforge::content::own(&GasRound))"), "{text}");
        assert!(text.contains("hf.add(&GasRound)"), "{text}");
    }

    #[test]
    fn every_type_of_a_setting_can_be_read() {
        for known in TRAITS {
            for (name, form, of) in known.settings {
                if !matches!(form, Form::Text | Form::Name) {
                    assert!(path_of(of).is_ok(), "{} {name}: {of}", known.name);
                }
            }
        }
    }
}
