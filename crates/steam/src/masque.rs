#[derive(Debug, Default)]
pub struct Masque {
    pub tout_montrer: bool,
    mots: Vec<(String, String)>,
}

impl Masque {
    pub fn cacher(&mut self, mot: &str, a_la_place: &str) {
        let mot = mot.trim();
        if mot.chars().count() > 2 && !self.mots.iter().any(|(connu, _)| connu == mot) {
            self.mots.push((mot.to_owned(), a_la_place.to_owned()));
            self.mots
                .sort_by_key(|(mot, _)| std::cmp::Reverse(mot.len()));
        }
    }

    pub fn nom<'a>(&self, mot: &'a str, a_la_place: &'a str) -> &'a str {
        if self.tout_montrer {
            mot
        } else {
            a_la_place
        }
    }

    pub fn appliquer(&self, texte: &str) -> String {
        if self.tout_montrer {
            return texte.to_owned();
        }
        let mut texte = sans_utilisateur(texte);
        for (mot, a_la_place) in &self.mots {
            texte = texte.replace(mot, a_la_place);
        }
        texte
    }
}

fn sans_utilisateur(texte: &str) -> String {
    const PARENTS: [&str; 3] = ["users", "utilisateurs", "home"];
    let mut sortie = String::with_capacity(texte.len());
    let mut cacher = false;
    for morceau in texte.split_inclusive(['\\', '/']) {
        let nom = morceau.trim_end_matches(['\\', '/']);
        let fin = &morceau[nom.len()..];
        if cacher && !nom.is_empty() {
            sortie.push_str("<user>");
            sortie.push_str(fin);
            cacher = false;
        } else {
            sortie.push_str(morceau);
            cacher = (cacher && nom.is_empty())
                || (!fin.is_empty() && PARENTS.iter().any(|p| nom.eq_ignore_ascii_case(p)));
        }
    }
    sortie
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rien_de_personnel_ne_reste() {
        let mut masque = Masque::default();
        masque.cacher("Sons", "<title>");
        masque.cacher("Sons du port", "<title>");
        masque.cacher("76561190000000001", "<you>");
        masque.cacher("", "<vide>");
        masque.cacher("de", "<court>");
        for (texte, attendu) in [
            (
                r"C:\Users\Lina B\AppData\Local\a.gma",
                r"C:\Users\<user>\AppData\Local\a.gma",
            ),
            (r"c:\\USERS\\lina\\a", r"c:\\USERS\\<user>\\a"),
            (r"D:\Users\lina", r"D:\Users\<user>"),
            ("/home/lina/x", "/home/<user>/x"),
            ("Sons du port, Sons", "<title>, <title>"),
            ("compte 76561190000000001", "compte <you>"),
            ("bord de mer", "bord de mer"),
            ("Steam result 25", "Steam result 25"),
        ] {
            assert_eq!(masque.appliquer(texte), attendu);
        }
        assert_eq!(masque.nom("A", "<title>"), "<title>");
        masque.tout_montrer = true;
        assert_eq!(masque.nom("A", "<title>"), "A");
        assert_eq!(masque.appliquer("Sons"), "Sons");
    }
}
