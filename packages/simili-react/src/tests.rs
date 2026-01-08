use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;

use crate::test_renderer::{CmpDivProps, Op, TestRenderer};
use crate::{
    component, div, empty, text, use_callback, use_context, use_effect, use_state, use_sync_state,
    with_context, App, DivProps, KeyModifiers, MouseButton, MouseEvent, State, SyncState, VChild,
};

/// Helper to create a dummy MouseEvent for testing callbacks.
fn dummy_mouse_event() -> MouseEvent {
    MouseEvent::new(0, 0, MouseButton::Left, KeyModifiers::NONE)
}

#[test]
fn test_simple_text() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    app.render(&mut renderer, text("Hello, World!"));

    assert_eq!(
        renderer.take(),
        vec![Op::CreateText {
            id: 1,
            content: "Hello, World!".to_string(),
        }]
    );
}

#[test]
fn test_text_update() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    app.render(&mut renderer, text("Hello"));
    renderer.take(); // Discard initial render operations

    app.render(&mut renderer, text("World"));

    assert_eq!(
        renderer.take(),
        vec![Op::UpdateText {
            node_id: 1,
            content: "World".to_string(),
        }]
    );
}

#[test]
fn test_div_with_children() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    app.render(
        &mut renderer,
        div(
            DivProps::default(),
            vec![text("Child 1").into(), text("Child 2").into()],
        ),
    );

    // Children are created first, then positioned in a second pass
    assert_eq!(
        renderer.take(),
        vec![
            Op::CreateDiv {
                id: 1,
                props: CmpDivProps::default(),
            },
            Op::CreateText {
                id: 2,
                content: "Child 1".to_string(),
            },
            Op::CreateText {
                id: 3,
                content: "Child 2".to_string(),
            },
            // Positioning pass (reverse order): append 3, then insert 2 before 3
            Op::AppendChild {
                parent_id: 1,
                child_id: 3,
            },
            Op::InsertBefore {
                parent_id: 1,
                new_child_id: 2,
                next_child_id: 3,
            },
        ]
    );
}

#[test]
fn test_use_state() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    fn counter_component(_props: &()) -> crate::VNode {
        let count = use_state(|| 0);
        text(format!("Count: {}", count.get()))
    }

    app.render(&mut renderer, component((), counter_component));

    assert_eq!(
        renderer.take(),
        vec![
            Op::CreateText {
                id: 1,
                content: "Count: 0".to_string(),
            },
            Op::AppendChild {
                parent_id: 0,
                child_id: 1,
            },
        ]
    );
}

#[test]
fn test_keyed_children() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    // Initial render with keys: [a, b, c] -> node IDs [2, 3, 4]
    app.render(
        &mut renderer,
        div(
            DivProps::default(),
            vec![
                VChild::with_key("a", text("A")),
                VChild::with_key("b", text("B")),
                VChild::with_key("c", text("C")),
            ],
        ),
    );

    renderer.take(); // Discard initial render operations

    // Reorder children to [c, a, b]
    // Using "last placed index" algorithm:
    // - c (old_idx=2): 2 >= 0, stays in place, last_placed=2
    // - a (old_idx=0): 0 < 2, needs move
    // - b (old_idx=1): 1 < 2, needs move
    // Operations (reverse order): append b(3), insert a(2) before b(3)
    // DOM: [2,3,4] -> [2,4,3] -> [4,2,3] = [c,a,b] ✓
    app.render(
        &mut renderer,
        div(
            DivProps::default(),
            vec![
                VChild::with_key("c", text("C")),
                VChild::with_key("a", text("A")),
                VChild::with_key("b", text("B")),
            ],
        ),
    );

    // With proper key handling, nodes are reused (no create_text) but repositioned
    // No UpdateDiv since props didn't change
    assert_eq!(
        renderer.take(),
        vec![
            // Reposition operations only
            Op::AppendChild {
                parent_id: 1,
                child_id: 3, // b moves to end
            },
            Op::InsertBefore {
                parent_id: 1,
                new_child_id: 2, // a moves before b
                next_child_id: 3,
            },
        ]
    );
}

