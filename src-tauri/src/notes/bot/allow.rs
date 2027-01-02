use super::*;

enum Work {
    Tags(std::path::PathBuf, Vec<Tagged>),
    Move(std::path::PathBuf, Vec<Ref>, String),
    Ops(std::path::PathBuf, Vec<Op>),
}

pub(super) fn allow(app: &AppHandle, id: u64, paths: &[String]) -> Result<(), String> {
    let state = app.state::<BotState>();
    let picked = |path: &str| paths.iter().any(|p| p == path);
    // Taken here, so a second click writes nothing.
    let work = {
        let mut inner = state.lock();
        let item = inner
            .items
            .iter_mut()
            .find(|i| i.id == id && i.state == Run::Done)
            .ok_or(INVALID)?;
        let work = match (&item.organize, &item.moves, &item.changes) {
            (Some(tagging), _, _) if !tagging.proposed.is_empty() => Work::Tags(
                tagging.root.clone(),
                tagging
                    .proposed
                    .iter()
                    .filter(|one| picked(&one.at.path))
                    .cloned()
                    .collect(),
            ),
            (_, Some(moves), _) => Work::Move(
                moves.root.clone(),
                moves
                    .notes
                    .iter()
                    .filter(|one| picked(&one.path))
                    .cloned()
                    .collect(),
                moves.to.clone(),
            ),
            (_, _, Some(changes)) => Work::Ops(
                changes.root.clone(),
                changes
                    .ops
                    .iter()
                    .enumerate()
                    .filter(|(at, op)| op.refused.is_none() && picked(&at.to_string()))
                    .map(|(_, op)| op.clone())
                    .collect(),
            ),
            _ => return Err(INVALID.into()),
        };
        match item.done() {
            Some(slot) if slot.is_none() => *slot = Some(Done::default()),
            _ => return Err(INVALID.into()),
        }
        item.writing = true;
        work
    };
    let mut done = match &work {
        Work::Tags(root, tagged) => super::organize::write_tags(app, root, tagged),
        Work::Move(root, notes, to) => super::organize::move_notes(app, root, notes, to),
        Work::Ops(root, ops) => super::ops::apply(app, root, ops),
    };
    {
        let mut inner = state.lock();
        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
            item.writing = false;
            if let Ok(done) = &mut done {
                let (Work::Tags(root, _) | Work::Move(root, ..) | Work::Ops(root, _)) = &work;
                item.back = TakeBack::new(root, std::mem::take(&mut done.back));
            }
            if let Some(slot) = item.done() {
                // Not done at all: Permitir can be clicked again.
                *slot = done.as_ref().ok().cloned();
            }
        }
        inner.fit();
    }
    emit(app);
    done.map(|_| ())
}

pub(super) fn accept(app: &AppHandle, id: u64) -> Result<super::super::NoteView, String> {
    let state = app.state::<BotState>();
    let change = {
        let mut inner = state.lock();
        let item = inner
            .items
            .iter_mut()
            .find(|i| i.id == id && !i.writing)
            .ok_or(INVALID)?;
        let change = item.change.clone().ok_or(INVALID)?;
        item.writing = true;
        change
    };
    let path = change.at.path;
    let step = ferlo_core::notes::ops::Step::Over {
        path: path.clone(),
        stamp: change.stamp,
        text: change.text,
        diff: Vec::new(),
    };
    let done = super::ops::accept(app, &change.root, &path, step);
    {
        let mut inner = state.lock();
        if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
            item.writing = false;
            if let Ok((_, undo)) = &done {
                item.change = None;
                item.before = Some(Before::Done(1));
                item.back = TakeBack::new(&change.root, undo.iter().cloned().collect());
            }
        }
        inner.fit();
    }
    emit(app);
    done.and_then(|(note, _)| note)
}

pub(super) fn take_back(app: &AppHandle, id: u64) -> Result<(), String> {
    let state = app.state::<BotState>();
    // Taken here, so a second click takes nothing back twice.
    let back = state
        .lock()
        .items
        .iter_mut()
        .find(|i| i.id == id)
        .filter(|i| !i.writing && !i.back.undos.is_empty())
        .map(|i| {
            i.writing = true;
            std::mem::take(&mut i.back)
        })
        .ok_or(INVALID)?;
    let root = std::path::Path::new(&back.root);
    let done = super::ops::take_back(app, root, &back.undos);
    if let Some(item) = state.lock().items.iter_mut().find(|i| i.id == id) {
        item.writing = false;
        match &done {
            Ok(done) => {
                // The ones left can be tried again.
                item.back = TakeBack::new(root, done.back.clone());
                let before = item.undone.take().map_or(0, |u| u.done);
                item.undone = Some(Done {
                    done: before + done.done,
                    ..done.clone()
                });
            }
            Err(_) => item.back = back.clone(),
        }
    }
    emit(app);
    done.map(|_| ())
}

