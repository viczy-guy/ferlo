use super::*;

/// One question being answered.
pub struct Run {
    pub item: Item,
    pub(super) seen: Seen,
    /// It started without the connector's tools.
    without: bool,
    /// The calls on their way, by their id; whether through the newer connector.
    calls: Vec<(String, String, Value, bool)>,
    /// The panel's (20/12): it reads one card or page whole, or sends what you allowed there.
    panel: bool,
    /// Cards and pages it read whole, for the panel; the first `handed` went to it.
    docs: Vec<Doc>,
    handed: usize,
    /// What allows a change from the panel (22/12): the newest read of each
    /// card or page, whatever the panel was shown.
    latest: Vec<Doc>,
    /// A read it could not keep there: no change from the panel goes.
    lost: bool,
    /// The sites each connector listed in this run, by id, the first's then
    /// the newer's (22/12): a change goes only to one its own connector
    /// listed, as that connector listed it.
    listed: [BTreeMap<String, String>; 2],
    /// Credentials seen in what it read (21/12), not handed on yet.
    found: Vec<Alert>,
    /// Sites of yours from before: for its links and `OPEN` only.
    known: BTreeSet<String>,
}

impl Run {
    pub fn new(item: Item) -> Self {
        Self {
            item,
            seen: Seen::default(),
            without: false,
            calls: Vec::new(),
            panel: false,
            docs: Vec::new(),
            handed: 0,
            latest: Vec::new(),
            lost: false,
            listed: Default::default(),
            found: Vec::new(),
            known: BTreeSet::new(),
        }
    }

    /// The panel's run, on `sites` you have: it reads, or makes `change`, the
    /// one you allowed there, and nothing else. Those sites are known only,
    /// for its reads and links (22/12): `change` goes to a site this run's
    /// own getAccessibleAtlassianResources lists.
    pub fn panel(item: Item, sites: &BTreeSet<String>, change: Option<Change>) -> Self {
        let mut run = Self::new(item).knowing(sites);
        run.panel = true;
        if let Some(change) = change {
            run.item.state = State::Changing;
            run.item.changes = vec![change];
        }
        run
    }

    /// Started knowing `sites`, yours from before (the conversation, your
    /// favorites): a question that reads nothing still links to them and
    /// opens one of them (21/12). Only that: a change still needs a site
    /// this run found.
    pub fn knowing(mut self, sites: &BTreeSet<String>) -> Self {
        self.known.extend(sites.iter().cloned());
        self
    }

    /// What it read whole since asked last.
    pub fn new_docs(&mut self) -> Vec<Doc> {
        let new = self.docs[self.handed..].to_vec();
        self.handed = self.docs.len();
        new
    }

    /// The credentials seen in what it read since asked last: where and
    /// what kind, never the value.
    pub fn new_alerts(&mut self) -> Vec<Alert> {
        std::mem::take(&mut self.found)
    }

    /// Started knowing the sites an earlier question's answer listed, by
    /// their id (22/12): it reads on them, links to them and opens them, as
    /// [`Run::knowing`]; a change still needs a site this run found.
    pub fn found_before(mut self, clouds: &BTreeMap<String, String>) -> Self {
        for (id, host) in clouds.iter().filter(|(id, _)| is_cloud_id(id)) {
            self.known.insert(host.clone());
            self.seen.earlier.insert(id.clone(), host.clone());
        }
        self
    }

    /// The sites your account opened: only their links are links.
    pub fn sites(&self) -> &BTreeSet<String> {
        &self.seen.sites
    }

    /// The same, by their id, as this run's answer listed them.
    pub fn clouds(&self) -> impl Iterator<Item = (&String, &String)> {
        self.seen.clouds()
    }

