//! Identify the deliverables of a written request independently. Asking for an
//! explanation first doesn't cancel a later request to change, measure or test.
use super::{design_clause, estimate_request, has, words};

#[derive(Default)]
pub(in crate::whisperbuddy::providers) struct Objectives {
    pub change: bool,
    pub measure: bool,
    pub observations: bool,
    pub verify: bool,
    pub compare: bool,
}

impl Objectives {
    pub fn tests_only(&self) -> bool { self.verify && !self.change && !self.measure }

    pub fn measurement_only(&self) -> bool { self.measure && !self.change }

    pub fn parse(question: &str) -> Self {
        let mut goals = Self::default();
        // A prediction qualifier belongs to its own clause. Keep an initial
        // "what would you see today" from masking a subsequent design request.
        let folded = question.to_lowercase();
        let clauses = folded
            .split(['.', '?', '!', ';', ':', ',', '\n', '¡'])
            .flat_map(|s| s.split('¿').enumerate())
            .flat_map(|(mark, s)| {
                s.split(" but ")
                    .flat_map(|c| c.split(" pero "))
                    .flat_map(|s| s.split(" and ").flat_map(|c| c.split(" y ")).enumerate())
                    .map(move |(i, part)| (mark > 0, i, part))
            });
        let mut carry_request = false;
        let mut preserve_target = false;
        let mut observed_value = false;
        let mut observed_metric = false;
        let mut describing = false;
        for (interrogative, part, clause) in clauses {
            let q = format!(" {} ", words(clause));
            // An excluded deliverable is not a request. Scope the exclusion
            // to this clause, so an independent positive request still wins.
            // Keep constraints such as "without changing X, add Y" intact.
            let excluded = [" without implementing ", " without proposing ", " without writing ",
                " sin implementar ", " sin proponer ", " sin escribir "]
                .iter().filter_map(|s| q.find(s)).min();
            let q = excluded.map_or(q.as_str(), |i| &q[..=i]);
            let mut tokens: Vec<_> = q.split_whitespace().collect();
            if tokens.is_empty() {
                continue;
            }
            // "Only" qualifies the requested artifact, not a second
            // instruction. Keep the original question for measurements.
            if let ["only" | "just" | "solo" | "solamente", verb, rest @ ..] = tokens.as_slice() {
                if matches!(*verb, "write" | "add" | "escribe" | "prepara" | "give" | "dame")
                    && rest.iter().any(|w| test_noun(w))
                {
                    tokens.remove(0);
                }
            }
            goals.compare |= has(
                &q,
                &[
                    " compar",
                    " contrast",
                    " contract",
                    " agreement",
                    " approved ",
                    " policy ",
                    " acuerdo",
                    " contrat",
                    " aprobad",
                    " politica",
                    " segun ",
                    " according to ",
                ],
            );

            // A modal can ask for today's output, even in the second person.
            let predict = has(
                &q,
                &[
                    " today ",
                    " now ",
                    " current",
                    " existing ",
                    " unchanged ",
                    " hoy ",
                    " actual",
                ],
            ) && has(
                &q,
                &[
                    " would you log ",
                    " would you return ",
                    " would you print ",
                    " would you see ",
                    " would you get ",
                    " what would you measure ",
                    " what would you compute ",
                    " what would you calculate ",
                    " what would you test ",
                    " devolverias ",
                    " registrarias ",
                ],
            );
            // In a question, "cambia" can describe a side effect.
            // Preserve imperatives in subsequent independent clauses.
            let asks_effect = interrogative && part == 0
                && matches!(tokens[0], "cambia" | "evita" | "impide" | "previene" | "incorpora" | "integra" | "rectifica" | "implementa");
            let design =
                !predict && !asks_effect && solution_subject(&tokens).unwrap_or_else(|| design_clause(q));
            let mut action = Self::default();
            // A constraint on a named implementation can precede an
            // instruction to include another component in the calculation.
            if preserve_target && !interrogative && !predict {
                if let ["include" | "incluye" | "apply" | "aplica" | "incorpora" | "incorporate" | "integra" | "integrate", rest @ ..] = tokens.as_slice() {
                    action.change = !rest.is_empty() && !artifact_request(rest)
                        && !rest.iter().any(|w| matches!(*w, "outputs" | "results" | "inputs"
                            | "salidas" | "resultados" | "entradas" | "sources" | "fuentes"));
                }
            }
            preserve_target = matches!(tokens.as_slice(),
                ["keep" | "preserve" | "conserva" | "manten", target]
                    if !test_noun(target) && !matches!(*target, "it" | "this" | "eso"));
            // Applying a policy to examples can be a comparison. An explicit
            // implementation constraint makes the requested edit actionable.
            action.change |= !predict && (super::constraints::implement_rule(&tokens, &folded)
                || requested_behavior(&tokens));
            // A leading constraint names the helper to leave untouched.
            // Treat the following verb as an imperative. Asking to include
            // tests, examples or documentation alone is not an edit.
            if !predict {
                if let ["sin", "tocar" | "modificar" | "cambiar", _, verb, rest @ ..]
                    | ["without", "changing" | "modifying" | "editing", _, verb, rest @ ..] =
                    tokens.as_slice()
                {
                    action.command(verb, rest);
                    let object = rest.split(|w| matches!(*w, "and" | "y" | "then" | "luego"))
                        .next().unwrap_or_default();
                    action.change |= matches!(*verb, "suma" | "resta" | "add" | "subtract" | "include" | "incluye")
                        && !object.is_empty()
                        && !object.iter().any(|w| test_noun(w) || matches!(*w,
                            "example" | "examples" | "ejemplo" | "ejemplos" | "documentation"
                            | "documentacion" | "explanation" | "explicacion" | "citations" | "citas"));
                }
            }
            // A requested replacement can be another item in a comma-separated
            // list. Keep the qualifier local to its noun phrase.
            if !predict && matches!(tokens[0], "the" | "el" | "la") {
                let phrase = &tokens[1..tokens.len().min(5)];
                let revised = phrase.iter().any(|w| matches!(*w,
                    "corrected" | "revised" | "corregido" | "corregida" | "revisada" | "revisado"))
                    || (phrase.contains(&"general") && phrase.iter().any(|w|
                        matches!(*w, "correct" | "correcto" | "correcta")));
                action.change |= revised && phrase.iter().any(|w| matches!(*w,
                    "predicate" | "formula" | "algorithm" | "implementation" | "condition"
                    | "predicado" | "algoritmo" | "implementacion" | "condicion"));
            }
            // Share the verb in "give a fix and a regression test", but never
            // carry it into a separate sentence or an independent question.
            if part > 0 && carry_request && matches!(tokens[0], "a" | "an" | "un" | "una") {
                action.deliverable(&tokens);
            }
            carry_request = false;
            for (i, &token) in tokens.iter().enumerate() {
                // A short syntactic window covers adjectives between a noun and
                // its modal, without pairing unrelated words across the turn.
                let tail = &tokens[i + 1..tokens.len().min(i + 10)];
                if matches!(
                    &tokens[..i],
                    [] | [
                        ..,
                        "then" | "luego" | "please" | "favor" | "tambien" | "ahora"
                    ] | [.., "can" | "could" | "would", "you"]
                ) {
                    // A leading function call such as replace(x) is evidence,
                    // even when its name is also an imperative.
                    let call = i == 0
                        && clause
                            .trim_start()
                            .strip_prefix(token)
                            .is_some_and(|s| s.starts_with(['(', '[', '.']));
                    if !call && !(asks_effect && i == 0) {
                        // A descriptive first object can share a verb with
                        // an indefinite request ("list risks and a remedy").
                        carry_request |= action.command(token, tail)
                            || (!tail.is_empty() && matches!(token,
                                "specify" | "especifica" | "detalla" | "list" | "enumera"));
                    }
                }
                if !predict {
                    // A call such as test(42) is an input, not an imperative.
                    let imperative = (i == 0
                        && clause.trim_start().strip_prefix(token).is_some_and(|rest| {
                            rest.starts_with(char::is_whitespace)
                                || (part > 0 && rest.is_empty() && goals.needs_proposal())
                        }))
                        || matches!(&tokens[..i], [.., "then" | "luego" | "please" | "favor"]);
                    action.method(&tokens[i..], imperative);
                }
            }
            // A request can coordinate two objects of one verb, e.g.
            // "describe the output and a method using logs". Only connect
            // the second object to that verb within the same sentence.
            let metric = metric_subject(&tokens);
            let describe = matches!(
                tokens[0],
                "describe" | "outline" | "explain" | "give" | "provide" | "explica"
                    | "detalla" | "dame" | "da"
            );
            let object: &[&str] = if describe {
                &tokens[1..]
            } else if part > 0 && describing {
                &tokens[..]
            } else {
                &[]
            };
            describing = describe;
            // A proposed repeatable calculation of a previously named
            // observation is a measurement plan, not an edit to the program.
            if observed_metric && matches!(tokens.as_slice(),
                ["design" | "propose" | "outline", "a", "repeatable" | "reproducible", "calculation", ..]
                | ["disena" | "propon", "un", "calculo", "repetible" | "reproducible", ..]) {
                action.measure = true;
                action.change = false;
            }
            let observations = observation_source(&tokens);
            // The current implementation and a method for obtaining real
            // observations may be requested together. The word “current”
            // qualifies the first object, not the entire comparison.
            if matches!(tokens[0], "compare" | "contrast" | "distinguish" | "compara"
                | "contrasta" | "distingue" | "diferencia" | "separa")
                && tokens.windows(3).any(|w| matches!(w,
                    ["method" | "procedure" | "plan", "to", "measure" | "estimate"]
                    | ["method" | "procedure" | "plan", "for", "measuring" | "estimating"]
                    | ["metodo" | "procedimiento" | "plan", "para", "medir" | "estimar"]))
                && has(&q, &[" real ", " reales ", " observed ", " empirical ", " actual value ",
                    " observado ", " observada ", " empiric"])
            {
                action.measure = true;
                goals.observations = true;
            }
            let explicit_measurement = observations
                && object.iter().any(|w| matches!(*w, "measurement" | "medicion"));
            let procedure = (metric || observed_metric || explicit_measurement) && new_procedure(object);
            // Requests for an empirical procedure may use a project-specific
            // metric name. Require a prospective verb as well as a method.
            if !predict && (metric || observed_value || observed_metric || explicit_measurement)
                && matches!(tokens[0], "specify" | "provide" | "design" | "give" | "describe"
                    | "define" | "especifica" | "disena" | "propone" | "indica" | "da")
                && (matches!(tokens.as_slice(),
                        ["specify" | "provide" | "give" | "design", "a" | "the", "measurement", ..]
                        | ["especifica" | "disena" | "da", "una" | "la", "medicion", ..])
                    || tokens.windows(2).any(|p| matches!(p,
                    ["repeatable" | "reproducible", "procedure" | "method" | "measurement"]
                    | ["measurement", "procedure" | "method"]
                    | ["procedimiento" | "metodo", "reproducible" | "repetible"])))
            {
                action.measure = true;
                goals.observations = true;
            }
            // An explicit request for a repeatable procedure can refer
            // to a measured quantity named in the preceding sentence.
            let repeatable = procedure && object.iter().any(|w| {
                matches!(*w, "reproducible" | "repeatable" | "repetible")
            });
            goals.observations |= observations || metric || observed_metric || procedure ||
                has(&q, &[" real ", " reales ", " actual ", " observed ", " realmente ",
                    " effect ", " efecto ", " impacto ", " impact ", " would save ",
                    " cuanto gan", " historial ", " empirical ", " empiric"]);
            action.measure |= !predict && (repeatable || metric_plan(
                &tokens, observed_value, metric || observed_metric, procedure, observations,
            ));
            observed_metric |= (metric || tokens.iter().any(|w| matches!(
                *w, "seconds" | "minutes" | "hours" | "segundos" | "minutos" | "horas"
            ))) && has(
                &q,
                &[" actual ", " observed ", " real ", " reales ", " realmente ", " observado ", " observada "],
            );
            // A later "how would you calculate it from ..." can refer back
            // to a real observation without repeating its name or units.
            observed_value |= has(&q, &[" can ", " know ", " tell "])
                && has(&q, &[" actual ", " observed "])
                || has(&q, &[" sabemos ", " podemos ", " conoce "])
                    && has(&q, &[" real ", " reales ", " observado ", " observada "]);
            // A proposed change and its verification may share a clause.
            if !predict && tokens.windows(2).any(|s|matches!(s,
                ["proponiendo"|"implementando"|"proposing"|"implementing","un"|"una"|"a"|"an"] |
                ["to","implement"|"fix"|"correct"|"enforce"] |
                ["para","implementar"|"corregir"|"arreglar"] |
                ["overlap"|"membership"|"equality"|"boundary","test"])) &&
                !matches!(tokens.first(),Some(&("test"|"verify"|"comprueba"|"verifica"))) {
                action.change = true;
            }
            action.measure |= design && !action.verify && !action.change && estimate_request(clause);
            // In "how would you test this change?" the change is the object
            // of the test. A separate request to edit it still gets its turn.
            if !predict && !action.measure && !action.verify {
                for (i, &token) in tokens.iter().enumerate() {
                    if matches!(token, "which" | "what" | "how" | "que" | "cual" | "como") {
                        let tail = &tokens[i + 1..tokens.len().min(i + 10)];
                        // "Las pruebas que pondrías" names the tests first.
                        action.verify |= i > 0 && token == "que" && test_noun(tokens[i - 1])
                            && tail.iter().take(3).any(|w| you_would(w));
                        action.interrogative(token, tail);
                    }
                }
            }
            // A coordinated "what would you do with …?" may ask how
            // to count exceptional inputs within the measurement. It does
            // not by itself request an edit. Explicit changes still win.
            let continuation = part > 0 && goals.measure && matches!(tokens.as_slice(),
                ["que", "harias" | "hariamos", "con", ..]
                | ["what", "would", "you" | "we", "do", "with", ..]);
            goals.measure |= action.measure;
            goals.verify |= action.verify;
            goals.change |= action.change || (design && !action.measure && !action.verify && !continuation);
        }
        goals
    }