#[test]
fn test_state_update_triggers_rerender() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    thread_local! {
        static SAVED_STATE: RefCell<Option<State<i32>>> = const { RefCell::new(None) };
    }

    fn counter_component(_props: &()) -> crate::VNode {
        let count = use_state(|| 0);
        SAVED_STATE.with(|s| {
            *s.borrow_mut() = Some(count.clone());
        });
        text(format!("Count: {}", count.get()))
    }

    app.render(&mut renderer, component((), counter_component));
    renderer.take(); // Discard initial render operations

    // Update state
    SAVED_STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.set(42);
        }
    });

    assert!(app.has_pending_updates());

    app.render(&mut renderer, component((), counter_component));

    assert_eq!(
        renderer.take(),
        vec![Op::UpdateText {
            node_id: 1,
            content: "Count: 42".to_string(),
        }]
    );
}

#[test]
fn test_callback_on_click() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    thread_local! {
        static CLICK_COUNT: RefCell<i32> = const { RefCell::new(0) };
    }

    fn clickable_component(_props: &()) -> crate::VNode {
        let count = use_state(|| 0);

        // State<T> captures a snapshot of the value at render time.
        // To have the callback see updated values, we must list count.get() as a dependency.
        // This recreates the callback when count changes.
        let on_click = use_callback(
            {
                let count = count.clone();
                move |_: &MouseEvent| {
                    CLICK_COUNT.with(|c| *c.borrow_mut() += 1);
                    count.update(|n| n + 1);
                }
            },
            count.get(), // callback is recreated when count changes
        );

        div(
            DivProps {
                id: Some("my-button".to_string()),
                on_click: Some(on_click),
                ..Default::default()
            },
            vec![text(format!("Clicked {} times", count.get())).into()],
        )
    }

    // Initial render
    app.render(&mut renderer, component((), clickable_component));
    renderer.take(); // Discard initial render

    // Verify initial state
    CLICK_COUNT.with(|c| assert_eq!(*c.borrow(), 0));

    // Simulate click by finding the div and calling its on_click handler
    let div_data = renderer.div_by_id("my-button").expect("div should exist");
    div_data.on_click().expect("on_click should be set").call(&dummy_mouse_event());

    // Verify click was registered
    CLICK_COUNT.with(|c| assert_eq!(*c.borrow(), 1));

    // Re-render to see the updated state
    assert!(app.has_pending_updates());
    app.render(&mut renderer, component((), clickable_component));

    // Callback was recreated (deps changed from 0 to 1), so div is updated
    assert_eq!(
        renderer.take(),
        vec![
            Op::UpdateDiv {
                node_id: 1,
                props: CmpDivProps {
                    id: Some("my-button".to_string()),
                    has_on_click: true,
                    ..Default::default()
                },
            },
            Op::UpdateText {
                node_id: 2,
                content: "Clicked 1 times".to_string(),
            },
        ]
    );

    // Click again
    let div_data = renderer.div_by_id("my-button").expect("div should exist");
    div_data.on_click().expect("on_click should be set").call(&dummy_mouse_event());

    CLICK_COUNT.with(|c| assert_eq!(*c.borrow(), 2));

    app.render(&mut renderer, component((), clickable_component));

    // Callback was recreated again (deps changed from 1 to 2)
    assert_eq!(
        renderer.take(),
        vec![
            Op::UpdateDiv {
                node_id: 1,
                props: CmpDivProps {
                    id: Some("my-button".to_string()),
                    has_on_click: true,
                    ..Default::default()
                },
            },
            Op::UpdateText {
                node_id: 2,
                content: "Clicked 2 times".to_string(),
            },
        ]
    );
}

