use crate::canal::{ecrire, lire, Adresse, Appel, Bonjour, Reponse, PROTOCOLE, REPONSE_MAX};
use crate::outils::{self, CONSIGNES};
use crate::soucis::Souci;
use parking_lot::Mutex;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    Implementation, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ServerHandler, ServiceExt};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{split, BufReader};
use tokio::sync::{mpsc, oneshot};

const OUVERTURE: Duration = Duration::from_secs(30);

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

pub struct Traduction {
    pub nom: String,
    pub version: String,
    pub adresse: Adresse,
    pub lecture: bool,
    pub ouvrir: Box<dyn Fn() -> io::Result<()> + Send + Sync>,
}

type Attentes = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Reponse>>>>>;

struct Lien {
    envoi: mpsc::Sender<Appel>,
    attentes: Attentes,
}

struct Traducteur {
    traduction: Traduction,
    lien: tokio::sync::Mutex<Option<Lien>>,
    dernier: AtomicU64,
}

// ─── Application ─────────────────────────────────────────────────────────────────────────────────

pub fn traduire(traduction: Traduction) -> io::Result<()> {
    let environnement = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let fin = environnement.block_on(async {
        let traducteur = Traducteur {
            traduction,
            lien: tokio::sync::Mutex::new(None),
            dernier: AtomicU64::new(0),
        };
        let service = match traducteur.serve(rmcp::transport::stdio()).await {
            Ok(service) => service,
            Err(rmcp::service::ServerInitializeError::ConnectionClosed(_)) => return Ok(()),
            Err(e) => return Err(io::Error::other(e.to_string())),
        };
        service.waiting().await.map(drop).map_err(io::Error::other)
    });
    environnement.shutdown_background();
    fin
}

impl Traducteur {
    async fn appeler(
        &self,
        client: &Implementation,
        outil: String,
        arguments: Map<String, Value>,
    ) -> Result<Reponse, Souci> {
        let id = self.dernier.fetch_add(1, Ordering::Relaxed);
        let (repond, attend) = oneshot::channel();
        {
            let mut lien = self.lien.lock().await;
            if lien.as_ref().is_none_or(|l| l.attentes.lock().is_none()) {
                *lien = Some(self.joindre(client).await?);
            }
            let Some(lien) = lien.as_ref() else {
                return Err(perdu());
            };
            match lien.attentes.lock().as_mut() {
                Some(attentes) => attentes.insert(id, repond),
                None => return Err(perdu()),
            };
            let appel = Appel {
                id,
                outil,
                arguments,
            };
            lien.envoi.send(appel).await.map_err(|_| perdu())?;
        }
        attend.await.map_err(|_| perdu())
    }

    async fn joindre(&self, client: &Implementation) -> Result<Lien, Souci> {
        let fin = Instant::now() + OUVERTURE;
        let mut ouverte = false;
        let flux = loop {
            match self.traduction.adresse.joindre().await {
                Ok(flux) => break flux,
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(injoignable(&e)),
                Err(e) if ouverte && Instant::now() > fin => return Err(injoignable(&e)),
                Err(_) if ouverte => {}
                Err(_) => {
                    (self.traduction.ouvrir)().map_err(|e| injoignable(&e))?;
                    ouverte = true;
                }
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        };
        let (recoit, mut envoie) = split(flux);
        let mut recoit = BufReader::new(recoit);
        let bonjour = Bonjour {
            protocole: PROTOCOLE,
            nom: client.title.clone().unwrap_or_else(|| client.name.clone()),
            version: Some(client.version.clone()),
            lecture: self.traduction.lecture,
        };
        let salut = async {
            ecrire(&mut envoie, &bonjour).await?;
            lire::<Bonjour>(&mut recoit, REPONSE_MAX).await
        };
        let salut = tokio::time::timeout(Duration::from_secs(20), salut).await;
        match salut {
            Ok(Ok(Some(notre))) if notre.protocole == PROTOCOLE => {}
            Ok(Ok(Some(_))) => {
                return Err(Souci::nouveau(
                    "app_updated",
                    "The app has been updated since this connection started.",
                    "Ask the user to restart the program you run in, then try again.",
                ))
            }
            _ => return Err(perdu()),
        }
        let (envoi, mut a_envoyer) = mpsc::channel::<Appel>(16);
        let attentes: Attentes = Arc::new(Mutex::new(Some(HashMap::new())));
        let siennes = attentes.clone();
        tokio::spawn(async move {
            let envois = async {
                while let Some(appel) = a_envoyer.recv().await {
                    if ecrire(&mut envoie, &appel).await.is_err() {
                        break;
                    }
                }
            };
            let reponses = async {
                while let Ok(Some(reponse)) = lire::<Reponse>(&mut recoit, REPONSE_MAX).await {
                    let attente = siennes.lock().as_mut().and_then(|a| a.remove(&reponse.id));
                    if let Some(attente) = attente {
                        let _ = attente.send(reponse);
                    }
                }
            };
            tokio::select! {
                () = envois => {}
                () = reponses => {}
            }
            *siennes.lock() = None;
        });
        Ok(Lien { envoi, attentes })
    }
}

fn perdu() -> Souci {
    Souci::nouveau(
        "connection_lost",
        "The app closed, or the user disconnected you, before it answered.",
        "Do not assume it worked. Call get_status, then check what really happened.",
    )
}

fn injoignable(e: &io::Error) -> Souci {
    Souci::nouveau(
        "app_not_reachable",
        format!("The app could not be opened or reached ({e})."),
        "Ask the user to open the app, then try again.",
    )
}

// ─── Client ──────────────────────────────────────────────────────────────────────────────────────

impl ServerHandler for Traducteur {
    fn get_info(&self) -> ServerConfig {
        let nous =
            Implementation::new(self.traduction.nom.clone(), self.traduction.version.clone());
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(nous)
            .with_instructions(CONSIGNES)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(outils::annonces()))
    }

