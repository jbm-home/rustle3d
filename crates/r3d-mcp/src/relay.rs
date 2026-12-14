//! The agent's side of attached mode (docs/specs/09-mcp-connector.md):
//! `r3d mcp --attach`, an MCP server over stdio that passes the tool calls
//! on to the app.
//!
//! It lives as long as the agent wants, whether the app is open or not: it
//! introduces itself and lists the tools on its own, connects to the app
//! when it starts and again at a call that finds no connection (the app
//! opened later, or restarted with a new port and token), and answers a
//! call that cannot reach the app with a tool error saying what to do.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use r3d_core::{Localizable, Message};
use rmcp::model::{
    CallToolRequest, CallToolRequestParams, CallToolResponse, ListToolsResult,
    PaginatedRequestParams, ProgressNotificationParam, ProgressToken, ServerConfig, ServerResult,
    Tool,
};
use rmcp::service::{
    NotificationContext, Peer, PeerRequestOptions, RequestContext, RoleClient, RunningService,
    ServiceError,
};
use rmcp::{ClientHandler, ErrorData as McpError, RoleServer, ServerHandler, ServiceExt};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::attach::{HELLO, default_endpoint_files, read_endpoint};
use crate::{ServeError, catalog, error_result, server_config};

/// How long the app has to answer a new connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Why a call did not reach the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
enum RelayError {
    #[error(
        "Rustle3D is not open with agents allowed: ask the user to open their project in Rustle3D and turn on \"Allow AI agents\" (the Agents button), then try again"
    )]
    NotOpen,
    #[error(
        "the user disconnected the agents in Rustle3D: to let them back in, they turn \"Allow AI agents\" off and on again (the Agents button)"
    )]
    Disconnected,
    #[error(
        "Rustle3D closed the connection during this call, which may or may not have been done: look at the project before trying again"
    )]
    Lost,
}

impl Localizable for RelayError {
    fn message(&self) -> Message {
        let code = match self {
            Self::NotOpen => "agent.app_not_open",
            Self::Disconnected => "agent.disconnected",
            Self::Lost => "agent.connection_lost",
        };
        Message::new(code, self.to_string())
    }
}

/// Who waits for the progress of each call under way, by the token the app
/// reports it with.
type Waiting = Arc<Mutex<HashMap<ProgressToken, (Peer<RoleServer>, ProgressToken)>>>;

/// Receives the app's progress notifications and passes them to the agent.
struct Progress(Waiting);

impl ClientHandler for Progress {
    async fn on_progress(
        &self,
        mut params: ProgressNotificationParam,
        _context: NotificationContext<RoleClient>,
    ) {
        let waiting = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&params.progress_token)
            .cloned();
        if let Some((agent, token)) = waiting {
            params.progress_token = token;
            // An agent gone away: nothing to tell.
            let _ = agent.notify_progress(params).await;
        }
    }
}

/// A connection to the app, and the token it was opened with.
struct Link {
    app: RunningService<RoleClient, Progress>,
    token: String,
}

#[derive(Clone)]
struct Relay {
    /// Where the app may have written its endpoint.
    files: Arc<Vec<PathBuf>>,
    tools: Arc<Vec<Tool>>,
    /// The last connection, kept once closed: its token tells a user who
    /// disconnected the agents from an app that restarted.
    link: Arc<tokio::sync::Mutex<Option<Link>>>,
    waiting: Waiting,
}

impl Relay {
    fn new(files: Vec<PathBuf>) -> Self {
        Self {
            files: Arc::new(files),
            tools: Arc::new(catalog().0),
            link: Arc::default(),
            waiting: Waiting::default(),
        }
    }

