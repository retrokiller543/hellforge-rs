use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, ItemImpl, Result};

pub fn expand(arguments: TokenStream, item: TokenStream) -> Result<TokenStream> {
    if !arguments.is_empty() {
        return Err(Error::new_spanned(arguments, "`register` takes no arguments"));
    }
    let item: ItemImpl = syn::parse2(item)?;
    if !item.generics.params.is_empty() {
        return Err(Error::new_spanned(item.generics, "`register` adds one type: implement the trait for that one"));
    }
    let content = &item.self_ty;
    let cfgs = item.attrs.iter().filter(|attribute| attribute.path().is_ident("cfg"));

    // The macro knows no kinds of content. The compiler finds the one whose trait the type has.
    Ok(quote! {
        #item

        #(#cfgs)*
        const _: () = {
            #[::hellforge::__private::linkme::distributed_slice(::hellforge::__private::CONTENT)]
            #[linkme(crate = ::hellforge::__private::linkme)]
            static CONTENT: ::hellforge::__private::Registered = ::hellforge::__private::Registered {
                module: ::core::module_path!(),
                name: ::core::stringify!(#content),
                line: ::core::line!(),
                add: |hf| ::hellforge::__private::register(hf, &#content),
            };
        };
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
            "`register` takes no arguments"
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