    fn method(&mut self, phrase: &[&str], imperative: bool) {
        let verb = match phrase {
            ["can" | "could" | "would" | "should", "we" | "you" | "i", verb, ..]
            | ["how", "we" | "you" | "i", "can" | "could" | "would" | "should" | "d", verb, ..]
            | ["how", "to", verb, ..] => *verb,
            ["como", rest @ ..] => rest
                .iter()
                .copied()
                .find(|w| {
                    !matches!(
                        *w,
                        "lo" | "la"
                            | "se"
                            | "podemos"
                            | "podriamos"
                            | "podrias"
                            | "puede"
                            | "puedo"
                            | "podria"
                            | "debe"
                            | "deberia"
                            | "deberias"
                            | "deberiamos"
                    )
                })
                .unwrap_or_default(),
            [verb, ..] if verb.ends_with("rias") || verb.ends_with("riamos") => *verb,
            // Present-tense descriptions like "cómo se mide" are reads.
            ["mide", ..] if imperative => "medir",
            ["valida", rest @ ..] if imperative && rest.iter().take(4).any(|w| matches!(*w,
                "comportamiento" | "resultado" | "resultados" | "salida" | "salidas" | "caso" | "casos")) => "probar",
            ["prueba" | "comprueba" | "verifica", ..] if imperative => "probar",
            ["test", "case" | "suite" | "results" | "coverage" | "passes" | "fails", ..] => return,
            [verb, ..] if imperative => *verb,
            _ => return,
        };
        // An infinitive requests an edit. Present-tense descriptions such
        // as "cómo cambia" and "how it changes" describe existing behavior.
        if matches!(phrase, ["como", ..] | ["how", "to", ..]) {
            self.change |= matches!(
                verb,
                "adaptar" | "cambiar" | "modificar" | "ajustar" | "sustituir"
                    | "reemplazar" | "reescribir" | "corregir" | "arreglar"
                    | "adapt" | "change" | "modify" | "adjust" | "replace" | "rewrite"
                    | "enforce" | "implement" | "implementar" | "garantizar"
            );
        }
        if matches!(verb, "design" | "disenar" | "disenarias" | "disenariamos") {
            if let Some(i) = phrase.iter().position(|&w| w == verb) {
                self.measure |= measurement_object(&phrase[i + 1..], true);
            }
        }
        self.measure |= matches!(
            verb,
            "measure"
                | "track"
                | "instrument"
                | "estimate"
                | "quantify"
                | "medir"
                | "medirlo"
                | "medirla"
                | "medirlos"
                | "medirlas"
                | "cuantificarlo"
                | "cuantificarla"
                | "estimarlo"
                | "estimarla"
                | "medirias"
                | "mediriamos"
                | "registrarias"
                | "instrumentarias"
                | "cuantificarias"
                | "estimarias"
        ) || matches!(phrase, ["should", "we", "log", ..]);
        self.verify |= matches!(
            verb,
            "test"
                | "verify"
                | "probar"
                | "probarlo"
                | "probarla"
                | "probarias"
                | "comprobar"
                | "comprobarlo"
                | "comprobarla"
                | "comprobarias"
                | "verificar"
                | "verificarlo"
                | "verificarla"
                | "verificarias"
        );
    }

