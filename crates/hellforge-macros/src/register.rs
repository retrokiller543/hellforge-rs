use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Error, Ident, ItemImpl, Result};

/// Whether the mod loads without the content: `register`, or `register(optional)`.
pub fn is_optional(arguments: TokenStream) -> Result<bool> {
    if arguments.is_empty() {
        return Ok(false);
    }
    match syn::parse2::<Ident>(arguments.clone()) {
        Ok(option) if option == "optional" => Ok(true),
        _ => Err(Error::new_spanned(arguments, "the only option is `optional`")),
    }
}

/// The entry of a type in the list of content. Those of one line are added by their `index`.
///
/// The macro knows no kinds of content. The compiler finds the one whose trait the type has.
pub fn entry(
    content: &TokenStream,
    line: &TokenStream,
    index: u32,
    optional: bool,
    cfgs: &[&Attribute],
) -> TokenStream {
    quote! {
        #(#cfgs)*
        const _: () = {
            #[::hellforge::__private::linkme::distributed_slice(::hellforge::__private::CONTENT)]
            #[linkme(crate = ::hellforge::__private::linkme)]
            static CONTENT: ::hellforge::__private::Registered = ::hellforge::__private::Registered {
                module: ::core::module_path!(),
                name: ::core::stringify!(#content),
                line: #line,
                index: #index,
                optional: #optional,
                add: |hf| ::hellforge::__private::register(hf, &#content),
            };
        };
    }
}

pub fn expand(arguments: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let optional = is_optional(arguments)?;
    let item: ItemImpl = syn::parse2(item)?;
    if !item.generics.params.is_empty() {
        return Err(Error::new_spanned(item.generics, "`register` adds one type: implement the trait for that one"));
    }
    let content = &item.self_ty;
    let cfgs: Vec<_> = item.attrs.iter().filter(|attribute| attribute.path().is_ident("cfg")).collect();
    let entry = entry(&quote!(#content), &quote!(::core::line!()), 0, optional, &cfgs);
    Ok(quote! {
        #item
        #entry
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_uses_say_what_is_wrong() {
        let error = |arguments, item| expand(arguments, item).unwrap_err().to_string();
        assert_eq!(
            error(
                quote!(weapon),
                quote!(
                    impl WeaponDef for Rifle {}
                )
            ),
            "the only option is `optional`"
        );
        assert_eq!(
            error(
                quote!(),
                quote!(
                    impl<T> WeaponDef for Rifle<T> {}
                )
            ),
            "`register` adds one type: implement the trait for that one"
        );
    }
}
