use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{Error, Expr, FnArg, Ident, ItemFn, Result, Token};

/// The one event whose method takes a priority, before the listener.
const WITH_PRIORITY: &str = "damage_pre";

/// `kill`, or `damage_pre, priority = 10`.
struct Arguments {
    event: Ident,
    priority: Option<Expr>,
}

impl Parse for Arguments {
    fn parse(input: ParseStream) -> Result<Self> {
        let event: Ident = input.parse()?;
        let mut priority = None;
        if input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let option: Ident = input.parse()?;
            if option != "priority" {
                return Err(Error::new(option.span(), "the only option is `priority = ...`"));
            }
            if event != WITH_PRIORITY {
                return Err(Error::new(option.span(), format!("only `{WITH_PRIORITY}` takes a priority")));
            }
            input.parse::<Token![=]>()?;
            priority = Some(input.parse()?);
            input.parse::<Option<Token![,]>>()?;
        }
        Ok(Self { event, priority })
    }
}

pub fn expand(arguments: TokenStream, item: TokenStream) -> Result<TokenStream> {
    if arguments.is_empty() {
        return Err(Error::new(Span::call_site(), "name the event, such as `#[on(kill)]`"));
    }
    let Arguments { event, priority } = syn::parse2(arguments)?;
    let function: ItemFn = syn::parse2(item)?;
    let signature = &function.sig;
    let name = &signature.ident;

    if let Some(receiver @ FnArg::Receiver(_)) = signature.inputs.first() {
        return Err(Error::new_spanned(receiver, "a listener is a free function, not a method"));
    }
    if signature.inputs.is_empty() {
        return Err(Error::new_spanned(signature, "a listener takes the mod first, such as `hf: &Mod<Game>`"));
    }

    // An unknown event is then an unknown method, which the compiler reports at the event's name.
    let method = format_ident!("on_{}", event, span = event.span());
    let priority = (event == WITH_PRIORITY).then(|| match priority {
        Some(priority) => quote!(#priority,),
        None => quote!(0,),
    });
    // Spanned as the function's parameters, so that a type the event does not have is reported there.
    let values: Vec<_> = signature
        .inputs
        .iter()
        .enumerate()
        .map(|(index, input)| format_ident!("value{index}", span = Span::call_site().located_at(input.span())))
        .collect();
    let hf = &values[0];
    let cfgs = function.attrs.iter().filter(|attribute| attribute.path().is_ident("cfg"));

    Ok(quote! {
        #function

        #(#cfgs)*
        const _: () = {
            #[::hellforge::__private::linkme::distributed_slice(::hellforge::__private::LISTENERS)]
            #[linkme(crate = ::hellforge::__private::linkme)]
            static LISTENER: ::hellforge::__private::Listener = ::hellforge::__private::Listener {
                module: ::core::module_path!(),
                function: ::core::stringify!(#name),
                line: ::core::line!(),
                register: |hf| hf.#method(#priority |#(#values),*| {
                    LISTENER.call(#hf, || #name(#(#values),*))
                }),
            };
        };
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(arguments: TokenStream, item: TokenStream) -> String {
        expand(arguments, item).unwrap_err().to_string()
    }

    #[test]
    fn wrong_uses_say_what_is_wrong() {
        let listener = quote!(
            fn listener(hf: &Mod<Game>) {}
        );
        assert_eq!(error(quote!(), listener.clone()), "name the event, such as `#[on(kill)]`");
        assert_eq!(error(quote!(kill, priority = 1), listener.clone()), "only `damage_pre` takes a priority");
        assert_eq!(error(quote!(damage_pre, order = 1), listener), "the only option is `priority = ...`");
        assert_eq!(
            error(
                quote!(kill),
                quote!(
                    fn listener(&self) {}
                )
            ),
            "a listener is a free function, not a method"
        );
        assert_eq!(
            error(
                quote!(kill),
                quote!(
                    fn listener() {}
                )
            ),
            "a listener takes the mod first, such as `hf: &Mod<Game>`"
        );
    }
}