    fn deliverable(&mut self, tail: &[&str]) {
        if measurement_object(tail, false) {
            self.measure = true;
            return;
        }
        // "Write a regression test for the patch" requests just a test.
        for (i, word) in tail.iter().enumerate() {
            if test_noun(word) {
                self.verify = true;
                break;
            }
            if design_noun(word) || revision(tail, i) || construction(tail, i) {
                self.change = true;
                let rest = &tail[i + 1..];
                self.verify |= rest
                    .iter()
                    .position(|w| {
                        matches!(*w, "with" | "plus" | "including" | "con" | "incluyendo")
                    })
                    .is_some_and(|j| rest[j + 1..].iter().any(|w| test_noun(w)));
                break;
            }
        }
    }

    fn command(&mut self, verb: &str, tail: &[&str]) -> bool {
        // An imperative can express a required outcome without prescribing
        // an implementation. This remains an edit if a test is also requested.
        if (verb == "haz" && matches!(tail, ["que", ..]) &&
            tail.iter().any(|w| matches!(*w, "respete" | "cumpla" | "aplique" | "acepte" | "admita" | "preserve")))
            || (verb == "make" && matches!(tail, ["it" | "this", "comply" | "follow" | "respect" | "obey" | "preserve", ..]))
        {
            self.change = true;
            return true;
        }
        // A requested invariant is an edit even when the user leaves the
        // method open. Keep advice about the tests themselves separate.
        let artifact = artifact_request(tail);
        if matches!(verb, "list" | "enumera" | "lista") && tail.iter().take(4).any(|s| test_noun(s)) {
            self.verify = true;
            return true;
        }
        let operation = matches!(verb, "haz" | "realiza" | "perform" | "make" | "read" | "lee")
            && super::Constraints::parse(&tail.join(" ")).immutable;
        let include = matches!(verb, "incorpora" | "integra" | "incorporate" | "integrate" | "rectifica" | "implementa")
            && !tail.is_empty();
        if !artifact && (operation || include) {
            self.change = true;
            return true;
        }
        if matches!(verb, "avoid" | "prevent" | "evita" | "impide" | "previene")
            && !artifact
            && tail.iter().take(5).any(|w| matches!(*w, "mutation" | "mutations"
                | "mutating" | "mutar" | "mutarlo" | "mutarla" | "mutarlos" | "mutarlas" | "mutacion" | "cambio" | "modificar"
                | "perder" | "duplicar" | "omitir" | "descartar" | "perdida"
                | "losing" | "dropping" | "duplicating" | "skipping" | "loss"
                | "effects" | "efecto" | "efectos" | "modifying" | "changing"))
        {
            self.change = true;
            return true;
        }
        // "Remove" alone can name what the code does to its data. With the
        // defect as its object it asks for an edit.
        if matches!(verb, "remove" | "eliminate" | "quita" | "quitale" | "elimina" | "suprime")
            && !artifact
            && tail.iter().take(4).any(|w| matches!(*w, "effect" | "effects" | "efecto" | "efectos"
                | "mutation" | "mutations" | "mutacion" | "mutaciones" | "bug" | "bugs" | "fallo" | "error"))
        {
            self.change = true;
            return true;
        }
        if matches!(verb, "return" | "devuelve" | "devuelveme")
            && tail.iter().any(|w| matches!(*w, "safely" | "without" | "sin" | "intact" | "intacta"))
        {
            self.change = true;
            return true;
        }
        // A request to formulate a new proposal is distinct from a
        // request to explain the team's existing proposal.
        if matches!(verb, "haz" | "formula" | "prepara" | "redacta" | "elabora")
            && matches!(tail, ["una", "propuesta", ..])
        {
            self.change = true;
            return true;
        }
        if matches!(
            verb,
            "design" | "propose" | "plan" | "disena" | "propon" | "planifica"
        ) && measurement_object(tail, true)
        {
            self.measure = true;
            return true;
        }
        self.change |= crate::whisperbuddy::memory::edit_command(verb)
            || matches!(verb, "adapta" | "adaptalo" | "adaptala" | "soluciona" | "solucionalo" | "solucionala");
        // “Complete” is also an adjective and an identifier. Require a
        // concrete implementation target in an imperative clause.
        self.change |= matches!(verb, "completa" | "complete")
            && matches!(tail, ["la" | "el" | "the" | "this" | "esta" | "este",
                "logica" | "condicion" | "formula" | "funcion" | "implementacion" |
                "algoritmo" | "predicado" | "logic" | "condition" | "formulae" |
                "function" | "implementation" | "algorithm" | "predicate", ..]);
        // A prospective constraint is a deliverable even when the next
        // clause requests tests. Avoid bare "require(...)" calls.
        if (matches!(verb,"require"|"exige") && !tail.is_empty())
           || (matches!(verb,"specify"|"define"|"especifica") &&
               tail.iter().any(|w|matches!(*w,"check"|"predicate"|"condition"|"validation"|"condicion"|"validacion"))) {
            self.change = true;
        }
        self.change |= matches!(verb, "change" | "cambia")
            && !matches!(
                tail,
                [] | [
                    "in" | "of" | "log" | "request" | "history" | "en" | "si",
                    ..
                ]
            );
        // A bare plural can request a test plan. Existing and named
        // tests are evidence, and must stay on the explanation path.
        if matches!(verb, "describe" | "outline" | "sketch" | "esboza" | "detalla")
            && matches!(tail, ["tests" | "assertions" | "pruebas" | "aserciones", ..]
                | ["regression" | "boundary" | "unit" | "integration", "tests", ..])
            && !tail.iter().any(|w| matches!(*w, "existing" | "current" | "covering" | "actuales" | "existentes" | "cubren"))
        {
            self.verify = true;
            return true;
        }
        // A request to outline a possible solution differs from asking for
        // a description of a specific implementation that already exists.
        if matches!(
            verb,
            "describe"
                | "explain"
                | "explica"
                | "show"
                | "muestra"
                | "outline"
                | "sketch"
                | "esboza"
                | "detalla"
                | "derive"
                | "deriva"
                | "deduce"
        ) && matches!(
            tail.first(),
            Some(&("a" | "an" | "un" | "una" | "the" | "la" | "el"))
        ) {
            let indefinite = matches!(tail[0], "a" | "an" | "un" | "una");
            let prospective = !tail.iter().any(|w| {
                matches!(
                    *w,
                    "current"
                        | "existing"
                        | "actual"
                        | "vigente"
                        | "existente"
                        | "previous"
                        | "anterior"
                        | "implemented"
                        | "applied"
                        | "aplicado"
                        | "implementado"
                        | "aplicada"
                        | "implementada"
                        | "shipped"
                        | "merged"
                        | "introducido"
                        | "introducida"
                        | "last"
                        | "ultimo"
                        | "ultima"
                )
            });
            for (i, word) in tail.iter().take(7).enumerate() {
                if matches!(
                    *word,
                    "current"
                        | "existing"
                        | "previous"
                        | "deployed"
                        | "old"
                        | "present"
                        | "actual"
                        | "vigente"
                        | "anterior"
                        | "existente"
                        | "desplegado"
                        | "desplegada"
                        | "of"
                        | "de"
                        | "del"
                        | "from"
                ) || test_noun(word)
                {
                    break;
                }
                let artifact = matches!(
                    *word,
                    "implementation"
                        | "algorithm"
                        | "approach"
                        | "strategy"
                        | "estrategia"
                        | "solution"
                        | "replacement"
                        | "implementacion"
                        | "algoritmo"
                        | "solucion"
                        | "enfoque"
                        | "sustitucion"
                        | "fix"
                        | "modification"
                        | "patch"
                        | "change"
                        | "cambio"
                        | "correction"
                        | "correccion"
                        | "ajuste"
                );
                let proposed = matches!(*word, "compliant" | "corrected" | "corregido" | "corregida")
                    && indefinite && tail.get(i + 1).is_some();
                if proposed || artifact || construction(tail, i) || revision(tail, i) {
                    let general = tail[..i]
                        .iter().chain(tail.get(i + 1))
                        .any(|w| matches!(*w, "general" | "minimal" | "minimo" | "minima"));
                    if prospective && proposed { self.change = true; }
                    if prospective && (indefinite || general || !artifact) {
                        self.deliverable(tail);
                        return true;
                    }
                    break;
                }
            }
        }
        if matches!(
            verb,
            "give"
                | "provide"
                | "write"
                | "design"
                | "disena"
                | "propose"
                | "propon"
                | "put"
                | "add"
                | "include"
                | "dame"
                | "da"
                | "escribe"
                | "incluye"
                | "anade"
                | "plantea"
        ) {
            self.deliverable(tail);
            return true;
        }
        false
    }

