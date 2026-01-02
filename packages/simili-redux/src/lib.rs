//! A Redux-like state management library for reactive-render.
//!
//! This crate provides a simple store implementation with:
//! - Immutable state
//! - Actions dispatched through a reducer
//! - `use_selector` hook for selecting data from the store
//!
//! # Example
//!
//! ```ignore
//! use simili_redux::{Store, use_selector, with_store};
//!
//! // Define your state
//! #[derive(Clone, Default)]
//! struct AppState {
//!     count: i32,
//! }
//!
//! // Define your actions
//! enum Action {
//!     Increment,
//!     Decrement,
//! }
//!
//! // Define your reducer
//! fn reducer(state: &AppState, action: &Action) -> AppState {
//!     match action {
//!         Action::Increment => AppState { count: state.count + 1 },
//!         Action::Decrement => AppState { count: state.count - 1 },
//!     }
//! }
//!
//! // Create the store
//! let store = Store::new(AppState::default(), reducer);
//!
//! // In your root component, provide the store via context
//! fn app(_props: &()) -> VNode {
//!     let store = Store::new(AppState::default(), reducer);
//!     with_store(store, component((), counter))
//! }
//!
//! // In child components, use selectors
//! fn counter(_props: &()) -> VNode {
//!     let count = use_selector(|state: &AppState| state.count);
//!     text(format!("Count: {}", count))
//! }
//! ```

use std::sync::{Arc, Mutex, RwLock};

use simili_react::{
    use_context, use_effect, use_sync_state, with_context, VNode, UnboundedSender,
};

/// A Redux-like store that holds application state.
///
/// The store is thread-safe and can be cloned (clones share the same underlying state).
/// State updates are performed by dispatching actions through a reducer function.
pub struct Store<S, A>
where
    S: Clone + Send + Sync + 'static,
    A: 'static,
{
    inner: Arc<StoreInner<S, A>>,
}

// Manual Clone implementation that doesn't require A: Clone
impl<S, A> Clone for Store<S, A>
where
    S: Clone + Send + Sync + 'static,
    A: 'static,
{
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
        }
    }
}

struct StoreInner<S, A>
where
    S: Clone + Send + Sync + 'static,
    A: 'static,
{
    state: RwLock<S>,
    reducer: Arc<dyn Fn(&S, &A) -> S + Send + Sync>,
    /// Subscribers to notify when state changes
    subscribers: Mutex<Vec<UnboundedSender<()>>>,
}

