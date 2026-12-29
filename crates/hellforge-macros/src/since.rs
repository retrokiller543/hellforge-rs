//! `#[since(6)]`, for the functions of the `hellforge` crate itself.

use proc_macro2::{TokenStream, TokenTree};
use quote::quote;
use syn::LitInt;

/// The function twice: `pub` with the feature, and only for the crate without it.
pub fn expand(arguments: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let version: u32 = syn::parse2::<LitInt>(arguments)?.base10_parse()?;
    let feature = format!("sdk-{version}");
    let is_pub = |token: &TokenTree| matches!(token, TokenTree::Ident(ident) if ident == "pub");
    let tokens: Vec<_> = item.clone().into_iter().collect();
    let Some(at) = tokens.iter().position(is_pub) else {
        return Err(syn::Error::new_spanned(item, "only what is `pub` is for some SDK versions"));
    };
    let (before, after) = (&tokens[..at], &tokens[at + 1..]);
    let public = &tokens[at];
    Ok(quote! {
        #[cfg(feature = #feature)]
        #(#before)* #public #(#after)*
        #[cfg(not(feature = #feature))]
        #(#before)* #public(crate) #(#after)*
    })
}
