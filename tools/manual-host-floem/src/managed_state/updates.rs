use super::{
    Arc, AtomicU64, ChatHostEffect, ChatUiSurface, ManagedChatHost, ManagedHostUpdate, Ordering,
    RwSignal, SignalUpdate, UPDATE_INTERVAL, UpdateObserver, Weak, drain_bounded, exec_after,
    update_plan, upgrade_host,
};

pub(super) fn schedule_updates(
    host: Weak<ManagedChatHost>,
    surface: RwSignal<ChatUiSurface>,
    draft: RwSignal<String>,
    error: RwSignal<Option<String>>,
    effect: RwSignal<Option<ChatHostEffect>>,
    latest: Arc<AtomicU64>,
    observer: UpdateObserver,
) {
    exec_after(UPDATE_INTERVAL, move |_| {
        schedule_tick(host, surface, draft, error, effect, latest, observer)
    });
}

fn schedule_tick(
    host: Weak<ManagedChatHost>,
    surface: RwSignal<ChatUiSurface>,
    draft: RwSignal<String>,
    error: RwSignal<Option<String>>,
    effect: RwSignal<Option<ChatHostEffect>>,
    latest: Arc<AtomicU64>,
    observer: UpdateObserver,
) {
    let Some(host) = upgrade_host(&host) else {
        return;
    };
    let next_observer = observer.clone();
    drain_bounded(
        || host.try_recv(),
        |update| {
            apply_effect(
                surface,
                draft,
                error,
                effect,
                &latest,
                &next_observer,
                update,
            )
        },
        |value| error.set(Some(value.to_string())),
    );
    schedule_updates(
        Arc::downgrade(&host),
        surface,
        draft,
        error,
        effect,
        latest,
        observer,
    );
}

fn apply_effect(
    surface: RwSignal<ChatUiSurface>,
    draft: RwSignal<String>,
    error: RwSignal<Option<String>>,
    effect: RwSignal<Option<ChatHostEffect>>,
    latest: &AtomicU64,
    observer: &UpdateObserver,
    update: ManagedHostUpdate,
) {
    if let Some(effect_value) =
        apply_update(surface, draft, error, effect, latest, observer, update)
    {
        observer.effect(effect_value);
    }
}

fn apply_update(
    surface: RwSignal<ChatUiSurface>,
    draft: RwSignal<String>,
    error: RwSignal<Option<String>>,
    effect: RwSignal<Option<ChatHostEffect>>,
    latest: &AtomicU64,
    observer: &UpdateObserver,
    update: ManagedHostUpdate,
) -> Option<ChatHostEffect> {
    observer.update(&update);
    let plan = update_plan(latest.load(Ordering::Acquire), &update);
    if let Some(text) = plan.draft {
        draft.set(text);
    }
    surface.set(update.surface);
    if let Some(value) = plan.error {
        error.set(Some(value));
    }
    if let Some(value) = plan.effect.as_ref() {
        effect.set(Some(value.clone()));
    }
    plan.effect
}
