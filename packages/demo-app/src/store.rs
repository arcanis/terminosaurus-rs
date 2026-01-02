//! Redux store for the IRC chat application.

use std::sync::Arc;

/// A single chat message.
#[derive(Clone, Debug)]
pub struct Message {
    pub sender: String,
    pub content: String,
    pub timestamp: String,
}

/// A chat channel.
#[derive(Clone, Debug)]
pub struct Channel {
    pub name: String,
    pub unread: usize,
}

/// A participant in the current channel.
#[derive(Clone, Debug)]
pub struct Participant {
    pub name: String,
    pub is_op: bool,
    pub is_voice: bool,
}

/// Application state managed by the Redux store.
#[derive(Clone)]
pub struct AppState {
    /// List of available channels.
    pub channels: Vec<Channel>,
    /// Currently selected channel index.
    pub selected_channel: usize,
    /// Messages in the current channel.
    pub messages: Arc<Vec<Message>>,
    /// Participants in the current channel.
    pub participants: Vec<Participant>,
    /// Current input text (placeholder for now).
    pub input_text: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            channels: vec![
                Channel { name: "#general".to_string(), unread: 0 },
                Channel { name: "#rust".to_string(), unread: 3 },
                Channel { name: "#help".to_string(), unread: 0 },
                Channel { name: "#random".to_string(), unread: 12 },
                Channel { name: "#announcements".to_string(), unread: 1 },
            ],
            selected_channel: 0,
            messages: Arc::new(generate_sample_messages()),
            participants: vec![
                Participant { name: "alice".to_string(), is_op: true, is_voice: false },
                Participant { name: "bob".to_string(), is_op: false, is_voice: true },
                Participant { name: "charlie".to_string(), is_op: false, is_voice: false },
                Participant { name: "diana".to_string(), is_op: false, is_voice: true },
                Participant { name: "eve".to_string(), is_op: false, is_voice: false },
                Participant { name: "frank".to_string(), is_op: true, is_voice: false },
                Participant { name: "grace".to_string(), is_op: false, is_voice: false },
                Participant { name: "heidi".to_string(), is_op: false, is_voice: false },
            ],
            input_text: String::new(),
        }
    }
}

