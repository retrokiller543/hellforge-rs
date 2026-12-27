//! Typed constants for the named elements of a screen's XAML.

use std::collections::BTreeMap;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use roxmltree::{Document, Node};
use syn::LitStr;

use crate::file::File;
use crate::resources::{ident, identifier};

/// The namespace of `x:Name`.
const X: &str = "http://schemas.microsoft.com/winfx/2006/xaml";
/// Elements with a `Command`, which is what a click runs.
const BUTTONS: [&str; 7] =
    ["Button", "CheckBox", "Hyperlink", "MenuItem", "RadioButton", "RepeatButton", "ToggleButton"];
/// HellForge cuts a longer name.
const LONGEST: usize = 63;

pub fn expand(arguments: TokenStream) -> syn::Result<TokenStream> {
    let file = File::read_literal(&syn::parse2::<LitStr>(arguments)?)?;
    let constants = constants(&file.text).map_err(|error| file.error(&error))?;
    let (doc, text) = (format!("The screen in `{}`.", file.name), file.include());
    Ok(quote! {
        #[doc = #doc]
        pub const XAML: ::hellforge::ui::Xaml<'static> = ::hellforge::ui::Xaml::Text(#text);
        #constants
    })
}

fn constants(xaml: &str) -> Result<TokenStream, String> {
    let document = Document::parse(xaml.strip_prefix('\u{FEFF}').unwrap_or(xaml)).map_err(|error| error.to_string())?;
    if document.root_element().has_attribute((X, "Class")) {
        return Err("leave out x:Class: a screen has no class of its own".to_owned());
    }
    let mut elements = BTreeMap::new();
    collect(document.root_element(), &mut elements)?;
    if let Some((name, _)) = elements.get("XAML") {
        return Err(format!("{name:?} would be the constant XAML, which is the screen's"));
    }
    let constants = elements.iter().map(|(constant, (name, tag))| {
        let kind = format_ident!("{}", if BUTTONS.contains(&tag.as_str()) { "Button" } else { "Element" });
        let (constant, doc) = (ident(constant), format!("The `{tag}` named `{name}`."));
        quote! {
            #[doc = #doc]
            #[allow(dead_code)]
            pub const #constant: ::hellforge::ui::#kind<'static> = ::hellforge::ui::#kind::new(#name);
        }
    });
    Ok(quote! { #(#constants)* })
}

/// Each name with its element's tag, by the constant's name.
fn collect(node: Node, elements: &mut BTreeMap<String, (String, String)>) -> Result<(), String> {
    let tag = node.tag_name().name();
    if let Some(name) = node.attribute((X, "Name")).or_else(|| node.attribute("Name")) {
        if name.is_empty() || name.len() > LONGEST {
            return Err(format!("{name:?}: a name has 1 to {LONGEST} bytes"));
        }
        let constant = identifier(&words(name), true);
        if let Some((other, _)) = elements.insert(constant.clone(), (name.to_owned(), tag.to_owned())) {
            return Err(if other == name {
                format!("two elements are named {name:?}")
            } else {
                format!("{other:?} and {name:?} would both be the constant {constant}")
            });
        }
    }
    // The names in a template are not the screen's: each use of it has its own.
    if !tag.ends_with("Template") {
        for child in node.children().filter(Node::is_element) {
            collect(child, elements)?;
        }
    }
    Ok(())
}

/// `BuyAll` and `HPBar` as `Buy_All` and `HP_Bar`.
fn words(name: &str) -> String {
    let all: Vec<char> = name.chars().collect();
    let mut words = String::new();
    for (i, &c) in all.iter().enumerate() {
        let starts = i > 0
            && c.is_uppercase()
            && all[i - 1] != '_'
            && (!all[i - 1].is_uppercase() || all.get(i + 1).is_some_and(|next| next.is_lowercase()));
        if starts {
            words.push('_');
        }
        words.push(c);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(elements: &str) -> Result<Vec<String>, String> {
        let xaml = format!(r#"<Grid xmlns="http://presentation" xmlns:x="{X}">{elements}</Grid>"#);
        let items = syn::parse2::<syn::File>(constants(&xaml)?).unwrap().items;
        let text = |item| {
            let syn::Item::Const(syn::ItemConst { ident, expr, .. }) = item else { unreachable!() };
            format!("{ident}: {}", quote!(#expr).to_string().replace(' ', "").replace("::hellforge::ui::", ""))
        };
        Ok(items.into_iter().map(text).collect())
    }

    #[test]
    fn named_elements_are_constants() {
        let constants = read(
            r#"<TextBlock x:Name="Title"/><StackPanel><Button x:Name="BuyAll"/><Border Name="HPBar2"/></StackPanel>
               <Button/><CheckBox x:Name="loud"/><TextBlock x:Name="Type"/>"#,
        );
        let expected = [
            r#"BUY_ALL: Button::new("BuyAll")"#,
            r#"HP_BAR2: Element::new("HPBar2")"#,
            r#"LOUD: Button::new("loud")"#,
            r#"TITLE: Element::new("Title")"#,
            r#"TYPE: Element::new("Type")"#,
        ];
        assert_eq!(constants.unwrap(), expected);
    }

    #[test]
    fn names_in_a_template_are_not_the_screens() {
        let constants = read(
            r#"<Button x:Name="Buy"><Button.Template><ControlTemplate><Border x:Name="Edge"/></ControlTemplate>
               </Button.Template></Button>"#,
        );
        assert_eq!(constants.unwrap(), [r#"BUY: Button::new("Buy")"#]);
    }

    #[test]
    fn mistakes_in_the_xaml_say_what_is_wrong() {
        let error = |elements| read(elements).unwrap_err();
        assert!(error("<Border>").contains("Border"));
        assert_eq!(error(r#"<A x:Name="B"/><A x:Name="B"/>"#), r#"two elements are named "B""#);
        assert_eq!(
            error(r#"<A x:Name="BuyAll"/><A x:Name="Buy_All"/>"#),
            r#""BuyAll" and "Buy_All" would both be the constant BUY_ALL"#
        );
        assert_eq!(error(r#"<A x:Name="Xaml"/>"#), r#""Xaml" would be the constant XAML, which is the screen's"#);
        assert_eq!(error(r#"<A x:Name=""/>"#), r#""": a name has 1 to 63 bytes"#);
        let class = format!(r#"<Grid xmlns="http://presentation" xmlns:x="{X}" x:Class="Shop"/>"#);
        assert_eq!(constants(&class).unwrap_err(), "leave out x:Class: a screen has no class of its own");
    }
}