    fn interrogative(&mut self, question: &str, tail: &[&str]) {
        // A Spanish conditional can encode the modal in the verb itself.
        // The object is a proposed test, not a change to the tested function.
        let test_subject = tail.first().is_some_and(|s| test_noun(s))
            || matches!(tail, ["caso" | "casos", "de", "prueba", ..]);
        if matches!(question, "que" | "cuales") && test_subject
            && tail.iter().skip(1).take(6).any(|s| you_would(s))
        {
            self.verify = true;
        }
        // A prospective method with a complexity constraint requests an
        // algorithm. Do not treat questions about today's complexity as edits.
        let prospective = matches!((question, tail),
            ("como", ["obtendrias" | "resolverias" | "buscarias" | "hallarias" | "calcularias" | "encontrarias", ..])
            | ("how", ["would" | "could", "you" | "we", "derive" | "find" | "solve" | "obtain" | "compute", ..])
        );
        if prospective && tail.windows(2).any(|p| matches!(p,
            ["tiempo" | "espacio" | "memoria", "constante" | "lineal" | "logaritmico"]
            | ["constant" | "linear" | "logarithmic", "time" | "memory" | "space"]
            | ["una", "pasada"] | ["one", "pass"] | ["o", "1" | "n"]
        )) {
            self.change = true;
        }
        let Some(idx) = tail.iter().position(|w| {
            matches!(
                *w,
                "would" | "could" | "should" | "must" | "can" | "podria" | "deberia" | "debe"
            )
        }) else {
            return;
        };
        let subject = &tail[..idx];
        let predicate = &tail[idx + 1..];
        // A modal can introduce a proposed solution ("which rewrite would
        // preserve order?") or predict an existing actor's choice ("which
        // rewrite would the current optimizer use?").
        let existing_choice = matches!(predicate,
            ["the" | "our" | "this" | "that", ..] if predicate.iter().any(|w|
                matches!(*w, "use" | "select" | "apply" | "choose" | "pick" | "produce")));
        if !existing_choice
            && !subject
                .iter()
                .any(|w| matches!(*w, "current" | "existing" | "actual" | "approved"))
            && !matches!(
                predicate,
                [] | [
                    "return" | "output" | "print" | "show" | "devolver" | "mostrar",
                    ..
                ]
            )
        {
            self.change |= subject.iter().any(|w| design_subject(w));
            self.verify |= subject.iter().any(|w| test_noun(w));
        }
        if subject.is_empty() {
            // A requested behavior is a design constraint. Leave predictions
            // and requests for a particular return value on the trace route.
            self.change |= match (question, tail[idx], predicate) {
                ("how", "should" | "must", ["it", verb, ..]) => matches!(
                    *verb,
                    "handle"
                        | "represent"
                        | "encode"
                        | "store"
                        | "process"
                        | "support"
                        | "combine"
                        | "preserve"
                        | "resolve"
                        | "treat"
                        | "avoid"
                        | "prevent"
                ),
                ("como", "debe" | "deberia", [verb, ..]) => matches!(
                    *verb,
                    "manejar"
                        | "representar"
                        | "codificar"
                        | "guardar"
                        | "procesar"
                        | "admitir"
                        | "combinar"
                        | "conservar"
                        | "resolver"
                        | "tratar"
                        | "evitar"
                ),
                _ => false,
            };
            self.change |= matches!(predicate, ["change" | "cambiar", ..])
                || (matches!(question, "how" | "como") && predicate.contains(&"change"))
                || (predicate.iter().any(|w| design_noun(w)) && predicate.contains(&"do"));
        }
        self.verify |= predicate.iter().any(|w| test_noun(w))
            && predicate.iter().any(|w| {
                matches!(
                    *w,
                    "verify" | "assert" | "cover" | "verificar" | "comprobar" | "cubrir"
                )
            });
    }

    pub fn needs_proposal(&self) -> bool {
        self.change || self.measure || self.verify
    }
}

// A formula becomes a design request when the caller asks for a general
// construction subject to constraints. A concrete evaluation remains a trace.
fn construction(words: &[&str], i: usize) -> bool {
    // Rules can be existing policy. Require both a new artifact and
    // a general constraint before treating one as a construction.
    if matches!(words[i], "rule" | "regla")
        && (!matches!(words.first(), Some(&("a" | "an" | "un" | "una")))
            || words.iter().any(|w| matches!(
                *w,
                "approved" | "current" | "existing" | "previous" | "vigente"
                    | "aprobada" | "actual" | "existente" | "anterior"
            )))
    {
        return false;
    }
    if !matches!(
        words[i],
        "rule"
            | "regla"
            | "formula"
            | "expression"
            | "expresion"
            | "calculation"
            | "calculo"
            | "transformation"
            | "transformacion"
            | "mapping"
            | "mapeo"
    ) {
        return false;
    }
    words[..i]
        .iter()
        .any(|w| matches!(*w, "general" | "minimal" | "minimo" | "minima"))
        || words[i + 1..]
            .iter()
            .any(|w| matches!(*w, "general" | "satisfying" | "ensuring" | "garantizando"))
        || words[i + 1..].windows(2).any(|p| {
            matches!(
                p,
                ["for", "all" | "any" | "every"]
                    | ["para", "todo" | "toda" | "todos" | "todas" | "cualquier"]
                    | ["que", "cumpla" | "garantice" | "permita"]
                    | ["that", "satisfies" | "ensures"]
            )
        })
}

// Asking for an existing formula or an arithmetic result is a read. A
// revision qualifier can precede the noun in English or follow it in Spanish.
fn revision(words: &[&str], i: usize) -> bool {
    matches!(
        words[i],
        "formula" | "calculation" | "calculo" | "rule" | "regla" | "expression" | "expresion"
    ) && (i > 0
        && matches!(
            words[i - 1],
            "corrected" | "revised" | "improved" | "alternative" | "new" | "nueva" | "nuevo"
        )
        || matches!(
            words.get(i + 1),
            Some(
                &("corregido"
                    | "corregida"
                    | "revisada"
                    | "revisado"
                    | "alternativo"
                    | "alternativa")
            )
        ))
}

// Recognize the requested artifact, not a metric mentioned as the target
// of a patch ("a change to the measurement service").
fn measurement_object(mut words: &[&str], design: bool) -> bool {
    while let [
        "a" | "an" | "the" | "un" | "una" | "el" | "la" | "agreed" | "approved" | "new",
        rest @ ..,
    ] = words
    {
        words = rest;
    }
    match words {
        ["measurement", "plan" | "method" | "procedure", ..]
        | ["plan" | "metodo" | "procedimiento", "de", "medicion", ..] => true,
        // "Give the measurements" may just ask for existing values.
        ["medicion" | "mediciones", ..]
        | ["measurement" | "measurements"]
        | ["measurement" | "measurements", "of" | "for" | "from" | "using" | "with", ..] => design,
        ["calculo" | "calculation", "de" | "del" | "of", tail @ ..] => design
            && tail.iter().take(3).any(|w| {
                matches!(*w, "metric" | "indicator" | "metrica" | "indicador" | "kpi")
            }),
        _ => false,
    }
}

