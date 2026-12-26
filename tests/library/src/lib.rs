//! A library whose listener comes with it, though nothing in the mod calls the library.

mod inner {
    use hellforge::event::Heal;
    use hellforge::{Game, Mod, on};

    #[on(heal)]
    fn heal(hf: &Mod<Game>, _: &Heal) {
        hf.log("the library's");
    }
}