    /// One line it printed; what to write back, each a line.
    pub fn read(&mut self, line: &str) -> Option<String> {
        let value: Value = serde_json::from_str(line).ok()?;
        let text = |key: &str| value.get(key).and_then(Value::as_str);
        match text("type") {
            Some("system") if text("subtype") == Some("init") => {
                // Signed out, Claude Code starts without them too: what it
                // says next tells which.
                self.without = !value["tools"].as_array().is_some_and(|tools| {
                    tools
                        .iter()
                        .filter_map(Value::as_str)
                        .any(|name| tool_of(name) == Some("getJiraIssue"))
                });
                None
            }
            Some("assistant") => {
                match text("error") {
                    Some("authentication_failed") => self.fail(SIGNED_OUT),
                    // Claude Code's own error, which its result repeats.
                    Some(_) => return None,
                    None if self.without => self.fail(NOT_CONNECTED),
                    None => {}
                }
                // Over: what it still says is no answer.
                if !self.item.is_open() {
                    return None;
                }
                for block in blocks(&value) {
                    self.said(block);
                }
                None
            }
            Some("user") => {
                for block in blocks(&value) {
                    self.came(block);
                }
                None
            }
            Some("control_request") => {
                let id = text("request_id")?;
                let request = value.get("request")?;
                Some(if request["subtype"] == "can_use_tool" {
                    answer_line(id, &self.may(request))
                } else {
                    json!({ "type": "control_response", "response": { "subtype": "error", "request_id": id, "error": "not supported" } }).to_string()
                })
            }
            Some("result") => {
                let ok = value["is_error"] == false && text("subtype") == Some("success");
                self.ended(ok, text("result").unwrap_or_default());
                None
            }
            _ => None,
        }
    }