fn metric_subject(tokens: &[&str]) -> bool {
    tokens.iter().any(|&word| {
        matches!(
            if word == "indicadores" {
                "indicador"
            } else {
                word.strip_suffix('s').unwrap_or(word)
            },
            "metric"
                | "indicator"
                | "indicador"
                | "metrica"
                | "kpi"
                | "tasa"
                | "rate"
                | "ratio"
                | "proporcion"
                | "porcentaje"
                | "percentage"
                | "promedio"
                | "average"
                | "media"
                | "mean"
                | "mediana"
                | "median"
                | "percentil"
                | "percentile"
                | "frecuencia"
                | "frequency"
                | "latencia"
                | "latency"
                | "rendimiento"
                | "throughput"
                | "duracion"
                | "duration"
                | "velocidad"
                | "speed"
                | "precision"
                | "accuracy"
                | "fiabilidad"
                | "reliability"
        )
    })
}

fn new_procedure(words: &[&str]) -> bool {
    let ["a" | "an" | "un" | "una", tail @ ..] = words else {
        return false;
    };
    let tail = match tail {
        ["reproducible" | "repeatable" | "general" | "practical" | "repetible", rest @ ..] => rest,
        _ => tail,
    };
    match tail {
        ["procedure" | "method" | "measurement" | "medicion", ..] => true,
        ["procedimiento" | "metodo", qualifier, ..] => {
            !matches!(*qualifier, "vigente" | "actual" | "existente" | "aprobado")
        }
        _ => false,
    }
}

// A metric name by itself often belongs to an ordinary code trace. Require
// a request for a procedure or for the observations needed to obtain it.
fn observation_source(tokens: &[&str]) -> bool {
    tokens.iter().enumerate().any(|(i, word)| {
        matches!(
            *word,
            "observations"
                | "logs"
                | "records"
                | "registros"
                | "eventos"
                | "events"
                | "measurements"
                | "samples"
                | "readings"
                | "observaciones"
                | "mediciones"
                | "muestras"
                | "lecturas"
        ) && tokens[..i]
            .iter()
            .any(|t| matches!(*t, "from" | "using" | "con" | "usando" | "de"))
    })
}

fn metric_plan(tokens: &[&str], observed_value: bool, metric: bool, procedure: bool, observations: bool) -> bool {
    // Let an explicit source of observations establish a measurement task
    // even when the requested quantity has a domain-specific name. A data
    // source alone must not trigger the route without a method request.
    if procedure && observations {
        return true;
    }
    // Spanish attaches object pronouns to the infinitive. Use the same
    // analysis to resolve the antecedent and to recognize the verb.
    fn infinitive(word: &str) -> Option<&str> {
        ["las", "los", "la", "lo"].iter()
            .find_map(|suffix| word.strip_suffix(suffix).filter(|v| v.ends_with('r')))
    }
    let refers_back = observed_value
        && tokens.windows(2).any(|p| {
            matches!(p,
                ["calculate" | "compute" | "derive" | "obtain", "it" | "that"]
                    | ["como", "lo" | "la"])
                || (p[0] == "como" && infinitive(p[1]).is_some())
        })
        && tokens.iter().any(|w| matches!(*w, "from" | "using" | "con" | "usando" | "desde"));
    if !observations && !refers_back && !metric {
        return false;
    }
    tokens.iter().enumerate().any(|(i, &verb)| {
        let verb = infinitive(verb).unwrap_or(verb);
        let stem = verb
            .strip_suffix("ias")
            .or_else(|| verb.strip_suffix("iamos"))
            .unwrap_or(verb);
        if !matches!(
            stem,
            "calculate" | "compute" | "derive" | "collect" | "record" | "gather" | "log"
                | "capture" | "obtain" | "aggregate" | "calcular" | "estimar" | "obtener" | "obtendr"
                | "registrar" | "recoger" | "recopilar" | "recolectar" | "capturar" | "agregar"
        ) {
            return false;
        }
        match &tokens[..i] {
            [.., "how" | "what", "to"]
            | [.., "how", "can" | "could" | "should" | "would", "we" | "you" | "i"]
            | [.., "how", "we" | "you" | "i", "can" | "could" | "should" | "would"]
            | [.., "what", "should" | "would", "we" | "you" | "i"]
            | [.., "como"]
            | [.., "como", "la" | "lo" | "las" | "los"]
            | [.., "como", "podemos" | "podriamos" | "deberiamos" | "puedo" | "podria"]
            | [.., "como", "se", "puede" | "debe" | "podria" | "deberia"] => true,
            [.., "que", data] | [.., "que", data, "hay" | "habria", "que"]
            | [.., "what" | "which", data, "to"]
            | [.., "what" | "which", data, "can" | "could" | "should" | "would", "we" | "you" | "i"] => matches!(
                *data,
                "datos" | "registros" | "eventos" | "campos" | "muestras" | "valores"
                    | "data" | "records" | "events" | "fields" | "samples" | "values"
            ),
            _ => false,
        }
    })
}

// In “qué diseño soportaría …” the design is the requested subject. In
// “qué valor devolvería el diseño …” it follows the verb and is just context.
// Leave modal predicates (podría/debería + infinitive) to interrogative().
fn solution_subject(tokens: &[&str]) -> Option<bool> {
    let start = tokens.iter().position(|w| matches!(*w, "que" | "cual"))? + 1;
    let tail = &tokens[start..tokens.len().min(start + 9)];
    let index = tail.iter().position(|word| {
        [
            "aria", "eria", "iria", "dria", "arias", "erias", "irias", "drias",
        ]
        .iter()
        .any(|ending| word.ends_with(ending))
    })?;
    let verb = tail[index];
    if matches!(verb, "podria" | "deberia") || !tail[..index].iter().any(|w| design_subject(w)) {
        return None;
    }
    let existing = tail[..index].iter().any(|word| {
        matches!(
            *word,
            "actual" | "vigente" | "existente" | "aprobada" | "aprobado" | "anterior"
        )
    });
    let today = tail
        .iter()
        .any(|w| matches!(*w, "hoy" | "ahora" | "actualmente"));
    let selection = matches!(
        verb,
        "elegiria" | "aplicaria" | "usaria" | "seleccionaria" | "haria"
    );
    Some(verb.ends_with('s') || !(existing || today || selection))
}

// "Which calculation would prevent overflow?" calls for a design.
// "Give the calculation for these inputs" only asks for the arithmetic.
fn design_subject(word: &str) -> bool {
    design_noun(word) || matches!(word, "formula" | "calculation" | "calculo")
}

fn design_noun(word: &str) -> bool {
    matches!(
        word,
        "implementation"
            | "algorithm"
            | "design"
            | "solution"
            | "patch"
            | "fix"
            | "change"
            | "approach"
            | "replacement"
            | "modification"
            | "rewrite"
            | "strategy"
            | "condition"
            | "guard"
            | "check"
            | "predicate"
            | "implementacion"
            | "algoritmo"
            | "arquitectura"
            | "enfoque"
            | "mecanismo"
            | "diseno"
            | "solucion"
            | "parche"
            | "correction"
            | "correccion"
            | "cambio"
            | "ajuste"
            | "condicion"
            | "validacion"
            | "estrategia"
            | "sustitucion"
            | "reemplazo"
            | "modificacion"
    )
}

// A desired behavior can request a change without naming the patch.
// Exclude questions about current behavior and requests to explain or test.
fn requested_behavior(tokens: &[&str]) -> bool {
    match tokens {
        // A formula qualified by a new domain is a requested solution.
        // An existing formula, or a request for its purpose, remains a read.
        ["que" | "cual", "formula" | "expresion", "sirve" | "funciona",
            "para" | "con" | "incluso", _, ..]
        | ["what" | "which", "formula" | "expression", "works",
            "for" | "with" | "even", _, ..] =>
            !tokens.iter().any(|w| matches!(*w, "today" | "current" | "currently" | "this" | "existing"
                | "hoy" | "actual" | "actualmente" | "este" | "esta" | "existente")),
        ["quiero" | "necesito" | "queremos" | "necesitamos", "que", tail @ ..] => {
            let action = match tail {
                ["se", rest @ ..] | ["el" | "la", _, rest @ ..] => rest,
                _ => tail,
            };
            matches!(action, ["respete" | "preserve" | "conserve" | "acepte" | "rechace" |
                "cumpla" | "aplique" | "descuente" | "mantenga" | "incluya" | "excluya", object @ ..]
                if !artifact_request(object))
        }
        ["i" | "we", "need" | "want", tail @ ..] => {
            let action = match tail {
                ["it" | "this" | "you", "to", rest @ ..] | ["the", _, "to", rest @ ..]
                | ["to", rest @ ..] => rest,
                _ => return false,
            };
            matches!(action, ["respect" | "preserve" | "keep" | "accept" | "reject" |
                "apply" | "follow" | "include" | "exclude", object @ ..] if !artifact_request(object))
        }
        _ => false,
    }
}

