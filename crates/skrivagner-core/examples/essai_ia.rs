//! Essai de l'assistant depuis la ligne de commande :
//! `SKRIVAGNER_CLE=… cargo run -p skrivagner-core --example essai_ia -- local`
use skrivagner_core::ia::{Action, Assistant, Contexte, local::Local};
use skrivagner_core::reglages::{FournisseurIa, ReglagesIa, ReglagesLocal};
use std::io::Write;

#[tokio::main]
async fn main() {
    let local = std::env::args().nth(1).as_deref() == Some("local");
    let reglages = ReglagesIa {
        fournisseur: if local {
            FournisseurIa::Local
        } else {
            FournisseurIa::Claude
        },
        local: ReglagesLocal {
            cle_env: Some("SKRIVAGNER_CLE".into()),
            ..Default::default()
        },
    };
    if local {
        let l = Local::nouveau(&reglages.local).unwrap();
        println!("Modèles servis : {:?}", l.sonder().await.map(|e| e.modeles));
    }
    let contexte = Contexte {
        titre_roman: "Essai".into(),
        titre_scene: "La gare".into(),
        texte_scene: "Marie attendait sur le quai. Le train était en retard, le train était toujours en retard.".into(),
        ..Default::default()
    };
    let assistant = Assistant::depuis_reglages(&reglages).unwrap();
    let r = assistant
        .demander(&Action::Relire, &contexte, |t| {
            print!("{t}");
            std::io::stdout().flush().unwrap();
        })
        .await;
    println!("\n---\n{:?}", r.map(|r| (r.modele, r.refus, r.texte.len())));
}
