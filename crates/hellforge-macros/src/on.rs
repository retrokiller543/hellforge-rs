use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{Error, Expr, FnArg, Ident, ItemFn, Result, Token};

/// `kill`, `damage_pre, priority = 10`, or `spawn, of = HeavySentry`.
struct Arguments {
    event: Ident,
    priority: Option<Expr>,
    /// The content that the event must be about.
    of: Option<Expr>,
}

impl Parse for Arguments {
    fn parse(input: ParseStream) -> Result<Self> {
        let event: Ident = input.parse()?;
        let (mut priority, mut of) = (None, None);
        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let option: Ident = input.parse()?;
            let value = match option.to_string().as_str() {
                "priority" => &mut priority,
                "of" => &mut of,
                _ => return Err(Error::new(option.span(), "the only options are `priority = ...` and `of = ...`")),
            };
            input.parse::<Token![=]>()?;
            if value.replace(input.parse()?).is_some() {
                return Err(Error::new(option.span(), format!("`{option}` is set twice")));
            }
        }
        Ok(Self { event, priority, of })
    }
}

pub fn expand(arguments: TokenStream, item: TokenStream) -> Result<TokenStream> {
    if arguments.is_empty() {
        return Err(Error::new(Span::call_site(), "name the event, such as `#[on(kill)]`"));
    }
    let Arguments { event, priority, of } = syn::parse2(arguments)?;
    let function: ItemFn = syn::parse2(item)?;
    let signature = &function.sig;
    let name = &signature.ident;

    if let Some(receiver @ FnArg::Receiver(_)) = signature.inputs.first() {
        return Err(Error::new_spanned(receiver, "a listener is a free function, not a method"));
    }
    if signature.inputs.is_empty() {
        return Err(Error::new_spanned(signature, "a listener takes the mod first, such as `hf: &Mod<Game>`"));
    }

    // The macro knows no events, so that a new method of `Mod<Init>` is one without a change here. An unknown event is an
    // unknown method, and a priority too many or too few a wrong number of arguments: the compiler reports both.
    let method = format_ident!("on_{}", event, span = event.span());
    let priority = priority.map(|priority| quote!(#priority,));
    // Spanned as the function's parameters, so that a type the event does not have is reported there.
    let values: Vec<_> = signature
        .inputs
        .iter()
        .enumerate()
        .map(|(index, input)| format_ident!("value{index}", span = Span::call_site().located_at(input.span())))
        .collect();
    let hf = &values[0];
    let filter = match (of, values.get(1)) {
        (None, _) => None,
        (Some(of), Some(event)) => Some(quote! {
            if !::hellforge::__private::is_of(#hf, #event, &#of) {
                return;
            }
        }),
        (Some(of), None) => {
            return Err(Error::new_spanned(of, "a listener with `of = ...` takes the event after the mod"));
        }
    };
    // One that takes only the mod can take a `Mod<Game>` where the event has a `Mod<Loader>`.
    let register = match &values[..] {
        [_] => quote!(|hf| hf.#method(#priority LISTENER.alone(hf, #name)?)),
        _ => quote! {
            |hf| hf.#method(#priority |#(#values),*| {
                #filter
                LISTENER.call(#hf, || #name(#(#values),*))
            })
        },
    };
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
                register: #register,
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
        assert_eq!(
            error(quote!(damage_pre, order = 1), listener),
            "the only options are `priority = ...` and `of = ...`"
        );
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