fn artifact_request(tail: &[&str]) -> bool {
    tail.iter().take(5).any(|w| test_noun(w) || matches!(*w,
            "ejemplo" | "ejemplos" | "examples" | "example" | "cita" | "citas" |
            "citation" | "citations" | "documentation" | "documentacion" |
            "informe" | "report" | "explanation" | "explicacion"))
}

// The person asked, in the Spanish conditional. Any verb can request tests:
// "qué pruebas pondrías", "pasarías" or "montarías".
fn you_would(word: &str) -> bool {
    ["arias", "erias", "irias", "drias", "riamos", "riais"].iter().any(|end| word.ends_with(end))
        && !matches!(word, "unitarias" | "varias" | "necesarias" | "diarias" | "binarias" | "primarias"
            | "secundarias" | "ordinarias" | "contrarias" | "arbitrarias" | "baterias" | "prioritarias")
}

fn test_noun(word: &str) -> bool {
    matches!(
        word,
        "test" | "tests" | "assertion" | "prueba" | "pruebas" | "asercion"
    )
}

#[cfg(test)]
mod tests {
    use super::Objectives;

    #[test]
    fn distinguishes_a_formula_for_a_new_constraint_from_reading_the_current_one() {
        for q in ["¿Qué fórmula sirve para cualquier tamaño de lote?",
                  "What expression works for negative coordinates?",
                  "¿Qué expresión funciona incluso con muestras vacías?"] {
            assert!(Objectives::parse(q).change, "{q}");
        }
        for q in ["¿Qué fórmula usa hoy el servicio?", "What expression works today?",
                  "What expression works for this function?", "¿Qué fórmula sirve para este caso?",
                  "¿Para qué sirve la fórmula actual?", "What does this formula return for zero?"] {
            assert!(!Objectives::parse(q).change, "{q}");
        }
    }

    #[test]
    fn applying_rules_to_examples_is_distinct_from_a_constrained_edit() {
        assert!(!Objectives::parse("Aplica la regla a estas entradas y compara con el borrador.").change);
        assert!(Objectives::parse("Sin tocar el auxiliar, aplica la regla al llamador.").change);
        assert!(Objectives::parse("Give the output, the corrected general formula and a test.").change);
    }

    #[test]
    fn measurement_methods_can_refer_to_an_earlier_observation() {
        for q in [
            "¿Sabemos la latencia observada? Explica cómo obtenerla con muestras.",
            "¿Se conoce el promedio real? Di cómo calcularlo desde las lecturas.",
            "What is the actual error rate? Specify the measurement if unknown.",
            "¿Sabemos el consumo real? Describe cómo estimarlo desde los contadores.",
        ] {
            assert!(Objectives::parse(q).measurement_only(), "{q}");
        }
        for q in [
            "Dado el lado de un cuadrado, explica cómo calcularlo.",
            "Explica cómo calcularlo desde las longitudes del rectángulo.",
            "Describe the measurement used by the current implementation.",
            "Explain how repair(2) behaves and test it.",
        ] {
            let goals = Objectives::parse(q);
            assert!(!goals.measure && !goals.change, "{q}");
        }
    }

    #[test]
    fn reproducible_method_needs_measurement_context() {
        assert!(Objectives::parse("Can we know actual use? Specify a repeatable procedure.").measure);
        assert!(!Objectives::parse("Describe a reproducible method to sort a list.").measure);
        for question in [
            "Describe the output and a repeatable measurement from event logs.",
            "Explica la salida y una medición reproducible con registros.",
        ] {
            assert!(Objectives::parse(question).measurement_only(), "{question}");
        }
    }

