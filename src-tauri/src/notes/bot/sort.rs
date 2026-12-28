use super::*;

pub(super) fn organize(app: &AppHandle, id: u64, way: &str, model: &str) -> Result<(), String> {
    if way.is_empty() {
        return ask_how(app, id);
    }
    // The way the AI read in what you asked, on your click.
    let way = if way == "suggest" {
        let state = app.state::<BotState>();
        let inner = state.lock();
        inner
            .items
            .iter()
            .find(|i| i.id == id)
            .and_then(|i| i.organize.as_ref()?.suggest.clone())
            .ok_or(INVALID)?
    } else {
        Way::parse(way).ok_or(INVALID)?
    };
    let model = model_of(model)?;
    organize_with(app, id, way, &model, false)
}

/// "Outro jeito": what it proposed goes, and what you write next is the way.
fn ask_how(app: &AppHandle, id: u64) -> Result<(), String> {
    {
        let state = app.state::<BotState>();
        let mut inner = state.lock();
        let item = inner
            .items
            .iter_mut()
            .find(|i| i.id == id && i.state != Run::Reading)
            .ok_or(INVALID)?;
        let tagging = item
            .organize
            .as_mut()
            .filter(|t| t.done.is_none())
            .ok_or(INVALID)?;
        tagging.way = None;
        tagging.picked = false;
        tagging.proposed.clear();
        item.state = Run::Done;
        item.error = None;
    }
    emit(app);
    Ok(())
}

/// The tags proposed for item `id` in `way`, by `model` (already checked).
/// `claimed`: the item was kept reading with the bot taken for it.
pub(super) fn organize_with(
    app: &AppHandle,
    id: u64,
    way: Way,
    model: &str,
    claimed: bool,
) -> Result<(), String> {
    let model = model.to_owned();
    let claude = requests::claude_path(app).ok_or(requests::MISSING_AGENT)?;
    let state = app.state::<BotState>();
    let vault = state.lock().vault;
    let found = super::organize::untagged(app)?;
    {
        let mut inner = state.lock();
        if inner.busy && !claimed {
            return Err(BUSY.into());
        }
        if inner.vault != vault {
            return Err(AGAIN.into());
        }
        let item = inner
            .items
            .iter_mut()
            .find(|i| i.id == id && (claimed || i.state != Run::Reading))
            .ok_or(INVALID)?;
        let tagging = item
            .organize
            .as_mut()
            .filter(|t| t.done.is_none())
            .ok_or(INVALID)?;
        tagging.suggest = None;
        tagging.untagged = found.total;
        tagging.out = found.out;
        tagging.way = Some(way.clone());
        tagging.proposed.clear();
        tagging.root = found.root.clone();
        item.state = Run::Reading;
        item.error = None;
        inner.busy = true;
    }
    emit(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let proposed = propose(&app, &claude, &way, &found.notes, &model, vault);
        {
            let state = app.state::<BotState>();
            let mut inner = state.lock();
            inner.busy = false;
            let same_vault = inner.vault == vault;
            if let Some(item) = inner.items.iter_mut().find(|i| i.id == id) {
                match proposed {
                    Ok(proposed) => {
                        item.state = Run::Done;
                        if let Some(tagging) = item.organize.as_mut().filter(|_| same_vault) {
                            tagging.proposed = proposed;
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
    Ok(())
}

/// The tags Claude Code proposes for `notes` (with what each was when read).
fn propose(
    app: &AppHandle,
    claude: &std::path::Path,
    way: &Way,
    notes: &[(Ref, String, String)],
    model: &str,
    vault: u64,
) -> Result<Vec<Tagged>, String> {
    if notes.is_empty() {
        return Ok(Vec::new());
    }
    // Once more where it leaves, as for a question.
    if notes
        .iter()
        .any(|(at, text, _)| secrets::in_note(&at.path, text).is_some())
    {
        return Err(super::SECRET.into());
    }
    let hidden = super::hidden()?;
    if notes
        .iter()
        .any(|(at, _, _)| ferlo_core::notes::in_hidden(&at.path, &hidden))
    {
        return Err(super::HIDDEN.into());
    }
    if app.state::<BotState>().lock().vault != vault {
        return Err(AGAIN.into());
    }
    let portuguese = crate::language::current(&crate::prefs::load()) == "pt";
    let nonce = format!("{:032x}", requests::random_u128());
    let given: Vec<core::Given> = notes
        .iter()
        .map(|(at, text, _)| core::Given {
            title: &at.title,
            folder: &at.folder,
            text,
        })
        .collect();
    let prompt = tags::tags_prompt(way, &given, portuguese, &nonce);
    let (output, said) = crate::explain::run_in_empty_folder(
        app,
        &format!("obsbot:{nonce}"),
        claude,
        &tags::tags_args(model),
        &prompt,
        WAIT,
    )?;
    let read =
        tags::read_tags(&output, notes.len()).map_err(|error| requests::or_said(error, &said))?;
    Ok(read
        .into_iter()
        .map(|(at, tags)| Tagged {
            at: notes[at].0.clone(),
            tags,
            stamp: notes[at].2.clone(),
        })
        .collect())
}