#[test]
fn test_callback_with_omitted_dependencies() {
    // This test demonstrates the "stale closure" problem that occurs when
    // dependencies are omitted from use_callback. With proper React-like
    // snapshot semantics, the callback sees the value at the time it was created.

    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    fn my_component(_props: &()) -> crate::VNode {
        let candidate_value = use_state(|| 0);
        let committed_value = use_state(|| 0);

        // This callback has empty deps, so it's never recreated.
        // It captures candidate_value with snapshot=0 on first render.
        let increase = use_callback({
            let candidate_value = candidate_value.clone();
            move |_: &MouseEvent| candidate_value.update(|n| n + 1)
        }, ());

        // This callback also has empty deps.
        // It captures candidate_value with snapshot=0, so .get() always returns 0.
        // This is the "stale closure" problem - it will always commit 0, not the current value!
        let commit = use_callback({
            let candidate_value = candidate_value.clone();
            let committed_value = committed_value.clone();

            move |_: &MouseEvent| committed_value.set(candidate_value.get())
        }, ());

        div (
            DivProps::default(),
            vec![
                div(DivProps {
                    id: Some("increase-btn".to_string()),
                    on_click: Some(increase),
                    ..Default::default()
                }, vec![]).into(),
                div(DivProps {
                    id: Some("commit-btn".to_string()),
                    on_click: Some(commit),
                    ..Default::default()
                }, vec![]).into(),
                text(format!("Candidate: {}", candidate_value.get())).into(),
                text(format!("Committed: {}", committed_value.get())).into(),
            ],
        )
    }

    app.render(&mut renderer, component((), my_component));
    
    assert_eq!(renderer.take(), vec![
        Op::CreateDiv {
            id: 1,
            props: CmpDivProps::default(),
        },
        Op::AppendChild {
            parent_id: 0,
            child_id: 1,
        },
        Op::CreateDiv {
            id: 2,
            props: CmpDivProps {
                id: Some("increase-btn".to_string()),
                has_on_click: true,
                ..Default::default()
            },
        },
        Op::CreateDiv {
            id: 3,
            props: CmpDivProps {
                id: Some("commit-btn".to_string()),
                has_on_click: true,
                ..Default::default()
            },
        },
        Op::CreateText {
            id: 4,
            content: "Candidate: 0".to_string(),
        },
        Op::CreateText {
            id: 5,
            content: "Committed: 0".to_string(),
        },
        Op::AppendChild {
            parent_id: 1,
            child_id: 5,
        },
        Op::InsertBefore {
            parent_id: 1,
            new_child_id: 4,
            next_child_id: 5,
        },
        Op::InsertBefore {
            parent_id: 1,
            new_child_id: 3,
            next_child_id: 4,
        },
        Op::InsertBefore {
            parent_id: 1,
            new_child_id: 2,
            next_child_id: 3,
        },
    ]);

    // Click increase - this uses the stale callback which has snapshot=0,
    // so it does update(|0| 1), setting the state to 1.
    let div_data = renderer.div_by_id("increase-btn").expect("div should exist");
    div_data.on_click().expect("on_click should be set").call(&dummy_mouse_event());

    // Re-render
    app.render(&mut renderer, component((), my_component));

    assert_eq!(
        renderer.take(),
        vec![
            Op::UpdateText {
                node_id: 4,
                content: "Candidate: 1".to_string(),
            },
        ]
    );

    // Now click commit - but the commit callback has a STALE candidate_value!
    // It was created on the first render when candidate_value.snapshot was 0.
    // So candidate_value.get() returns 0, and we commit 0, not 1.
    let commit_div_data = renderer.div_by_id("commit-btn").expect("div should exist");
    commit_div_data.on_click().expect("on_click should be set").call(&dummy_mouse_event());

    // Re-render after clicking commit
    // The callback saw candidate_value.get() = 0 (stale snapshot), not 1!
    // committed_value was already 0, so setting it to 0 causes no visible change.
    app.render(&mut renderer, component((), my_component));

    // No operations! The state didn't actually change (0 -> 0)
    assert_eq!(renderer.take(), vec![]);
}