impl<S, A> Store<S, A>
where
    S: Clone + Send + Sync + 'static,
    A: 'static,
{
    /// Creates a new store with the given initial state and reducer function.
    ///
    /// # Arguments
    /// * `initial_state` - The initial state of the store
    /// * `reducer` - A function that takes the current state and an action, and returns a new state
    ///
    /// # Example
    /// ```ignore
    /// let store = Store::new(
    ///     AppState { count: 0 },
    ///     |state, action| match action {
    ///         Action::Increment => AppState { count: state.count + 1 },
    ///         Action::Decrement => AppState { count: state.count - 1 },
    ///     },
    /// );
    /// ```
    pub fn new(initial_state: S, reducer: impl Fn(&S, &A) -> S + Send + Sync + 'static) -> Self {
        Self {
            inner: Arc::new(StoreInner {
                state: RwLock::new(initial_state),
                reducer: Arc::new(reducer),
                subscribers: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Returns a clone of the current state.
    pub fn get_state(&self) -> S {
        self.inner.state.read().unwrap().clone()
    }

    /// Dispatches an action to update the state.
    ///
    /// The reducer function is called with the current state and the action,
    /// and the result becomes the new state. All subscribers are notified.
    pub fn dispatch(&self, action: A) {
        {
            let mut state = self.inner.state.write().unwrap();
            *state = (self.inner.reducer)(&state, &action);
        }

        // Notify all subscribers
        let subscribers = self.inner.subscribers.lock().unwrap();
        for sender in subscribers.iter() {
            let _ = sender.send(());
        }
    }

    /// Subscribes to state changes.
    ///
    /// Returns a function that can be called to unsubscribe.
    fn subscribe(&self, sender: UnboundedSender<()>) {
        self.inner.subscribers.lock().unwrap().push(sender);
    }
}

/// Provides a store to child components via context.
///
/// This is a convenience wrapper around `with_context` that provides the store
/// to all descendant components.
///
/// # Example
/// ```ignore
/// fn app(_props: &()) -> VNode {
///     let store = Store::new(AppState::default(), reducer);
///     with_store(store, component((), my_component))
/// }
/// ```
pub fn with_store<S, A>(store: Store<S, A>, children: VNode) -> VNode
where
    S: Clone + Send + Sync + 'static,
    A: 'static,
{
    with_context(store, children)
}

/// Selects and returns data from the store.
///
/// This hook:
/// 1. Retrieves the store from context
/// 2. Applies the selector function to get the desired data
/// 3. Subscribes to store updates so the component re-renders when state changes
///
/// # Type Parameters
/// * `S` - The state type
/// * `A` - The action type
/// * `T` - The selected value type
///
/// # Arguments
/// * `selector` - A function that extracts the desired data from the state
///
/// # Panics
/// Panics if no store of the specified type is found in the context.
///
/// # Example
/// ```ignore
/// fn counter(_props: &()) -> VNode {
///     let count = use_selector(|state: &AppState| state.count);
///     text(format!("Count: {}", count))
/// }
/// ```
pub fn use_selector<S, A, T, F>(selector: F) -> T
where
    S: Clone + Send + Sync + 'static,
    A: 'static,
    T: Clone + Send + 'static,
    F: Fn(&S) -> T + Clone + Send + 'static,
{
    let store = use_context::<Store<S, A>>()
        .expect("Store not found in context. Did you forget to use with_store?");

    // Clone selector for use in both closures
    let selector_for_init = selector.clone();

    // Create sync state for the selected value
    let value = use_sync_state({
        let store = store.clone();
        move || selector_for_init(&store.get_state())
    });

    // Subscribe to store changes
    use_effect(
        {
            let store = store.clone();
            let value = value.clone();
            move |token| async move {
                // Create a channel for this subscription
                let (tx, mut rx) = simili_react::unbounded_channel();
                store.subscribe(tx);

                // Listen for store updates
                while !token.is_cancelled() {
                    tokio::select! {
                        _ = token.cancelled() => break,
                        _ = rx.recv() => {
                            // Update the selected value
                            value.set(selector(&store.get_state()));
                        }
                    }
                }
            }
        },
        (), // Empty deps - subscribe once
    );

    value.get()
}

/// Returns the dispatch function for the store.
///
/// This hook retrieves the store from context and returns a closure
/// that can be used to dispatch actions.
///
/// # Panics
/// Panics if no store of the specified type is found in the context.
///
/// # Example
/// ```ignore
/// fn counter(_props: &()) -> VNode {
///     let dispatch = use_dispatch::<AppState, Action>();
///     
///     let on_increment = use_callback(
///         {
///             let dispatch = dispatch.clone();
///             move || dispatch(Action::Increment)
///         },
///         (),
///     );
///     
///     // ...
/// }
/// ```
pub fn use_dispatch<S, A>() -> impl Fn(A) + Clone
where
    S: Clone + Send + Sync + 'static,
    A: 'static,
{
    let store = use_context::<Store<S, A>>()
        .expect("Store not found in context. Did you forget to use with_store?");

    move |action: A| {
        store.dispatch(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default, Debug, PartialEq)]
    struct TestState {
        count: i32,
    }

    #[derive(Debug)]
    enum TestAction {
        Increment,
        Decrement,
        SetTo(i32),
    }

    fn test_reducer(state: &TestState, action: &TestAction) -> TestState {
        match action {
            TestAction::Increment => TestState {
                count: state.count + 1,
            },
            TestAction::Decrement => TestState {
                count: state.count - 1,
            },
            TestAction::SetTo(n) => TestState { count: *n },
        }
    }

    #[test]
    fn test_store_initial_state() {
        let store = Store::new(TestState { count: 42 }, test_reducer);
        assert_eq!(store.get_state().count, 42);
    }

    #[test]
    fn test_store_dispatch() {
        let store = Store::new(TestState::default(), test_reducer);

        assert_eq!(store.get_state().count, 0);

        store.dispatch(TestAction::Increment);
        assert_eq!(store.get_state().count, 1);

        store.dispatch(TestAction::Increment);
        assert_eq!(store.get_state().count, 2);

        store.dispatch(TestAction::Decrement);
        assert_eq!(store.get_state().count, 1);

        store.dispatch(TestAction::SetTo(100));
        assert_eq!(store.get_state().count, 100);
    }

    #[test]
    fn test_store_clone_shares_state() {
        let store1 = Store::new(TestState::default(), test_reducer);
        let store2 = store1.clone();

        store1.dispatch(TestAction::Increment);
        assert_eq!(store1.get_state().count, 1);
        assert_eq!(store2.get_state().count, 1);

        store2.dispatch(TestAction::Increment);
        assert_eq!(store1.get_state().count, 2);
        assert_eq!(store2.get_state().count, 2);
    }
}