    async fn call_tool(
        &self,
        demande: CallToolRequestParams,
        contexte: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if outils::trouver(&demande.name).is_none() {
            return Err(ErrorData::invalid_params("Unknown tool", None));
        }
        let client = contexte
            .client_info()
            .unwrap_or_else(|| Implementation::new("?", "?"));
        let arguments = demande.arguments.unwrap_or_default();
        let reponse = self
            .appeler(&client, demande.name.into_owned(), arguments)
            .await
            .unwrap_or_else(|souci| Reponse {
                texte: souci.phrase(),
                donnees: json!({"ok": false, "error": souci.vue()}),
                erreur: true,
                ..Reponse::default()
            });
        Ok(resultat(reponse).into())
    }
}

fn resultat(reponse: Reponse) -> CallToolResult {
    let mut blocs = vec![
        ContentBlock::text(reponse.texte),
        ContentBlock::text(reponse.donnees.to_string()),
    ];
    let images = reponse.images.into_iter();
    blocs.extend(images.map(|i| ContentBlock::image(i.base64, i.mime)));
    let mut resultat = if reponse.erreur {
        CallToolResult::error(blocs)
    } else {
        CallToolResult::success(blocs)
    };
    resultat.structured_content = Some(reponse.donnees);
    resultat
}

pub fn configuration(nom: &str, programme: &Path) -> String {
    let texte = json!({
        "mcpServers": {
            nom: {
                "command": programme.to_string_lossy(),
                "args": ["--mcp"],
            }
        }
    });
    format!("{texte:#}")
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canal::Ecoute;

    #[test]
    fn configuration_a_coller() {
        let texte = configuration("Outil", Path::new(r"C:\Users\Lina\Outil\Outil.exe"));
        assert!(
            texte.contains(r#""command": "C:\\Users\\Lina\\Outil\\Outil.exe""#),
            "{texte}"
        );
        let relu: Value = serde_json::from_str(&texte).unwrap();
        assert_eq!(relu["mcpServers"]["Outil"]["args"], json!(["--mcp"]));
    }

    #[test]
    fn deux_versions_qui_ne_se_comprennent_pas_le_disent() {
        let environnement = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let souci = environnement.block_on(async {
            let nom = format!("essai-protocole-{}", std::process::id());
            let adresse = Adresse::de(&nom, None).unwrap();
            let mut ecoute = Ecoute::ouvrir(&adresse).unwrap();
            tokio::spawn(async move {
                let (recoit, mut envoie) = split(ecoute.accepter().await.unwrap());
                let mut recoit = BufReader::new(recoit);
                let dit: Bonjour = lire(&mut recoit, REPONSE_MAX).await.unwrap().unwrap();
                let autre = Bonjour {
                    protocole: dit.protocole + 1,
                    ..dit
                };
                ecrire(&mut envoie, &autre).await.unwrap();
            });
            let traducteur = Traducteur {
                traduction: Traduction {
                    nom: "Outil".to_owned(),
                    version: "1".to_owned(),
                    adresse,
                    lecture: false,
                    ouvrir: Box::new(|| Ok(())),
                },
                lien: tokio::sync::Mutex::new(None),
                dernier: AtomicU64::new(0),
            };
            let client = Implementation::new("essai", "1");
            traducteur.joindre(&client).await.err().unwrap()
        });
        assert_eq!(souci.vue()["code"], "app_updated");
        assert!(souci.phrase().contains("restart the program"));
    }
}