#[test]
fn test_callback_with_dependencies() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    fn my_component(_props: &()) -> crate::VNode {
        let candidate_value = use_state(|| 0);
        let committed_value = use_state(|| 0);

        let increase = use_callback({
            let candidate_value = candidate_value.clone();
            move |_: &MouseEvent| candidate_value.update(|n| n + 1)
        }, ());

        let commit = use_callback({
            let candidate_value = candidate_value.clone();
            let committed_value = committed_value.clone();

            move |_: &MouseEvent| committed_value.set(candidate_value.get())
        }, [candidate_value.get()]);

        div (
            DivProps::default(),
            vec![
                div(DivProps {
                    id: Some("increase-btn".to_string()),
                    on_click: Some(increase),
                    ..Default::default()
                }, vec![]).into(),
                div(DivProps {
                    id: Some("commit-btn".to_string()),
                    on_click: Some(commit),
                    ..Default::default()
                }, vec![]).into(),
                text(format!("Candidate: {}", candidate_value.get())).into(),
                text(format!("Committed: {}", committed_value.get())).into(),
            ],
        )
    }

    app.render(&mut renderer, component((), my_component));

    assert_eq!(renderer.take(), vec![
        Op::CreateDiv {
            id: 1,
            props: CmpDivProps::default(),
        },
        Op::AppendChild {
            parent_id: 0,
            child_id: 1,
        },
        Op::CreateDiv {
            id: 2,
            props: CmpDivProps {
                id: Some("increase-btn".to_string()),
                has_on_click: true,
                ..Default::default()
            },
        },
        Op::CreateDiv {
            id: 3,
            props: CmpDivProps {
                id: Some("commit-btn".to_string()),
                has_on_click: true,
                ..Default::default()
            },
        },
        Op::CreateText {
            id: 4,
            content: "Candidate: 0".to_string(),
        },
        Op::CreateText {
            id: 5,
            content: "Committed: 0".to_string(),
        },
        Op::AppendChild {
            parent_id: 1,
            child_id: 5,
        },
        Op::InsertBefore {
            parent_id: 1,
            new_child_id: 4,
            next_child_id: 5,
        },
        Op::InsertBefore {
            parent_id: 1,
            new_child_id: 3,
            next_child_id: 4,
        },
        Op::InsertBefore {
            parent_id: 1,
            new_child_id: 2,
            next_child_id: 3,
        },
    ]);

    let div_data = renderer.div_by_id("increase-btn").expect("div should exist");
    div_data.on_click().expect("on_click should be set").call(&dummy_mouse_event());

    // Re-render - commit callback is recreated because its dep (candidate_value) changed
    app.render(&mut renderer, component((), my_component));

    assert_eq!(
        renderer.take(),
        vec![
            // commit-btn callback changed because its dependency changed
            Op::UpdateDiv {
                node_id: 3,
                props: CmpDivProps {
                    id: Some("commit-btn".to_string()),
                    class: None,
                    style: Default::default(),
                    has_on_click: true,
                    has_on_mouse_enter: false,
                    has_on_mouse_leave: false,
                    has_render_fn: false,
                },
            },
            Op::UpdateText {
                node_id: 4,
                content: "Candidate: 1".to_string(),
            },
        ]
    );

    let commit_div_data = renderer.div_by_id("commit-btn").expect("div should exist");
    commit_div_data.on_click().expect("on_click should be set").call(&dummy_mouse_event());

    // Re-render after clicking commit
    app.render(&mut renderer, component((), my_component));

    assert_eq!(renderer.take(), vec![
        Op::UpdateText {
            node_id: 5,
            content: "Committed: 1".to_string(),
        },
    ]);
}

#[tokio::test]
async fn test_use_sync_state() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    thread_local! {
        static SAVED_STATE: RefCell<Option<SyncState<i32>>> = const { RefCell::new(None) };
    }

    fn counter_component(_props: &()) -> crate::VNode {
        let count = use_sync_state(|| 0);
        SAVED_STATE.with(|s| {
            *s.borrow_mut() = Some(count.clone());
        });
        text(format!("Count: {}", count.get()))
    }

    app.render(&mut renderer, component((), counter_component));
    renderer.take(); // Discard initial render operations

    // Update state from main thread (simulating what a background thread would do)
    SAVED_STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.set(42);
        }
    });

    assert!(app.has_pending_updates());

    app.render(&mut renderer, component((), counter_component));

    assert_eq!(
        renderer.take(),
        vec![Op::UpdateText {
            node_id: 1,
            content: "Count: 42".to_string(),
        }]
    );
}

