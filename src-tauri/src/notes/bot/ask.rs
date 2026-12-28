use super::*;

/// The model sent, valid; none sent: the one picked in Settings →
/// Intelligence, Sonnet unless chosen (decision 37). Refused when the bot is
/// off.
pub(super) fn model_of(model: &str) -> Result<String, String> {
    if !valid_model(model) {
        return Err(INVALID.into());
    }
    let prefs = crate::prefs::load();
    if prefs.notes_bot == Some(false) {
        return Err(OFF.into());
    }
    Ok(match model {
        "" => prefs
            .bot_model
            .unwrap_or_else(|| core::DEFAULT_BOT_MODEL.to_owned()),
        model => model.to_owned(),
    })
}

pub(super) fn ask(
    app: &AppHandle,
    text: &str,
    note: Option<&str>,
    model: &str,
    conv: Option<u64>,
    files: Vec<Attached>,
) -> Result<u64, String> {
    let text = core::clean_ask(text).ok_or(INVALID)?;
    let model = model_of(model)?;
    // While it waits to know how to organize, what you write is the way (22/12).
    if let Some((id, conv)) = waiting(app, conv).filter(|_| files.is_empty()) {
        if let Some(way) = core::way_answer(&text) {
            organize_with(app, id, way, &model, false)?;
            return Ok(conv);
        }
    }
    let kind = match core::route(&text) {
        // Its answer is in what was attached: Claude Code's to read.
        _ if !files.is_empty() => Kind::Ask,
        Route::Ask => Kind::Ask,
        Route::Review => Kind::Review,
        here => return answer_here(app, &text, here, conv, &model),
    };
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let state = app.state::<BotState>();
    let vault = {
        let inner = state.lock();
        if inner.busy {
            return Err(BUSY.into());
        }
        inner.vault
    };
    let gathered = gather(app, &text, note, kind == Kind::Review)?;
    // Read before the lock is held: 20 MB take a while.
    let earlier: Vec<Attached> = {
        let inner = state.lock();
        let same = inner.items.iter().filter(|i| Some(i.conv) == conv);
        same.flat_map(|i| i.files.clone()).collect()
    };
    let loaded = crate::attach::load(&files, earlier.iter())?;
    let (id, conv, turns) = {
        let mut inner = state.lock();
        if inner.busy {
            return Err(BUSY.into());
        }
        // What it read may be of a folder hidden since: nothing of it is kept.
        if inner.vault != vault {
            return Err(AGAIN.into());
        }
        inner.busy = true;
        let (id, conv) = inner.next(conv);
        let turns: Vec<(String, String)> = inner
            .items
            .iter()
            .filter(|i| i.conv == conv && i.state == Run::Done)
            .filter(|i| matches!(i.kind, Kind::Ask | Kind::Review))
            .map(|i| (i.ask.clone(), i.answer.clone()))
            .collect();
        inner.keep(BotItem {
            note: gathered.focus.as_ref().map(|(at, _, _)| at.clone()),
            state: Run::Reading,
            read: gathered.notes.iter().map(|(at, _)| at.clone()).collect(),
            skipped: gathered.skipped.clone(),
            files,
            ..BotItem::new(id, conv, &text, kind)
        });
        (id, conv, turns)
    };
    emit(app);
    let app = app.clone();
    let review = kind == Kind::Review;
    std::thread::spawn(move || {
        let answered = answer(
            &app, &claude, &text, &gathered, &turns, &model, review, vault, &loaded,
        );
        // The operation it picked (22/12), found as if asked in those words.
        let mut found = BotItem::new(id, conv, &text, kind);
        let picked = match &answered {
            Ok(Answered { act: Some(act), .. }) if kind == Kind::Ask => {
                Some(here(&app, act.clone(), &mut found))
            }
            _ => None,
        };
        {
            let state = app.state::<BotState>();
            let mut inner = state.lock();
            inner.busy = false;
            let same_vault = inner.vault == vault;
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                match answered {
                    Ok(answered) => {
                        item.state = Run::Done;
                        item.answer = answered.answer;
                        item.said = answered.said;
                        item.used = answered.used;
                        item.change = answered.change.filter(|_| same_vault);
                        item.open = answered.open.filter(|_| same_vault);
                        item.from_notes = answered.from_notes;
                        item.read.extend(answered.more);
                        item.changes = answered.changes.filter(|_| same_vault);
                        match picked {
                            Some(Ok(way)) if same_vault => {
                                item.kind = found.kind;
                                item.secrets = found.secrets;
                                item.organize = found.organize;
                                item.moves = found.moves;
                                (item.change, item.open) = (None, None);
                                item.changes = None;
                                if let Some(tagging) = item.organize.as_mut() {
                                    tagging.suggest = way;
                                    tagging.picked = true;
                                }
                            }
                            Some(Err(error)) => {
                                item.state = Run::Failed;
                                item.error = Some(error);
                            }
                            _ => {}
                        }
                    }
                    Err(error) => {
                        item.state = Run::Failed;
                        item.error = Some(error);
                    }
                }
            }
        }
        emit(&app);
    });
    Ok(conv)
}