/// Generate sample messages for demonstration.
fn generate_sample_messages() -> Vec<Message> {
    let conversations = vec![
        ("alice", "Hey everyone! How's it going?"),
        ("bob", "Pretty good! Just finished a Rust project."),
        ("charlie", "Nice! What kind of project?"),
        ("bob", "A terminal UI framework called terminosaurus 🦖"),
        ("diana", "That sounds cool! Does it support colors?"),
        ("bob", "Yes! Full RGB color support and even custom render functions."),
        ("alice", "I've been looking for something like that!"),
        ("eve", "Does it work on Windows too?"),
        ("bob", "It uses crossterm under the hood, so yes!"),
        ("frank", "What about async support?"),
        ("bob", "Built on top of Tokio. Effects run as async tasks."),
        ("grace", "Any documentation yet?"),
        ("bob", "Working on it! The API is inspired by React."),
        ("heidi", "React for terminals? That's interesting."),
        ("alice", "How do you handle layout?"),
        ("bob", "We use Taffy for flexbox-style layouts."),
        ("charlie", "That's the same engine Firefox uses, right?"),
        ("bob", "Exactly! Very battle-tested."),
        ("diana", "Can you show us an example?"),
        ("bob", "Sure! This chat interface is built with it 😄"),
        ("eve", "Wait, this is the demo?"),
        ("frank", "Meta! I love it."),
        ("grace", "The scrolling is smooth too."),
        ("heidi", "How many messages can it handle?"),
        ("bob", "It virtualizes the message list, so thousands easily."),
        ("alice", "That's impressive for a terminal app."),
        ("charlie", "What about input handling?"),
        ("bob", "Mouse and keyboard events are fully supported."),
        ("diana", "Even mouse hover effects?"),
        ("bob", "Yep! The buttons have hover states."),
        ("eve", "This is really well done."),
        ("frank", "When's the 1.0 release?"),
        ("bob", "Soon™ - still polishing a few things."),
        ("grace", "I'd love to contribute!"),
        ("bob", "PRs welcome! Check out the GitHub repo."),
        ("heidi", "What's the learning curve like?"),
        ("bob", "If you know React, you'll feel right at home."),
        ("alice", "Any state management solutions?"),
        ("bob", "We have simili-redux for Redux-like state management."),
        ("charlie", "Redux in Rust? That's neat."),
        ("diana", "Does it support middleware?"),
        ("bob", "Not yet, but it's on the roadmap."),
        ("eve", "What about testing?"),
        ("bob", "There's a test renderer for unit testing components."),
        ("frank", "Sounds production-ready to me!"),
        ("grace", "I'm going to try it this weekend."),
        ("heidi", "Same here! Thanks for sharing."),
        ("alice", "This has been a great discussion."),
        ("bob", "Thanks everyone! Happy to answer more questions."),
        ("charlie", "Let's move to #rust for more technical stuff."),
        ("diana", "Good idea! See you there."),
        // More conversation
        ("alice", "Back! That was a great deep dive."),
        ("eve", "What did I miss?"),
        ("charlie", "We were discussing the internals of the layout engine."),
        ("frank", "Turns out Taffy is super efficient."),
        ("grace", "Even with thousands of nodes?"),
        ("bob", "Yeah, it uses a constraint-based approach."),
        ("heidi", "Like CSS flexbox exactly?"),
        ("bob", "Pretty close! Some minor differences."),
        ("alice", "What about grid support?"),
        ("bob", "Taffy supports CSS Grid too, but we haven't exposed it yet."),
        ("diana", "That would be amazing for dashboards!"),
        ("charlie", "Speaking of dashboards, anyone building one?"),
        ("eve", "I was thinking about a system monitor."),
        ("frank", "htop but in Rust?"),
        ("eve", "Exactly! With more customization."),
        ("grace", "You could use terminosaurus for that!"),
        ("bob", "That would be a great showcase project."),
        ("heidi", "I'd use it for sure."),
        ("alice", "Same! The built-in htop is fine but..."),
        ("charlie", "...it's not written in Rust 😄"),
        ("diana", "The most important criterion!"),
        ("eve", "Okay, I'm going to start tonight."),
        ("frank", "Keep us posted!"),
        ("grace", "Share your progress in #projects."),
        ("bob", "Looking forward to it!"),
        ("heidi", "This community is so supportive."),
        ("alice", "That's what I love about open source."),
        ("charlie", "Agreed. The Rust community especially."),
        ("diana", "Very welcoming to newcomers."),
        ("eve", "Even my dumb questions get answered 😅"),
        ("frank", "No question is dumb!"),
        ("grace", "We've all been there."),
        ("bob", "Seriously, ask away anytime."),
        ("heidi", "Okay, one more question then..."),
        ("alice", "Go for it!"),
        ("heidi", "How does the virtual rendering work?"),
        ("bob", "Great question! It's a render_fn callback."),
        ("charlie", "So you only render what's visible?"),
        ("bob", "Exactly. The callback gets row, column, and count."),
        ("diana", "And you return the characters to display?"),
        ("bob", "Yes, as RenderChar with optional colors."),
        ("eve", "That's clever. Minimal memory usage."),
        ("frank", "Perfect for long lists or logs."),
        ("grace", "Or chat messages 😄"),
        ("bob", "Precisely why we're using it here!"),
        ("heidi", "Makes total sense now. Thanks!"),
        ("alice", "This is such a cool architecture."),
        ("charlie", "Modern React patterns in the terminal."),
        ("diana", "Best of both worlds."),
    ];

    conversations
        .into_iter()
        .enumerate()
        .map(|(i, (sender, content))| {
            let hour = 14 + (i / 60);
            let minute = i % 60;
            Message {
                sender: sender.to_string(),
                content: content.to_string(),
                timestamp: format!("{:02}:{:02}", hour, minute),
            }
        })
        .collect()
}