// ============================================================================
// Effect Tests
// ============================================================================

#[tokio::test]
async fn test_use_effect_runs_once() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    static EFFECT_COUNT: AtomicI32 = AtomicI32::new(0);

    fn effect_component(_props: &()) -> crate::VNode {
        use_effect(
            |_token| async {
                EFFECT_COUNT.fetch_add(1, Ordering::SeqCst);
            },
            (), // empty deps - effect runs once
        );
        text("Effect test")
    }

    // Initial render - effect should run
    app.render(&mut renderer, component((), effect_component));
    
    // Give the effect time to run
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    assert_eq!(EFFECT_COUNT.load(Ordering::SeqCst), 1);

    // Re-render - effect should NOT run again (same deps)
    app.render(&mut renderer, component((), effect_component));
    
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    assert_eq!(EFFECT_COUNT.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn test_use_effect_reruns_on_dep_change() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    static EFFECT_VALUE: AtomicI32 = AtomicI32::new(0);

    thread_local! {
        static SAVED_STATE: RefCell<Option<State<i32>>> = const { RefCell::new(None) };
    }

    fn effect_component(_props: &()) -> crate::VNode {
        let dep = use_state(|| 1);
        
        SAVED_STATE.with(|s| {
            *s.borrow_mut() = Some(dep.clone());
        });
        
        use_effect(
            {
                let value = dep.get();
                move |_token| async move {
                    EFFECT_VALUE.store(value, Ordering::SeqCst);
                }
            },
            dep.get(), // effect reruns when dep changes
        );
        
        text(format!("Dep: {}", dep.get()))
    }

    // Initial render - effect should run with dep=1
    app.render(&mut renderer, component((), effect_component));
    
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    assert_eq!(EFFECT_VALUE.load(Ordering::SeqCst), 1);

    // Update dep to 2
    SAVED_STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.set(2);
        }
    });

    // Re-render - effect should run again with new dep value
    app.render(&mut renderer, component((), effect_component));
    
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    assert_eq!(EFFECT_VALUE.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn test_sync_state_from_background_thread() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    // Use an Arc to share between threads for verification
    let effect_completed = Arc::new(AtomicI32::new(0));
    let effect_completed_clone = effect_completed.clone();

    thread_local! {
        static SAVED_STATE: RefCell<Option<SyncState<i32>>> = const { RefCell::new(None) };
    }

    fn timer_component(_props: &()) -> crate::VNode {
        let count = use_sync_state(|| 0);

        SAVED_STATE.with(|s| {
            *s.borrow_mut() = Some(count.clone());
        });

        use_effect(
            {
                let count = count.clone();
                move |_token| async move {
                    // Simulate a timer that updates state
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    count.set(100);
                }
            },
            (), // run once
        );

        text(format!("Count: {}", count.get()))
    }

    // Initial render
    app.render(&mut renderer, component((), timer_component));

    assert_eq!(
        renderer.take(),
        vec![
            Op::CreateText {
                id: 1,
                content: "Count: 0".to_string(),
            },
            Op::AppendChild {
                parent_id: 0,
                child_id: 1,
            },
        ]
    );

    // Wait for the effect to complete and trigger update
    tokio::time::sleep(Duration::from_millis(50)).await;

    // The background thread should have updated the state
    assert!(app.has_pending_updates());

    // Re-render to see the change
    app.render(&mut renderer, component((), timer_component));

    assert_eq!(
        renderer.take(),
        vec![Op::UpdateText {
            node_id: 1,
            content: "Count: 100".to_string(),
        }]
    );

    effect_completed_clone.store(1, Ordering::SeqCst);
}