/// What it answered, drawn, with its links to the vault's notes.
pub(super) struct Answered {
    pub(super) answer: String,
    pub(super) said: Doc,
    /// The notes it answered from, of those it read.
    pub(super) used: Vec<Ref>,
    pub(super) change: Option<Proposal>,
    pub(super) open: Option<Ref>,
    pub(super) from_notes: bool,
    /// The operation it picked.
    pub(super) act: Option<Route>,
    /// The notes it asked to read and was given, masked (23/12).
    pub(super) more: Vec<Ref>,
    pub(super) changes: Option<Changes>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn answer(
    app: &AppHandle,
    claude: &std::path::Path,
    ask: &str,
    gathered: &super::Gathered,
    turns: &[(String, String)],
    model: &str,
    review: bool,
    vault: u64,
    files: &[ferlo_core::attach::Loaded],
) -> Result<Answered, String> {
    // Once more where it leaves: a credential in a note's text or name never
    // goes, nor a note of a folder hidden meanwhile.
    if gathered
        .notes
        .iter()
        .any(|(at, text)| secrets::in_note(&at.path, text).is_some())
    {
        return Err(super::SECRET.into());
    }
    let portuguese = crate::language::current(&crate::prefs::load()) == "pt";
    // What it is given: where, what it is, and what goes (masked, for a
    // note it asked to read); the ones it asked for first.
    let mut notes: Vec<(Ref, String, String)> = gathered
        .notes
        .iter()
        .map(|(at, text)| (at.clone(), text.clone(), text.clone()))
        .collect();
    let mut more: Vec<Ref> = Vec::new();
    let mut asking = true;
    let focus = gathered.focus.as_ref();
    let read = loop {
        let hidden = super::hidden()?;
        if notes
            .iter()
            .any(|(at, _, _)| ferlo_core::notes::in_hidden(&at.path, &hidden))
        {
            return Err(super::HIDDEN.into());
        }
        // A folder hidden since it began (the conversations go first, then
        // the list): neither what it read nor the turns before go.
        if app.state::<BotState>().lock().vault != vault {
            return Err(AGAIN.into());
        }
        let nonce = format!("{:032x}", requests::random_u128());
        let given: Vec<core::Given> = notes
            .iter()
            .map(|(at, _, sent)| core::Given {
                title: &at.title,
                folder: &at.folder,
                text: sent,
            })
            .collect();
        let prompt = core::bot_prompt(
            ask,
            &given,
            focus.is_some(),
            review,
            turns,
            portuguese,
            &gathered.index,
            asking,
            &nonce,
        );
        let (output, said) = crate::explain::run_with_files(
            app,
            &format!("obsbot:{nonce}"),
            claude,
            &core::bot_args(model),
            &prompt,
            files,
            WAIT,
        )?;
        // The open note is the first: its whole new text only when all of it went.
        let whole = core::whole(&given).first() == Some(&true);
        let open_text = focus.filter(|_| whole).map(|(_, text, _)| text.as_str());
        let read = core::read_answer(&output, open_text)
            .map_err(|error| requests::or_said(error, &said))?;
        if !asking || read.read.is_empty() {
            break read;
        }
        // Once: what it asks to read (none it may: it is told so), then it answers.
        asking = false;
        let have: Vec<&str> = notes.iter().map(|(at, _, _)| at.path.as_str()).collect();
        let found = super::ops::more(app, &read.read, &have)?;
        more = found.iter().map(|m| m.at.clone()).collect();
        let found = found
            .into_iter()
            .map(|m| (m.at, m.text, m.masked))
            .collect();
        notes = core::with_more(std::mem::take(&mut notes), found, focus.is_some());
    };
    // Only notes it read: never another by a name it made up.
    let given = |title: &str| {
        // Two notes of that name: neither, rather than the wrong one.
        let mut found = notes
            .iter()
            .filter(|(at, _, _)| at.title.eq_ignore_ascii_case(title));
        let (at, _, _) = found.next()?;
        found.next().is_none().then(|| at.clone())
    };
    // With no note given, nothing came from them, whatever it says; nor
    // without one note it names that it was given.
    let used: Vec<_> = read
        .used
        .iter()
        .filter(|_| read.from_notes && !notes.is_empty())
        .filter_map(|title| given(title))
        .collect();
    let from_notes = !used.is_empty();
    let open = read.open.as_deref().and_then(given);
    let change = read.change.and_then(|text| {
        let (at, was, stamp) = focus?;
        Some(Proposal {
            root: gathered.root.clone(),
            at: at.clone(),
            stamp: stamp.clone(),
            diff: core::diff(was, &text),
            text,
        })
    });
    // Its changes, when it picked no operation of Ferlo's and it is no review.
    let changes = if read.ops.is_empty() || read.act.is_some() || review {
        None
    } else {
        let sent: Vec<core::Given> = notes
            .iter()
            .map(|(at, _, sent)| core::Given {
                title: &at.title,
                folder: &at.folder,
                text: sent,
            })
            .collect();
        let seen: Vec<super::ops::Seen> = notes
            .iter()
            .zip(core::whole(&sent))
            .map(|((at, text, _), whole)| (at.path.clone(), text.clone(), whole))
            .collect();
        let (root, ops) = super::ops::plan(app, &read.ops, &seen)?;
        Some(Changes {
            ops,
            done: None,
            root,
        })
    };
    // Masked whole: drawn, a credential's name and its value are apart, and
    // the file could not tell the value (`kept`).
    let answer = secrets::mask(&read.answer);
    Ok(Answered {
        said: super::render(app, &answer),
        answer,
        used,
        change,
        open,
        from_notes,
        act: read.act,
        more,
        changes,
    })
}
