use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, ItemFn, Result};

pub fn expand(arguments: TokenStream, item: TokenStream) -> Result<TokenStream> {
    if !arguments.is_empty() {
        return Err(Error::new_spanned(arguments, "`mod_entry` takes no arguments"));
    }
    let function: ItemFn = syn::parse2(item)?;
    let name = &function.sig.ident;
    Ok(quote! {
        #function

        /// Called by HellForge.
        ///
        /// # Safety
        ///
        /// The pointers are the ones HellForge's mod loader passes.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn hellforge_mod_init(
            api: *const ::hellforge::sys::HfApi,
            raw: *mut ::hellforge::sys::HfMod,
        ) -> ::core::ffi::c_int {
            // SAFETY: the loader's own pointers, passed on.
            unsafe { ::hellforge::__private::run(api, raw, #name) }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_refused() {
        let error = expand(
            quote!(init),
            quote!(
                fn init() {}
            ),
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "`mod_entry` takes no arguments");
    }
}