#[tokio::test]
async fn test_effect_cleanup_on_dep_change() {
    // Test that effects are properly cancelled when dependencies change
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    // Track how many effects are running and how many were cancelled
    static RUNNING_EFFECTS: AtomicI32 = AtomicI32::new(0);
    static CANCELLED_EFFECTS: AtomicI32 = AtomicI32::new(0);

    thread_local! {
        static SAVED_STATE: RefCell<Option<State<i32>>> = const { RefCell::new(None) };
    }

    fn effect_component(_props: &()) -> crate::VNode {
        let dep = use_state(|| 1);
        
        SAVED_STATE.with(|s| {
            *s.borrow_mut() = Some(dep.clone());
        });
        
        use_effect(
            move |token| async move {
                RUNNING_EFFECTS.fetch_add(1, Ordering::SeqCst);
                
                // Simulate a long-running effect that checks for cancellation
                while !token.is_cancelled() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                
                // Effect was cancelled - record this
                CANCELLED_EFFECTS.fetch_add(1, Ordering::SeqCst);
                RUNNING_EFFECTS.fetch_sub(1, Ordering::SeqCst);
            },
            dep.get(),
        );
        
        text(format!("Dep: {}", dep.get()))
    }

    // Initial render - first effect starts
    app.render(&mut renderer, component((), effect_component));
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    assert_eq!(RUNNING_EFFECTS.load(Ordering::SeqCst), 1);
    assert_eq!(CANCELLED_EFFECTS.load(Ordering::SeqCst), 0);

    // Change deps - should cancel first effect and start new one
    SAVED_STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.set(2);
        }
    });
    
    app.render(&mut renderer, component((), effect_component));
    
    // Wait for the first effect to notice it was cancelled and clean up
    tokio::time::sleep(Duration::from_millis(100)).await;
    
    // First effect should have been cancelled, second should be running
    assert_eq!(CANCELLED_EFFECTS.load(Ordering::SeqCst), 1);
    assert_eq!(RUNNING_EFFECTS.load(Ordering::SeqCst), 1);

    // Change deps again
    SAVED_STATE.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.set(3);
        }
    });
    
    app.render(&mut renderer, component((), effect_component));
    tokio::time::sleep(Duration::from_millis(100)).await;
    
    // Two effects should have been cancelled now
    assert_eq!(CANCELLED_EFFECTS.load(Ordering::SeqCst), 2);
    assert_eq!(RUNNING_EFFECTS.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn test_effect_cleanup_on_component_unmount() {
    // Test that effects are properly cancelled when their component is removed
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    static EFFECT_CANCELLED: AtomicBool = AtomicBool::new(false);
    static EFFECT_STARTED: AtomicBool = AtomicBool::new(false);

    thread_local! {
        static SHOW_CHILD: RefCell<Option<State<bool>>> = const { RefCell::new(None) };
    }

    fn child_component(_props: &()) -> crate::VNode {
        use_effect(
            |token| async move {
                EFFECT_STARTED.store(true, Ordering::SeqCst);
                
                while !token.is_cancelled() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                
                EFFECT_CANCELLED.store(true, Ordering::SeqCst);
            },
            (),
        );
        
        text("Child")
    }

    fn parent_component(_props: &()) -> crate::VNode {
        let show_child = use_state(|| true);
        
        SHOW_CHILD.with(|s| {
            *s.borrow_mut() = Some(show_child.clone());
        });
        
        if show_child.get() {
            component((), child_component)
        } else {
            empty()
        }
    }

    // Initial render - child is shown, effect starts
    app.render(&mut renderer, component((), parent_component));
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    assert!(EFFECT_STARTED.load(Ordering::SeqCst));
    assert!(!EFFECT_CANCELLED.load(Ordering::SeqCst));

    // Hide the child component
    SHOW_CHILD.with(|s| {
        if let Some(state) = s.borrow().as_ref() {
            state.set(false);
        }
    });
    
    app.render(&mut renderer, component((), parent_component));
    
    // Wait for the effect to notice it was cancelled
    tokio::time::sleep(Duration::from_millis(100)).await;
    
    // Effect should have been cancelled when component was unmounted
    assert!(EFFECT_CANCELLED.load(Ordering::SeqCst));
}

#[tokio::test]
async fn test_cancellation_token_is_initially_not_cancelled() {
    // Verify that CancellationToken starts as not cancelled
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    static INITIAL_CANCELLED_STATE: AtomicBool = AtomicBool::new(true); // Start true, should become false

    fn test_component(_props: &()) -> crate::VNode {
        use_effect(
            |token| async move {
                INITIAL_CANCELLED_STATE.store(token.is_cancelled(), Ordering::SeqCst);
            },
            (),
        );
        
        text("Test")
    }

    app.render(&mut renderer, component((), test_component));
    tokio::time::sleep(Duration::from_millis(50)).await;
    
    // Token should have been not cancelled when effect started
    assert!(!INITIAL_CANCELLED_STATE.load(Ordering::SeqCst));
}

// ============================================================================
// Context Tests
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
struct TestTheme {
    color: String,
}

#[test]
fn test_use_context_basic() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    fn themed_component(_props: &()) -> crate::VNode {
        let theme = use_context::<TestTheme>().expect("Theme should be provided");
        text(format!("Color: {}", theme.color))
    }

    fn app_component(_props: &()) -> crate::VNode {
        with_context(
            TestTheme { color: "blue".to_string() },
            component((), themed_component),
        )
    }

    app.render(&mut renderer, component((), app_component));

    assert_eq!(
        renderer.take(),
        vec![
            Op::CreateText {
                id: 1,
                content: "Color: blue".to_string(),
            },
            Op::AppendChild {
                parent_id: 0,
                child_id: 1,
            },
        ]
    );
}

