use crate::database::{db, repo};
use crate::email::model::{
    Account, AttachmentMeta, Contact, Draft, DraftAttachment, Identity, Mailbox, Message, SearchHit,
};
use crate::settings::{AppSettings, ThemeMode};
use crate::sync::{SyncEngine, SyncReport};
use crate::ui::theme::{self, Palette};
use iced::widget::text_editor;
use iced::{Task, Theme};
use sqlx::SqlitePool;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum View {
    UnifiedInbox,
    Mailbox(String),
    Starred,
    Search,
    Drafts,
    Outbox,
    Settings,
    AddAccount,
    Contacts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposeMode {
    New,
    Reply,
    ReplyAll,
    Forward,
    Draft,
}

#[derive(Debug, Clone)]
pub struct ComposerState {
    pub visible: bool,
    pub mode: ComposeMode,
    pub draft_id: Option<String>,
    pub account_id: String,
    pub identity_id: Option<String>,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub html_mode: bool,
    pub attachments: Vec<DraftAttachment>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub dirty: bool,
}

impl Default for ComposerState {
    fn default() -> Self {
        Self {
            visible: false,
            mode: ComposeMode::New,
            draft_id: None,
            account_id: String::new(),
            identity_id: None,
            to: String::new(),
            cc: String::new(),
            bcc: String::new(),
            subject: String::new(),
            body: String::new(),
            html_mode: false,
            attachments: vec![],
            in_reply_to: None,
            references: vec![],
            dirty: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AccountForm {
    pub email: String,
    pub display_name: String,
    pub provider: Option<String>, // preset name
    pub protocol: String,
    pub incoming_host: String,
    pub incoming_port: String,
    pub incoming_tls: String,
    pub outgoing_host: String,
    pub outgoing_port: String,
    pub outgoing_tls: String,
    pub username: String,
    pub auth_method: String,
    pub oauth_client_id: String,
    pub password: String,
    pub jmap_token: String,
}

impl Default for AccountForm {
    fn default() -> Self {
        Self {
            email: String::new(),
            display_name: String::new(),
            provider: None,
            protocol: "imap".into(),
            incoming_host: String::new(),
            incoming_port: "993".into(),
            incoming_tls: "implicit".into(),
            outgoing_host: String::new(),
            outgoing_port: "465".into(),
            outgoing_tls: "implicit".into(),
            username: String::new(),
            auth_method: "password".into(),
            oauth_client_id: String::new(),
            password: String::new(),
            jmap_token: String::new(),
        }
    }
}

#[allow(clippy::type_complexity)]
#[derive(Clone, Debug)]
pub enum Msg {
    Init,
    Tick,
    BootDone(
        Result<
            (
                Vec<Account>,
                Vec<Mailbox>,
                Vec<Draft>,
                Vec<repo::OutboxItem>,
                Vec<Contact>,
            ),
            String,
        >,
    ),

    // Data
    AccountsLoaded(Result<Vec<Account>, String>),
    MailboxesLoaded(Result<Vec<Mailbox>, String>),
    MessagesLoaded(Result<Vec<Message>, String>),
    MessageOpened(Result<(Message, Vec<AttachmentMeta>), String>),
    ThreadLoaded(Result<Vec<Message>, String>),
    SearchDone(Result<Vec<SearchHit>, String>),
    ContactsLoaded(Result<Vec<Contact>, String>),
    DraftsLoaded(Result<Vec<Draft>, String>),
    OutboxLoaded(Result<Vec<repo::OutboxItem>, String>),
    IdentitiesLoaded(Result<Vec<Identity>, String>),
    SyncFinished(Vec<SyncReport>),
    ActionDone(Result<String, String>),
    Status(String),

    // Navigation
    Select(View),
    SelectMessage(String),
    ClearSelection,

    // Message actions
    ToggleRead(String, bool),
    ToggleStar(String, bool),
    TrashMessage(String),
    DeleteMessage(String),
    ArchiveMessage(String),
    MoveToFolder(String, String), // message id, mailbox id
    OpenAttachment(String),       // attachment id
    OpenLink(String),
    LoadRemoteImages,

    // Compose
    ComposeNew,
    ComposeReply {
        reply_all: bool,
    },
    ComposeForward,
    ComposeDraft(String),
    ComposerField {
        field: ComposeField,
        value: String,
    },
    ComposerSend,
    ComposerSaveDraft,
    ComposerClose,
    ComposerAddFiles(Vec<std::path::PathBuf>),
    ComposerRemoveAttachment(usize),
    ComposerSent(Result<(), String>),
    ComposerEdit(text_editor::Action),
    ComposerToggleHtml,
    ComposerIdentity(String),
    PickAttachments,
    DraftOpened(Draft),

    // Settings
    SetTheme(ThemeMode),
    SetAccent(String),
    SetFontSize(u16),
    ToggleSetting(&'static str, bool),
    SetTextSetting(&'static str, String),
    SetSyncInterval(u64),

    // Accounts
    AccountFormField {
        field: &'static str,
        value: String,
    },
    AccountProviderSelected(String),
    AccountSubmit,
    AccountRemove(String),
    AccountTest(String),
    OAuthBegin {
        provider: String,
        account_id: String,
    },
    OAuthComplete(Result<String, String>),

    // Search
    SearchQueryChanged(String),
    SearchSubmit,
}

#[derive(Debug, Clone, Copy)]
pub enum ComposeField {
    To,
    Cc,
    Bcc,
    Subject,
    Body,
}

pub struct StrikerApp {
    pub pool: SqlitePool,
    pub engine: Arc<SyncEngine>,
    pub settings: AppSettings,
    pub system_dark: bool,

    pub view: View,
    pub accounts: Vec<Account>,
    pub mailboxes: Vec<Mailbox>,
    pub messages: Vec<Message>,
    pub selected_message: Option<Message>,
    pub thread: Vec<Message>,
    pub attachments: Vec<AttachmentMeta>,
    pub remote_images_blocked: Vec<String>,

    pub search_query: String,
    pub search_results: Vec<SearchHit>,
    pub drafts: Vec<Draft>,
    pub outbox: Vec<repo::OutboxItem>,
    pub contacts: Vec<Contact>,

    pub composer: ComposerState,
    pub body_editor: text_editor::Content,
    pub identities: Vec<Identity>,
    pub account_form: AccountForm,
    pub settings_dirty: bool,

    pub status: String,
    pub syncing: bool,
    pub last_sync: Option<String>,
}

pub fn run() -> iced::Result {
    iced::application("Striker", StrikerApp::update, StrikerApp::view)
        .subscription(StrikerApp::subscription)
        .window_size(iced::Size::new(1280.0, 800.0))
        .theme(|s: &StrikerApp| {
            let dark = match s.settings.theme {
                ThemeMode::Dark => true,
                ThemeMode::Light => false,
                ThemeMode::System => s.system_dark,
            };
            if dark {
                Theme::Dark
            } else {
                Theme::Light
            }
        })
        .run_with(StrikerApp::init)
}

impl StrikerApp {
    pub fn init() -> (Self, Task<Msg>) {
        let settings = AppSettings::load();
        let pool = db::lazy_pool()
            .unwrap_or_else(|_| SqlitePool::connect_lazy("sqlite::memory:").expect("memory pool"));
        let engine = Arc::new(SyncEngine::new(
            pool.clone(),
            Arc::new(tokio::sync::RwLock::new(settings.clone())),
        ));
        let boot_pool = pool.clone();
        let boot = async move {
            let pool = boot_pool;
            // Apply migrations, then load initial data.
            sqlx::migrate!("./migrations")
                .run(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let accounts = repo::list_accounts(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let mailboxes = repo::list_all_mailboxes(&pool)
                .await
                .map_err(|e| e.to_string())?;
            let drafts = repo::list_drafts(&pool, None)
                .await
                .map_err(|e| e.to_string())?;
            let outbox = repo::list_outbox_items(&pool, None)
                .await
                .map_err(|e| e.to_string())?;
            let contacts = repo::search_contacts(&pool, "", 500)
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>((accounts, mailboxes, drafts, outbox, contacts))
        };
        (
            Self {
                pool,
                engine,
                settings,
                system_dark: true,
                view: View::UnifiedInbox,
                accounts: vec![],
                mailboxes: vec![],
                messages: vec![],
                selected_message: None,
                thread: vec![],
                attachments: vec![],
                remote_images_blocked: vec![],
                search_query: String::new(),
                search_results: vec![],
                drafts: vec![],
                outbox: vec![],
                contacts: vec![],
                composer: ComposerState::default(),
                body_editor: text_editor::Content::new(),
                identities: vec![],
                account_form: AccountForm::default(),
                settings_dirty: false,
                status: "Starting…".into(),
                syncing: false,
                last_sync: None,
            },
            Task::perform(boot, Msg::BootDone),
        )
    }

    fn subscription(&self) -> iced::Subscription<Msg> {
        let sync_secs = self.settings.sync_interval_secs.max(30);
        iced::time::every(Duration::from_secs(sync_secs)).map(|_| Msg::Tick)
    }

    pub fn palette(&self) -> Palette {
        theme::palette(&self.settings, self.system_dark)
    }
}