    /// The app, connecting to it if needed.
    async fn app(&self) -> Result<Peer<RoleClient>, RelayError> {
        let mut link = self.link.lock().await;
        if let Some(link) = link.as_ref()
            && !link.app.is_transport_closed()
        {
            return Ok(link.app.peer().clone());
        }
        let endpoint = self
            .files
            .iter()
            .find_map(|f| read_endpoint(f))
            .ok_or(RelayError::NotOpen)?;
        let connected = tokio::time::timeout(CONNECT_TIMEOUT, async {
            let mut stream = TcpStream::connect(("127.0.0.1", endpoint.port))
                .await
                .map_err(|_| RelayError::NotOpen)?;
            // The app still listens under the token of a connection it
            // closed: the user disconnected the agents. Do not come back
            // uninvited; allowing agents again makes a new token.
            if link.as_ref().is_some_and(|l| l.token == endpoint.token) {
                return Err(RelayError::Disconnected);
            }
            stream
                .write_all(format!("{HELLO} {}\n", endpoint.token).as_bytes())
                .await
                .map_err(|_| RelayError::NotOpen)?;
            Progress(self.waiting.clone())
                .serve(stream)
                .await
                .map_err(|_| RelayError::NotOpen)
        })
        .await;
        let app = connected.unwrap_or(Err(RelayError::NotOpen))?;
        let peer = app.peer().clone();
        *link = Some(Link {
            app,
            token: endpoint.token,
        });
        Ok(peer)
    }

    /// Have the app run a call, passing on its progress and the agent's
    /// cancellation.
    async fn pass_on(
        &self,
        app: &Peer<RoleClient>,
        request: CallToolRequestParams,
        context: &RequestContext<RoleServer>,
    ) -> Result<ServerResult, ServiceError> {
        let mut params = CallToolRequestParams::new(request.name);
        params.arguments = request.arguments;
        let mut call = app
            .send_cancellable_request(
                CallToolRequest::new(params).into(),
                PeerRequestOptions::no_options(),
            )
            .await?;
        let token = call.progress_token.clone();
        if let Some(agent_token) = context.meta.get_progress_token() {
            self.waiting
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(token.clone(), (context.peer.clone(), agent_token));
        }
        let result = tokio::select! {
            answer = &mut call.rx => answer.unwrap_or(Err(ServiceError::TransportClosed)),
            () = context.ct.cancelled() => {
                // The agent no longer reads the answer.
                let _ = call.cancel(None).await;
                Err(ServiceError::Cancelled { reason: None })
            }
        };
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&token);
        result
    }
}

impl ServerHandler for Relay {
    fn get_info(&self) -> ServerConfig {
        server_config()
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(self.tools.as_ref().clone()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let app = match self.app().await {
            Ok(app) => app,
            Err(e) => return Ok(error_result(&e.message()).into()),
        };
        match self.pass_on(&app, request, &context).await {
            Ok(ServerResult::CallToolResult(result)) => Ok(result.into()),
            Ok(_) => Err(McpError::internal_error("unexpected answer", None)),
            Err(ServiceError::McpError(e)) => Err(e),
            Err(ServiceError::TransportClosed | ServiceError::TransportSend(_)) => {
                Ok(error_result(&RelayError::Lost.message()).into())
            }
            Err(e) => Err(McpError::internal_error(e.to_string(), None)),
        }
    }
}

/// Serve an agent over stdin/stdout until it leaves, its calls run by the
/// app described in `file` (or the default place).
pub fn serve(file: Option<&Path>) -> Result<(), ServeError> {
    let relay = Relay::new(file.map_or_else(default_endpoint_files, |f| vec![f.to_path_buf()]));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(ServeError::Runtime)?;
    runtime.block_on(async {
        // Connect at once when the app is open, so it shows the agent; if
        // not, the first call tries again and reports why.
        let first = relay.clone();
        tokio::spawn(async move {
            let _ = first.app().await;
        });
        let service = relay
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| ServeError::Transport(e.to_string()))?;
        service
            .waiting()
            .await
            .map_err(|e| ServeError::Transport(e.to_string()))?;
        Ok(())
    })
}
