use super::application::{lieu, programme};
use rmcp::model::{
    CallToolRequestParams, ClientCapabilities, ClientConfig, ContentBlock, Implementation,
    ProtocolVersion,
};
use rmcp::service::{serve_client_with_lifecycle, ClientLifecycleMode, RunningService};
use rmcp::transport::TokioChildProcess;
use rmcp::RoleClient;
use serde_json::{json, Value};
use std::path::Path;
use tokio::runtime::Runtime;

pub(super) struct Client {
    pub(super) rt: Runtime,
    pub(super) service: Option<RunningService<RoleClient, ClientConfig>>,
}

pub(super) fn moderne() -> ClientLifecycleMode {
    ClientLifecycleMode::Discover {
        preferred_versions: vec![ProtocolVersion::V_2026_07_28],
    }
}

impl Client {
    pub(super) fn ouvrir(dossier: &Path, suite: &[&str], mode: ClientLifecycleMode) -> Self {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let programme = programme();
        let mut commande = tokio::process::Command::new(&programme[0]);
        commande
            .args(&programme[1..])
            .args(["--mcp", "--demo", &lieu(dossier)])
            .args(suite);
        let service = rt.block_on(async {
            let transport = TokioChildProcess::new(commande).unwrap();
            let nous = Implementation::new("essai", "1.0").with_title("Client d'essai");
            let config = ClientConfig::new(ClientCapabilities::default(), nous);
            serve_client_with_lifecycle(config, transport, mode)
                .await
                .unwrap()
        });
        Client {
            rt,
            service: Some(service),
        }
    }

    pub(super) fn service(&self) -> &RunningService<RoleClient, ClientConfig> {
        self.service.as_ref().unwrap()
    }

    pub(super) fn appeler(
        &self,
        outil: &str,
        arguments: Value,
    ) -> (bool, Value, Vec<ContentBlock>) {
        let Value::Object(arguments) = arguments else {
            panic!()
        };
        let demande = CallToolRequestParams::new(outil.to_owned()).with_arguments(arguments);
        let resultat = self.rt.block_on(self.service().call_tool(demande)).unwrap();
        let donnees = resultat.structured_content.clone().unwrap();
        let textes: Vec<&str> = resultat
            .content
            .iter()
            .filter_map(|b| b.as_text())
            .map(|t| t.text.as_str())
            .collect();
        assert_eq!(textes.len(), 2);
        assert_eq!(serde_json::from_str::<Value>(textes[1]).unwrap(), donnees);
        (resultat.is_error == Some(true), donnees, resultat.content)
    }

    pub(super) fn bon(&self, outil: &str, arguments: Value) -> Value {
        let (erreur, donnees, _) = self.appeler(outil, arguments);
        assert!(!erreur, "{outil} : {donnees}");
        donnees
    }

    pub(super) fn refus(&self, outil: &str, arguments: Value) -> String {
        let (erreur, donnees, _) = self.appeler(outil, arguments);
        assert!(erreur, "{outil} : {donnees}");
        donnees["error"]["code"].as_str().unwrap().to_owned()
    }

    pub(super) fn fin(&self, tache: &Value) -> Value {
        for _ in 0..4 {
            let vue = self.bon("wait_for_tasks", json!({"task_ids": [tache["task_id"]]}));
            if vue["all_finished"] == true {
                return vue["tasks"][0].clone();
            }
        }
        panic!("{tache} ne finit pas");
    }

    pub(super) fn comparer(&self) {
        let tache = self.bon("check_contents", json!({"download_online_version": true}));
        let fin = self.fin(&tache);
        assert_eq!(fin["status"], "done", "{fin}");
    }

    pub(super) fn contents(&self) -> Vec<Value> {
        self.bon("list_contents", json!({}))["content_packs"]
            .as_array()
            .unwrap()
            .clone()
    }

    pub(super) fn dans_l_etat(&self, etat: &str) -> String {
        let contents = self.contents();
        let trouve = contents.iter().find(|c| c["state"] == etat);
        let trouve = trouve.unwrap_or_else(|| panic!("{etat} : {contents:#?}"));
        trouve["content_id"].as_str().unwrap().to_owned()
    }

    pub(super) fn content(&self, id: &str) -> Value {
        self.contents()
            .into_iter()
            .find(|c| c["content_id"] == id)
            .unwrap()
    }

    pub(super) fn fermer(mut self) {
        let service = self.service.take().unwrap();
        self.rt.block_on(service.cancel()).unwrap();
    }
}