#[test]
fn test_use_context_returns_none_when_not_provided() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    fn no_context_component(_props: &()) -> crate::VNode {
        let theme = use_context::<TestTheme>();
        match theme {
            Some(t) => text(format!("Color: {}", t.color)),
            None => text("No theme"),
        }
    }

    app.render(&mut renderer, component((), no_context_component));

    assert_eq!(
        renderer.take(),
        vec![
            Op::CreateText {
                id: 1,
                content: "No theme".to_string(),
            },
            Op::AppendChild {
                parent_id: 0,
                child_id: 1,
            },
        ]
    );
}

#[test]
fn test_nested_context_providers() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    fn themed_component(_props: &()) -> crate::VNode {
        let theme = use_context::<TestTheme>().expect("Theme should be provided");
        text(format!("Color: {}", theme.color))
    }

    fn inner_provider(_props: &()) -> crate::VNode {
        // This inner provider shadows the outer one
        with_context(
            TestTheme { color: "red".to_string() },
            component((), themed_component),
        )
    }

    fn app_component(_props: &()) -> crate::VNode {
        with_context(
            TestTheme { color: "blue".to_string() },
            div(
                DivProps::default(),
                vec![
                    // This should see "blue"
                    VChild::new(component((), themed_component)),
                    // This should see "red" (shadowed)
                    VChild::new(component((), inner_provider)),
                ],
            ),
        )
    }

    app.render(&mut renderer, component((), app_component));

    let ops = renderer.take();
    
    // First themed_component sees "blue"
    assert!(ops.iter().any(|op| matches!(
        op,
        Op::CreateText { content, .. } if content == "Color: blue"
    )));
    
    // Second themed_component (inside inner_provider) sees "red"
    assert!(ops.iter().any(|op| matches!(
        op,
        Op::CreateText { content, .. } if content == "Color: red"
    )));
}

#[derive(Clone, Debug, PartialEq)]
struct CounterContext {
    value: i32,
}

#[test]
fn test_multiple_context_types() {
    let mut renderer = TestRenderer::new();
    let mut app = App::new(0);

    fn display_component(_props: &()) -> crate::VNode {
        let theme = use_context::<TestTheme>().expect("Theme should be provided");
        let counter = use_context::<CounterContext>().expect("Counter should be provided");
        text(format!("{}: {}", theme.color, counter.value))
    }

    fn app_component(_props: &()) -> crate::VNode {
        with_context(
            TestTheme { color: "green".to_string() },
            with_context(
                CounterContext { value: 42 },
                component((), display_component),
            ),
        )
    }

    app.render(&mut renderer, component((), app_component));

    assert_eq!(
        renderer.take(),
        vec![
            Op::CreateText {
                id: 1,
                content: "green: 42".to_string(),
            },
            Op::AppendChild {
                parent_id: 0,
                child_id: 1,
            },
        ]
    );
}