/// Random messages that can be added by the background task.
pub const RANDOM_MESSAGES: &[(&str, &str)] = &[
    ("alice", "Anyone want to grab virtual coffee? ☕"),
    ("bob", "Just pushed a bug fix!"),
    ("charlie", "The tests are passing now 🎉"),
    ("diana", "Found an interesting article about Rust async."),
    ("eve", "My system monitor is coming along nicely!"),
    ("frank", "Who's up for code review?"),
    ("grace", "Just deployed to production!"),
    ("heidi", "Learning so much from this codebase."),
    ("alice", "The documentation is really helpful."),
    ("bob", "Thanks! Spent a lot of time on it."),
    ("charlie", "Quality docs make all the difference."),
    ("diana", "Agreed. Nothing worse than undocumented code."),
    ("eve", "Or outdated docs 😅"),
    ("frank", "We should add more examples."),
    ("grace", "I can help with that this weekend."),
    ("heidi", "Count me in too!"),
    ("alice", "Love the collaborative spirit here."),
    ("bob", "That's what makes open source great."),
    ("charlie", "Speaking of which, new PR incoming..."),
    ("diana", "Can't wait to see it!"),
    ("eve", "Is it the feature we discussed?"),
    ("frank", "Hope so! That would be huge."),
    ("grace", "The anticipation is real 😄"),
    ("heidi", "Refresh refresh refresh..."),
    ("alice", "Patience is a virtue!"),
    ("bob", "Almost done, just writing tests."),
    ("charlie", "Tests first, always!"),
    ("diana", "TDD for the win."),
    ("eve", "My coverage is at 80% now."),
    ("frank", "Nice! That's a solid number."),
    ("grace", "We should aim for 90%."),
    ("heidi", "Baby steps!"),
    ("alice", "Progress is progress."),
    ("bob", "Exactly. Every test counts."),
    ("charlie", "Prevents regressions."),
    ("diana", "Saved me so many times."),
    ("eve", "Same here. Tests are friends."),
    ("frank", "Debugging is easier too."),
    ("grace", "When you know what broke."),
    ("heidi", "Rather than guessing!"),
];

/// Actions that can be dispatched to update the state.
#[derive(Clone)]
pub enum Action {
    /// Select a different channel.
    SelectChannel(usize),
    /// Send a message (simulated).
    SendMessage,
    /// Add a message from another user (for background simulation).
    AddMessage { sender: String, content: String },
    /// Update input text (for future use).
    #[allow(dead_code)]
    SetInput(String),
}

/// Reducer function that handles state updates.
pub fn reducer(state: &AppState, action: &Action) -> AppState {
    match action {
        Action::SelectChannel(index) => {
            let mut new_state = state.clone();
            new_state.selected_channel = *index;
            // Clear unread count for selected channel
            if let Some(channel) = new_state.channels.get_mut(*index) {
                channel.unread = 0;
            }
            new_state
        }
        Action::SendMessage => {
            if state.input_text.trim().is_empty() {
                return state.clone();
            }
            let mut new_state = state.clone();
            let mut messages = (*state.messages).clone();
            messages.push(Message {
                sender: "you".to_string(),
                content: state.input_text.clone(),
                timestamp: chrono::Local::now().format("%H:%M").to_string(),
            });
            new_state.messages = Arc::new(messages);
            new_state.input_text = String::new();
            new_state
        }
        Action::AddMessage { sender, content } => {
            let mut new_state = state.clone();
            let mut messages = (*state.messages).clone();
            messages.push(Message {
                sender: sender.clone(),
                content: content.clone(),
                timestamp: chrono::Local::now().format("%H:%M").to_string(),
            });
            new_state.messages = Arc::new(messages);
            new_state
        }
        Action::SetInput(text) => {
            let mut new_state = state.clone();
            new_state.input_text = text.clone();
            new_state
        }
    }
}