    #[test]
    fn constrained_rules_and_edits_are_distinct_from_reading_current_policy() {
        for request in [
            "Explain a general replacement for nested loops.",
            "Show an alternative implementation for offline use.",
            "Muestra una solución para los archivos duplicados.",
            "Explica una estrategia para fusionar archivos.",
            "Explain how to enforce uniqueness in this table.",
            "Describe a compliant implementation for offline use.",
            "Give a routing rule for every parcel size.",
            "Da una regla de redondeo para todos los importes.",
            "¿Cuánto devuelve? Detalla cómo adaptar el filtro a otras unidades.",
            "Explica cómo cambiar los límites del contador.",
            "Explain how to adjust the queue without losing entries.",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && !g.measure && !g.verify, "{request}");
        }
        for request in [
            "Explain the existing strategy for offline use.",
            "Show the existing patch for offline use.",
            "Muestra la solución anterior.",
            "Explica la implementación actual de los índices.",
            "Give the routing rule for every parcel size.",
            "Give an existing rule that ensures consistency.",
            "Dame una regla aprobada para todos los importes.",
            "Explica cómo cambia la tarifa al añadir otro paquete.",
            "¿Cómo se adapta el filtro hoy?",
        ] {
            assert!(!Objectives::parse(request).needs_proposal(), "{request}");
        }
    }

    #[test]
    fn measurement_calculations_depend_on_an_observed_metric() {
        for q in ["What was the observed failure rate? Design a repeatable calculation from logs.",
                  "¿Se sabe el porcentaje real? Propón un cálculo reproducible a partir de las muestras."] {
            let g=Objectives::parse(q);
            assert!(g.measure && !g.change, "{q}");
        }
        let mixed=Objectives::parse("What was the observed throughput? Fix the counter and design a reproducible calculation.");
        assert!(mixed.change && mixed.measure);
    }

    #[test]
    fn creating_a_proposal_is_distinct_from_reading_one() {
        for q in ["Elabora una propuesta para eliminar las repeticiones.",
                  "Haz una propuesta que conserve el orden de llegada."] {
            assert!(Objectives::parse(q).change, "{q}");
        }
        assert!(!Objectives::parse("¿Qué dice la propuesta de migración que se aprobó ayer?").change);
    }

    #[test]
    fn empirical_procedures_need_both_a_metric_and_an_observation_source() {
        for request in [
            "What is the actual success ratio? Give a repeatable method.",
            "¿Cuántas horas trabajamos realmente? Explica cómo obtendrías el total.",
            "Can the report show the actual median delay? Outline the output and a repeatable method using delivery logs.",
            "¿Se sabe la tasa real? Explica el valor y un procedimiento con muestras.",
            "Describe a method for estimating average revenue from actual sales records.",
        ] {
            let g = Objectives::parse(request);
            assert!(g.measure && !g.change && !g.verify, "{request}");
        }
        for request in [
            "Describe a method using logs to restore the queue.",
            "Describe a repeatable method using logs to restore the queue.",
            "What is the actual median delay? Describe the current method using logs.",
            "¿Se sabe la tasa real? Describe un método existente con registros.",
            "What is the actual median delay? Describe a method for sorting messages.",
            "What is the actual rate? Describe the result. A procedure using logs exists.",
        ] {
            assert!(!Objectives::parse(request).needs_proposal(), "{request}");
        }
    }

    #[test]
    fn design_artifacts_with_constraints_differ_from_historical_changes() {
        for q in [
            "Describe a change that keeps the cache bounded.",
            "Describe la corrección mínima para el contador.",
            "Derive a formula for any non-empty list.",
            "Da el mapeo de identificadores para cualquier tabla.",
            "Deduce una fórmula que garantice el límite.",
            "Outline the general fix for quoted delimiters.",
        ] {
            assert!(Objectives::parse(q).change, "{q}");
        }
        for q in [
            "Describe the change from the previous release.",
            "Describe un cambio aplicado ayer.",
            "Give the calculation for two calls.",
            "Describe la transformación actual de fechas.",
            "Derive the result of scale(7).",
        ] {
            assert!(!Objectives::parse(q).needs_proposal(), "{q}");
        }
    }

    #[test]
    fn distinguishes_a_possible_design_from_documentation_of_existing_code() {
        for q in [
            "Describe a constant space approach for removing blanks.",
            "Could you sketch an alternative implementation and a test?",
            "Esboza una solución que preserve la estabilidad.",
            "Detalla un algoritmo iterativo para esta operación.",
        ] {
            assert!(Objectives::parse(q).change, "{q}");
        }
        for q in [
            "Describe the implementation of this routine.",
            "Describe an existing solution in this library.",
            "Outline a test of the replacement.",
            "Describe a failure of this algorithm.",
            "Describe una solución existente.",
            "Detalla un caso de la implementación actual.",
        ] {
            assert!(!Objectives::parse(q).change, "{q}");
        }
    }

    #[test]
    fn requests_for_an_outcome_are_distinct_from_test_artifacts() {
        for q in ["Implementa la exclusión y comprueba la salida.",
                  "Rectifica el límite y valida el comportamiento.",
                  "Quiero que preserve el archivo. Prueba los dos casos.",
                  "Necesito que se aplique el contrato y verifica ambos extremos.",
                  "We need it to accept empty input. Verify the examples."] {
            let goal = Objectives::parse(q);
            assert!(goal.change && goal.verify, "{q}");
        }
        for q in ["¿Implementa el módulo el contrato? Comprueba la salida.",
                  "Quiero que expliques cómo se aplica el límite. Comprueba los extremos.",
                  "I need you to explain how to apply the policy. Verify the cases.",
                  "Solo escribe pruebas, no cambies nada.",
                  "Just write a test for this behavior.",
                  "Quiero que expliques la fórmula y comprueba la salida."] {
            assert!(Objectives::parse(q).tests_only(), "{q}");
        }
    }

    #[test]
    fn excluded_edits_do_not_turn_tests_into_implementation_requests() {
        for request in [
            "Give regression tests for billing. Compare against policy without proposing a patch.",
            "Dame pruebas de borde para sumar sin implementar una solución.",
            "List tests for expiry without implementing a change.",
        ] {
            assert!(Objectives::parse(request).tests_only(), "{request}");
        }
        let goals = Objectives::parse("Correct the caller without changing the helper. Add regression tests.");
        assert!(goals.verify && goals.change);
    }

    #[test]
    fn coordinated_corrections_and_observations_keep_their_own_scope() {
        for q in ["List regressions and a patch. Add tests.",
            "Especifica los riesgos y una solución. Añade pruebas.",
            "Design regression tests. Specify the differences and a replacement."] {
            let g = Objectives::parse(q);
            assert!(g.change && g.verify, "{q}");
        }
        for q in ["Design regression tests. List the risks and the current implementation.",
            "Specify the observations. A fix exists.", "List bugs and a test."] {
            assert!(!Objectives::parse(q).change, "{q}");
        }
    }

    #[test]
    fn behavior_and_regression_tests_are_separate_deliverables() {
        for request in [
            "¿Qué se escribe? Evita duplicar entregas y da una prueba.",
            "Prevent dropping empty lines and add a regression test.",
            "Haz la consulta sin modificar la entrada y comprueba el resultado.",
            "Perform the lookup without mutating the input. Verify the result.",
            "Mantén el parser, integra los valores opcionales y verifica el resultado.",
            "Incorporate the timezone offset and test the rollover.",
            "Keep subtotal, include the surcharge and verify all orders.",
            "Mantén cotizar, aplica la retención antes de redondear y verifica la salida.",
            "Conserva el orden. Evita mutarlas y prueba la copia.",
            "Conserva estimar, incluye el tiempo de montaje y prueba ambos turnos.",
        ] {
            let goals = Objectives::parse(request);
            assert!(goals.change && goals.verify && !goals.tests_only(), "{request}");
        }
        for request in [
            "¿Evita perder datos durante la pausa?",
            "¿Evita mutarlo cuando la cola está vacía?",
            "¿Incorpora el cliente los campos nuevos?",
            "Incorpora pruebas para el filtro.",
            "Make a test without mutating the input.",
            "Integrate documentation examples.",
            "I want you to include regression tests.",
            "Quiero que incluya dos pruebas.",
            "Necesitamos que el programa mantenga la documentación.",
            "Keep subtotal, include both test cases.",
            "Mantén estimar, incluye los resultados y las fuentes.",
            "What does integrate(v) return?",
        ] {
            assert!(!Objectives::parse(request).change, "{request}");
        }
    }

    #[test]
    fn asking_which_tests_to_write_never_asks_for_a_patch() {
        for request in [
            "¿Qué pruebas de regresión pondrías a fee con 27, 28 y 29? Da el resultado actual y el exigido de cada una, sin modificar el código.",
            "¿Qué pruebas harías para fee con 39 y 40? Indica el resultado actual y el exigido, sin tocar el código.",
            "¿Qué pruebas le darías a fee con 3 y 4?",
            "¿Qué pruebas pasarías a fee antes de publicar?",
            "¿Con qué pruebas cubrirías fee en 3 y 4? No cambies el código.",
            "¿Qué prueba ejecutaríamos sobre fee en el límite?",
            "Dime qué pruebas montarías para fee, sin modificar el código.",
            "¿Cuáles son las pruebas que pondrías a fee?",
            "¿Qué casos de prueba meterías para fee si el total es cero?",
            "Which regression tests would you put on fee for 27, 28 and 29? Give the current and the required result of each, without changing the code.",
            "What tests would you run on fee at 3 and 4? Do not change the code.",
            "Tell me which tests you would add for fee, without modifying the code.",
            "How would you test fee at 27, 28 and 29 without changing the code?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.tests_only(), "{request}");
        }
        for request in [
            "¿Qué pruebas pondrías a fee? Corrige también el límite.",
            "¿Qué cambio harías en fee y qué pruebas pondrías?",
            "¿Qué pruebas pondrías a fee? Arregla la función sin tocar la auxiliar.",
            "Which tests would you put on fee? Then fix the bound.",
            "How would you fix fee without changing the helper, and which test would you add?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && g.verify, "{request}");
        }
        // These ask about tests that already exist.
        for request in ["¿Qué pruebas unitarias cubren fee?", "¿Qué pruebas fallarían hoy?",
                        "¿Qué pruebas son las que cubren varias categorías?"] {
            assert!(!Objectives::parse(request).verify, "{request}");
        }
    }

    #[test]
    fn verification_complements_a_requested_revision() {
        for request in [
            "Give a correction that preserves order and include a regression test.",
            "Avoid mutating the input. Write a regression test.",
            "Evita modificar los datos y da una prueba.",
            "Without changing rate add 15 percent and test both cases.",
            "Write a minimal expression implementing both bounds and verify the outputs.",
            "Escribe una expresión general y una prueba de integración.",
            "Give a revised expression and a unit test for negative inputs.",
            "Dame una regla corregida con una prueba de integración.",
            "How should it handle expired entries, and which test would catch duplicates?",
            "¿Cómo debería guardar los datos? Incluye una prueba de lectura.",
            "What does this return? Replace the comparator and test it.",
            "Sustituye el mapa por una cola y verifica el orden.",
            "Cambia el recorrido y escribe una prueba de regresión.",
            "Change the guard and test the boundary.",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && g.verify && !g.measure, "{request}");
        }
    }

    #[test]
    fn distinguish_requests_for_behavior_from_outputs_and_test_targets() {
        for request in [
            "How should it encode normalized names?",
            "¿Cómo debe combinar entradas equivalentes?",
            "Please rewrite the lookup without mutation.",
            "¿Qué devuelve? Reemplázalo por un cálculo incremental.",
            "Provide an improved calculation for all supported sizes.",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && !g.verify && !g.measure, "{request}");
        }
        for request in [
            "Give a unit test for the revised expression.",
            "Diseña una prueba de integración para el cambio de interfaz.",
            "Design a regression test for the proposed fix.",
            "Escribe una prueba para la fórmula corregida.",
            "How would you verify this replacement?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.verify && !g.change && !g.measure, "{request}");
        }
        for request in [
            "Give the formula used today.",
            "Dame la regla aprobada para el total.",
            "How should it return the result according to the contract?",
            "How would it handle a missing entry today?",
            "replace(name) and change(status) both return false. Why?",
            "Change in price was zero. What does the counter show?",
        ] {
            assert!(!Objectives::parse(request).needs_proposal(), "{request}");
        }
    }

    #[test]
    fn requesting_a_metric_procedure_or_its_observations_is_a_measurement_task() {
        for request in [
            "Describe how to compute an agreed metric.",
            "Explain how we could aggregate the values using sales records.",
            "¿Cómo obtendrías el dato con los registros de contabilidad?",
            "Explain how to calculate the monthly error rate.",
            "Which records should we collect to derive the median?",
            "Describe what events to log for the latency percentiles.",
            "How would you aggregate the samples for the average?",
            "Explica cómo calcular la métrica.",
            "¿Qué registros recoger para obtener el promedio real?",
            "¿Qué datos habría que registrar para calcular la mediana?",
            "¿Cómo calcularías la tasa de abandono?",
            "¿Cómo se puede obtener el porcentaje de sesiones válidas?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.measure && !g.change && !g.verify, "{request}");
        }
        let both = Objectives::parse(
            "Corrige el contador y explica cómo calcular el porcentaje según el acuerdo.",
        );
        assert!(both.change && both.measure && both.compare);
    }

    #[test]
    fn measurement_exceptions_do_not_request_an_implementation() {
        for question in [
            "¿Cómo medirías la ocupación y qué harías con los registros caducados?",
            "How would you measure queue delay and what would you do with unfinished jobs?",
        ] {
            let g = Objectives::parse(question);
            assert!(g.measurement_only(), "{question}");
        }
        for question in [
            "¿Cómo medirías la ocupación y qué cambiarías en el contador?",
            "How would you measure queue delay and how would you fix the clock?",
        ] {
            let g = Objectives::parse(question);
            assert!(g.measure && g.change, "{question}");
        }
    }

    #[test]
    fn indirect_methods_and_named_measurement_plans_do_not_imply_a_patch() {
        for request in [
            "Explain how we could measure queueing delay.",
            "Describe how you would track shipments that arrive late.",
            "Describe how you'd measure the time between clicks.",
            "Design a measurement plan for the time between clicks.",
            "Explain how you would design a measurement procedure for waiting time.",
            "¿Cómo se debería medir la precisión del buscador?",
            "¿Cómo diseñarías la medición del rendimiento?",
            "¿Qué informa el panel hoy? Propón la medición de abandonos por visita.",
            "Diseña el cálculo de la métrica de disponibilidad.",
            "Can we know the actual peak load? How would you compute it from invoices?",
            "¿Sabemos el consumo real? Explica cómo lo calcularías con facturas.",
        ] {
            let g = Objectives::parse(request);
            assert!(g.measure && !g.change && !g.verify, "{request}");
        }
        for request in [
            "Patch the timer and describe how we should measure jitter.",
            "Give a corrected formula and a measurement plan.",
            "Modifica la cola y diseña un plan de medición del retraso.",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && g.measure && !g.verify, "{request}");
        }
    }

    #[test]
    fn measurement_results_and_instrumentation_code_have_distinct_goals() {
        for request in [
            "Compare how the two counters measure errors.",
            "Give the measurements from yesterday.",
            "Compara la medición acordada con el dato del panel.",
            "Dame la medición de la semana pasada.",
        ] {
            assert!(!Objectives::parse(request).needs_proposal(), "{request}");
        }
        for request in [
            "Design a measurement service for network packets.",
            "Implement the approved metric and test the boundary.",
            "Diseña una corrección para la medición del retardo.",
            "¿Podemos leer el código actual? ¿Cómo lo calcularías con un bucle?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && !g.measure, "{request}");
        }
    }

    #[test]
    fn metric_traces_predictions_and_direct_arithmetic_do_not_ask_for_a_plan() {
        for request in [
            "Describe how the existing method computes the average.",
            "What records does the current function collect to calculate the rate?",
            "Can we compute the real median from the code alone?",
            "What would you compute today with the current metric?",
            "Which percentage would the function return for a sample of 20?",
            "Calculate the mean of 10 and 12.",
            "Explain how to compute the checksum.",
            "Explica cómo calcula hoy la función la métrica.",
            "¿Qué registros recoge el programa para obtener el promedio?",
            "¿Qué porcentaje devolvería la implementación actual?",
            "Calcula el promedio de 10 y 12.",
            "¿Cómo calcular el tamaño de un archivo?",
        ] {
            assert!(!Objectives::parse(request).needs_proposal(), "{request}");
        }
    }

    #[test]
    fn a_conditional_can_describe_the_requested_solution() {
        for request in [
            "¿Qué arquitectura admitiría esa carga?",
            "¿Qué estrategia permitiría conservar los datos?",
            "¿Qué implementación respetaría los límites?",
            "¿Qué algoritmo de búsqueda resolvería los empates?",
            "¿Qué diseño mantendría el orden actual?",
            "¿Qué valor devuelve hoy y qué ajuste evitaría la pérdida de precisión?",
            "¿Qué cambio propondrías para la implementación actual?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && !g.measure && !g.verify, "{request}");
        }
        for request in [
            "¿Qué valor devolvería la implementación actual?",
            "¿Qué carga admitiría esta arquitectura?",
            "¿Qué límites respetaría el algoritmo?",
            "¿Qué arquitectura aprobada admitiría esa carga?",
            "¿Qué estrategia vigente aplicaría el equipo?",
            "¿Qué solución elegiría hoy el sistema?",
            "¿Qué implementación se aprobó ayer?",
        ] {
            assert!(!Objectives::parse(request).needs_proposal(), "{request}");
        }
    }

    #[test]
    fn test_and_measure_as_verbs_request_a_method_without_a_patch() {
        for request in [
            "How would you test this change?",
            "How should we verify the existing implementation?",
            "Write a regression test for the fix.",
            "Test the parser with malformed records.",
            "¿Cómo lo probarías?",
            "¿Cómo podemos comprobar la corrección?",
            "¿Cómo verificarlo sin tocar el código?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.verify && !g.measure && !g.change, "{request}");
        }
        for request in [
            "How can we measure the current error rate?",
            "How to measure the delay?",
            "Measure the effect of this change.",
            "¿Se conoce ya el alcance? Describe cómo medirlo si faltan observaciones.",
            "Explica cómo medirla incluso cuando no hay tráfico.",
            "¿Cómo medir la tasa?",
            "¿Cómo se puede medir el impacto?",
            "¿Cómo la medirías si faltan datos?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.measure && !g.verify && !g.change, "{request}");
        }
    }

    #[test]
    fn independent_requests_survive_clause_boundaries() {
        for request in [
            "Give a fix and a regression test.",
            "How would you fix and test this?",
            "Test the change and correct the parser.",
            "Dame una prueba de integración y una corrección.",
            "¿Qué cambiarías y cómo lo verificarías?",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && g.verify && !g.measure, "{request}");
        }
        for request in [
            "What would you see today? Fix it and measure the delay.",
            "¿Cómo medir la tasa? Corrige el cálculo.",
        ] {
            let g = Objectives::parse(request);
            assert!(g.change && g.measure && !g.verify, "{request}");
        }
        let g = Objectives::parse("How would you measure and test the current implementation?");
        assert!(g.verify && g.measure && !g.change);
    }

    #[test]
    fn current_behavior_and_calls_are_not_requests_for_methods() {
        for request in [
            "What does the test measure today?",
            "Which test did the team approve?",
            "What would you measure today under the existing setup?",
            "What would the current test return?",
            "test(42) and measure(8) both return 0. Why?",
            "¿Cómo se mide actualmente el tiempo de respuesta?",
            "¿Qué prueba se aprobó ayer?",
            "¿Qué verifica la función actual?",
        ] {
            assert!(!Objectives::parse(request).needs_proposal(), "{request}");
        }
    }

    #[test]
    fn removing_a_defect_is_an_edit_but_removing_data_is_not() {
        for q in ["What does lastPair return for [4, 9]? Remove the side effect and give the output.",
                  "¿Qué devuelve lastPair con [4, 9]? Quita el efecto secundario y di la salida.",
                  "Explain lastPair([4, 9]), then eliminate the mutation.",
                  "¿Qué hace lastPair? Elimina el fallo y muestra el resultado."] {
            assert!(Objectives::parse(q).change, "{q}");
        }
        for q in ["What does remove(4) return?", "¿Qué elimina lastPair con [4, 9]?",
                  "What does lastPair remove from the list?", "Does it remove the side effect?"] {
            assert!(!Objectives::parse(q).change, "{q}");
        }
    }
}