/// The organize that ends conversation `conv`, while it waits to know how:
/// nothing proposed yet (or after "Outro jeito", or a failure), nothing written.
fn waiting(app: &AppHandle, conv: Option<u64>) -> Option<(u64, u64)> {
    let conv = conv?;
    let state = app.state::<BotState>();
    let inner = state.lock();
    let last = inner.items.iter().rev().find(|i| i.conv == conv)?;
    let tagging = last.organize.as_ref()?;
    let waits = last.state != Run::Reading
        && !tagging.picked
        && tagging.done.is_none()
        && tagging.untagged > 0
        && tagging.proposed.is_empty();
    waits.then_some((last.id, conv))
}

/// What Ferlo answers with no AI (21/12): the credentials counted, the
/// empty notes (in Saúde), the notes without a tag found, a move found; the
/// tags proposed at once when you said how (22/12). Which conversation it
/// went in.
fn answer_here(
    app: &AppHandle,
    text: &str,
    route: Route,
    conv: Option<u64>,
    model: &str,
) -> Result<u64, String> {
    let state = app.state::<BotState>();
    let vault = state.lock().vault;
    let mut item = BotItem::new(0, 0, text, Kind::Empty);
    let way = here(app, route, &mut item)?;
    let (id, conv) = {
        let mut inner = state.lock();
        // Found in a vault, or with hidden folders, that are no more.
        if inner.vault != vault {
            return Err(AGAIN.into());
        }
        // Proposing at once: reading from here, never shown done before it starts.
        if way.is_some() {
            if inner.busy {
                return Err(BUSY.into());
            }
            item.state = Run::Reading;
            inner.busy = true;
        }
        let (id, conv) = inner.next(conv);
        (item.id, item.conv) = (id, conv);
        inner.keep(item);
        (id, conv)
    };
    emit(app);
    if let Some(way) = way {
        propose_now(app, id, way, model);
    }
    Ok(conv)
}

/// What Ferlo finds for `route`, with no AI, set on `item`; the way to
/// propose tags in at once, when you said how.
fn here(app: &AppHandle, route: Route, item: &mut BotItem) -> Result<Option<Way>, String> {
    match route {
        Route::Secrets => {
            let (critical, sensitive) = super::organize::credentials(app)?;
            item.kind = Kind::Secrets;
            item.secrets = Some(Counted {
                critical,
                sensitive,
            });
        }
        Route::Organize(way) => {
            let found = super::organize::untagged(app)?;
            item.kind = Kind::Organize;
            item.organize = Some(Tagging {
                untagged: found.total,
                out: found.out,
                way: None,
                suggest: None,
                picked: false,
                proposed: Vec::new(),
                done: None,
                root: found.root,
            });
            return Ok(way.filter(|_| found.total > 0));
        }
        Route::Move(asked) => {
            item.kind = Kind::Move;
            if let Some(asked) = asked {
                item.moves = super::organize::find_move(app, &asked)?;
            }
        }
        Route::Empty => item.kind = Kind::Empty,
        Route::Review => item.kind = Kind::Review,
        Route::Ask => {}
    }
    Ok(None)
}

/// The tags proposed in your way, now, for an item kept reading with the bot
/// taken; what keeps them from it shows on the item.
fn propose_now(app: &AppHandle, id: u64, way: Way, model: &str) {
    let Err(error) = organize_with(app, id, way, model, true) else {
        return;
    };
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        inner.busy = false;
        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
            item.state = Run::Failed;
            item.error = Some(error);
        }
    }
    emit(app);
}