    fn said(&mut self, block: &Value) {
        match block["type"].as_str() {
            Some("text") => {
                let text = block["text"].as_str().unwrap_or_default();
                if text.trim().is_empty() {
                    return;
                }
                // A credential it repeats from what it read is never shown.
                let text = secrets::mask(&cap(text, MAX_ANSWER));
                let sites: BTreeSet<String> = self.seen.sites.union(&self.known).cloned().collect();
                let (text, open) = take_open(&text, &sites);
                if open.is_some() {
                    self.item.open = open;
                }
                let lines = read_answer(&text, &sites);
                if self.item.state == State::Changing {
                    self.item.after = lines;
                } else {
                    self.item.said = text;
                    self.item.answer = lines;
                }
            }
            Some("tool_use") => {
                let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) else {
                    return;
                };
                let Some((newer, tool)) = tool_via(name) else {
                    return;
                };
                let input = block["input"].clone();
                if let Some((_, Some(did))) = READS.iter().find(|(read, _)| *read == tool) {
                    if self.item.steps.len() < MAX_STEPS {
                        self.item.steps.push(Step {
                            call: id.to_owned(),
                            did: *did,
                            what: what_of(&input),
                            ok: None,
                        });
                    }
                }
                self.calls
                    .push((id.to_owned(), tool.to_owned(), input, newer));
            }
            _ => {}
        }
    }

    /// A tool's answer: the step is done, and what it says of the cards is kept.
    fn came(&mut self, block: &Value) {
        let Some(id) = block["tool_use_id"].as_str() else {
            return;
        };
        let ok = block["is_error"] != true;
        if let Some(step) = self.item.steps.iter_mut().find(|s| s.call == id) {
            step.ok = Some(ok);
        }
        let data = serde_json::from_str::<Value>(&content_text(&block["content"])).ok();
        let changes = &mut self.item.changes;
        if let Some(change) = changes.iter_mut().find(|c| c.call.as_deref() == Some(id)) {
            let refused = data
                .as_ref()
                .and_then(|d| d.get("error"))
                .is_some_and(|e| !e.is_null() && *e != false);
            change.made = Some(ok && !refused);
        }
        let Some(at) = self.calls.iter().position(|(call, ..)| call == id) else {
            return;
        };
        let (_, tool, input, mut newer) = self.calls.remove(at);
        let via = usize::from(newer);
        // The newer connector (21/12) wraps every answer in `{"data": …}`.
        let data = data.map(|d| match d.get("data") {
            Some(inner) if inner.is_object() || inner.is_array() => {
                newer = true;
                inner.clone()
            }
            _ => d,
        });
        if let (true, Some(data)) = (ok && is_read(&tool), data) {
            if tool == "getAccessibleAtlassianResources" {
                self.listed[via]
                    .extend(seen::listed(&data).map(|(id, host)| (id.to_owned(), host.to_owned())));
            }
            self.seen.keep(&tool, &input, &data);
            let cloud = input["cloudId"].as_str().unwrap_or_default();
            // Also on a site of yours from before (22/12): what it read is checked all the same.
            let before = Some(self.seen.cloud(cloud)).filter(|host| self.known.contains(host));
            let Some(host) = self.seen.site(cloud).or(before) else {
                return;
            };
            let sites: BTreeSet<String> = self.seen.sites.union(&self.known).cloned().collect();
            let whole = doc::read_doc_via(&tool, &input, &data, &host, &sites, newer);
            let title = |key: &str| {
                let title = self.seen.field(cloud, key, "summary")?;
                (!title.trim().is_empty()).then_some(title)
            };
            let listed = doc::listed(&tool, &input, &data, &host, &sites, title);
            // Checked here, with no AI: the value never leaves this.
            self.found
                .extend(whole.iter().chain(&listed).flat_map(alerts::found));
            if let (true, Some(doc)) = (self.panel, whole) {
                self.latest.retain(|d| d.id != doc.id);
                if self.latest.len() < MAX_DOCS {
                    self.latest.push(doc.clone());
                } else {
                    self.lost = true;
                }
                if self.docs.len() < MAX_DOCS {
                    self.docs.push(doc);
                }
            }
        }
    }

    /// Whether a tool it asks for may run, as its control channel wants it.
    fn may(&mut self, request: &Value) -> Value {
        let allow = |input: &Value| json!({ "behavior": "allow", "updatedInput": input });
        let deny = |why: &str| json!({ "behavior": "deny", "message": why });
        let input = &request["input"];
        let Some((newer, tool)) = request["tool_name"].as_str().and_then(tool_via) else {
            return deny(TOOLS_REFUSED);
        };
        if is_read(tool) {
            return allow(input);
        }
        match self.item.state {
            State::Reading if self.panel => deny(TOOLS_REFUSED),
            State::Reading if doc::proposal(tool, input).is_some() => self.propose(tool, input),
            State::Reading => match read_change(tool, input, &self.seen) {
                Ok(change) => {
                    if !self.item.changes.iter().any(|c| c.same(&change)) {
                        if self.item.changes.len() == MAX_CHANGES {
                            return deny(TOO_MANY);
                        }
                        self.item.changes.push(change);
                    }
                    deny(NOTED)
                }
                Err(why) => deny(&why),
            },
            State::Changing => {
                let call = request["tool_use_id"].as_str().unwrap_or_default();
                // The panel's goes through the connector it was read with.
                let next = self.item.changes.iter_mut().find(|c| {
                    c.call.is_none()
                        && c.asked_by(tool, input)
                        && (c.base.is_none() || c.newer == newer)
                });
                let (latest, lost) = (&self.latest, self.lost);
                let listed = &self.listed[usize::from(newer)];
                let now = |id: &str| latest.iter().find(|d| d.id == id);
                // It is still the version, and the text, you saw.
                let as_seen = |change: &Change| {
                    change.base.as_ref().is_none_or(|(id, stamp)| {
                        now(id).is_some_and(|d| {
                            d.stamp == *stamp && (!change.newer || doc::seen_text(d) == change.was)
                        })
                    })
                };
                match next {
                    // Only to a site the connector that makes it listed in this run (22/12).
                    Some(change)
                        if !listed_site(listed, change.input["cloudId"].as_str().unwrap_or_default())
                            .is_some_and(|site| change.site.as_deref() == Some(site)) =>
                    {
                        deny("Refused: first call getAccessibleAtlassianResources with the same tools as this change; a change goes only to a site that list has. Then call this again, with the same input.")
                    }
                    Some(change) if change.base.is_some() && lost => deny(NOT_ALLOWED),
                    // From the panel: only while it is as you saw it, read again here.
                    Some(change) if !as_seen(change) => {
                        self.item.error = Some(CHANGED.into());
                        deny("Refused: it changed since the person saw it. Write only OK.")
                    }
                    Some(change) if !call.is_empty() => {
                        // Confluence's token of that read, the newest it gave.
                        let token = change
                            .base
                            .as_ref()
                            .and_then(|(id, _)| now(id)?.snapshot.clone());
                        if let (Some(token), true) =
                            (token, change.input.get("snapshotToken").is_some())
                        {
                            change.input["snapshotToken"] = json!(token);
                        }
                        change.call = Some(call.to_owned());
                        allow(&change.input)
                    }
                    _ => deny(NOT_ALLOWED),
                }
            }
            _ => deny(NOT_ALLOWED),
        }
    }

    /// Its rewrite of a card's description or a page: shown beside, never sent from here.
    fn propose(&mut self, tool: &str, input: &Value) -> Value {
        let deny = |why: &str| json!({ "behavior": "deny", "message": why });
        let cloud = input["cloudId"].as_str().unwrap_or_default();
        let (Some(mut proposal), Some(site)) = (doc::proposal(tool, input), self.seen.site(cloud))
        else {
            return deny("Not noted: call getAccessibleAtlassianResources, then ask again with the cloudId of one of those sites.");
        };
        proposal.site = site;
        // Shown beside: never a value, as nothing Ferlo shows.
        proposal.title = proposal.title.as_deref().map(secrets::mask);
        alerts::mask_together(&mut proposal.texts);
        let proposals = &mut self.item.proposals;
        proposals.retain(|p| {
            (p.kind, &p.site, &p.key) != (proposal.kind, &proposal.site, &proposal.key)
        });
        if proposals.len() == MAX_CHANGES {
            return deny(TOO_MANY);
        }
        proposals.push(proposal);
        deny(PROPOSED)
    }

    fn ended(&mut self, ok: bool, said: &str) {
        if !self.item.is_open() {
            return;
        }
        if !ok {
            let why = said.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            self.fail(&cap(why.trim(), 300));
        } else if self.item.state == State::Reading && !self.item.changes.is_empty() {
            self.item.state = State::Asking;
            // Its card says the rest.
            if self
                .item
                .said
                .trim()
                .trim_end_matches('.')
                .eq_ignore_ascii_case("ok")
            {
                self.item.said.clear();
                self.item.answer.clear();
            }
        } else {
            self.over();
            self.item.state = State::Done;
        }
    }

    /// It ends: nothing is still being read. A change allowed and never sent
    /// was not made; one sent without an answer stays unknown.
    fn over(&mut self) {
        self.item.steps.retain(|step| step.ok.is_some());
        for change in &mut self.item.changes {
            if change.call.is_none() {
                change.made = Some(false);
            }
        }
    }

    /// It stops here, with why.
    pub fn fail(&mut self, why: &str) {
        if self.item.is_open() {
            self.over();
            self.item.state = State::Failed;
            self.item.error = Some(why.to_owned());
        }
    }

    /// You said no, or nobody answered: nothing is made.
    pub fn refuse(&mut self) {
        if self.item.state == State::Asking {
            self.item.state = State::Refused;
        }
    }

    /// Stopped by you while it read.
    pub fn stop(&mut self) {
        if self.item.state == State::Reading {
            self.over();
            self.item.state = State::Stopped;
        }
    }

    /// You allowed what its card shows, the comments as you left them
    /// (`texts`, one per change): what to write to it, `None` when there is
    /// nothing to allow or a comment cannot go as it is.
    pub fn allow(&mut self, texts: &[Option<String>]) -> Option<String> {
        if self.item.state != State::Asking || texts.len() != self.item.changes.len() {
            return None;
        }
        let mut changes = self.item.changes.clone();
        for (change, text) in changes.iter_mut().zip(texts) {
            if let Some(text) = text {
                change.rewrite(text)?;
            }
        }
        self.item.changes = changes;
        self.item.state = State::Changing;
        let asked: Vec<Value> = self
            .item
            .changes
            .iter()
            .map(|c| json!({ "tool": c.tool, "input": c.input }))
            .collect();
        Some(user_line(&format!(
            "The person allowed these changes, as Ferlo showed them (they may have edited a comment). Make each one now, once, in this order:\n{}\nThen say in one short sentence what was done and, if one failed, what was not.",
            Value::Array(asked)
        )))
    }
}

