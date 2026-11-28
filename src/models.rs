pub enum UiEvent {
    Chat(String, String),
    Join(String),
    Gift(String, String),
    Follow(String),
    System(String),
}