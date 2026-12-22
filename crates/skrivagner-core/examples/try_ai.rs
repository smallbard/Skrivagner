//! Essai de l'assistant depuis la ligne de commande :
//! `SKRIVAGNER_KEY=… cargo run -p skrivagner-core --example try_ai -- local`
use skrivagner_core::ai::{AiAction, Assistant, Context, local::Local};
use skrivagner_core::settings::{AiProvider, AiSettings, LocalSettings};
use std::io::Write;

#[tokio::main]
async fn main() {
    let local = std::env::args().nth(1).as_deref() == Some("local");
    let settings = AiSettings {
        provider: if local {
            AiProvider::Local
        } else {
            AiProvider::Claude
        },
        local: LocalSettings {
            key_env: Some("SKRIVAGNER_KEY".into()),
            ..Default::default()
        },
    };
    if local {
        let l = Local::new(&settings.local).unwrap();
        println!("Modèles servis : {:?}", l.probe().await.map(|s| s.models));
    }
    let context = Context {
        novel_title: "Essai".into(),
        scene_title: "La gare".into(),
        scene_text: "Marie attendait sur le quai. Le train était en retard, le train était toujours en retard.".into(),
        ..Default::default()
    };
    let assistant = Assistant::from_settings(&settings).unwrap();
    let r = assistant
        .ask(&AiAction::Review, &context, |t| {
            print!("{t}");
            std::io::stdout().flush().unwrap();
        })
        .await;
    println!("\n---\n{:?}", r.map(|r| (r.model, r.refused, r.text.len())));
}