/// The connector's name for a tool, without the connector; `None` for any other.
pub(super) fn tool_of(name: &str) -> Option<&str> {
    tool_via(name).map(|(_, tool)| tool)
}

/// The same, and whether it is the newer connector's.
fn tool_via(name: &str) -> Option<(bool, &str)> {
    CONNECTORS
        .iter()
        .enumerate()
        .find_map(|(at, prefix)| Some((at == 1, name.strip_prefix(prefix)?)))
}

pub(super) fn is_read(tool: &str) -> bool {
    READS.iter().any(|(name, _)| *name == tool)
}

fn blocks(message: &Value) -> impl Iterator<Item = &Value> {
    message
        .pointer("/message/content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn answer_line(id: &str, response: &Value) -> String {
    json!({ "type": "control_response", "response": { "subtype": "success", "request_id": id, "response": response } }).to_string()
}

/// A tool's answer, its texts joined.
pub(super) fn content_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect(),
        _ => String::new(),
    }
}

/// What a step is about: the card's key, or the quoted words of a search.
fn what_of(input: &Value) -> String {
    let text = |key: &str| input[key].as_str().unwrap_or_default();
    let key = text("issueIdOrKey");
    if !key.is_empty() {
        return cap(key, MAX_WHAT);
    }
    let search = [text("jql"), text("cql")].concat();
    // Of `text ~ "deploy" AND type = page`, what was looked for.
    let words = search
        .split_once('~')
        .and_then(|(_, rest)| rest.trim_start().strip_prefix('"'))
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_default();
    cap(words.trim(), MAX_WHAT)
}
