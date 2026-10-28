//! Synthetic offline API tour and deliberately narrow designated-account live smoke.
use channelkit::{
    http::{Request, Response, Transport},
    *,
};
use channelkit_discord::Discord;
use channelkit_github::GitHub;
use channelkit_linear::Linear;
use channelkit_teams::{SigningKeys, Teams};
use channelkit_web::{Authenticator, Output, Protocol, Sink, Web, WebIdentity};
use channelkit_x::X;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

type AnyResult<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[tokio::main(flavor = "current_thread")]
async fn main() -> AnyResult<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [mode] if mode == "--offline" => offline().await,
        [mode, provider] if mode == "--live" => live(provider).await,
        _ => Err(
            "usage: channelkit-providers --offline | --live discord|teams|github|linear|x".into(),
        ),
    }
}
struct SimulatedApi;
#[async_trait]
impl Transport for SimulatedApi {
    async fn execute(&self, request: Request) -> Result<Response> {
        // Never print headers, paths containing credentials, or provider raw errors.
        let value = if request.method == "GET" {
            json!({"guild_id":"2"})
        } else if request.url.ends_with("/graphql") {
            let body: Value =
                serde_json::from_slice(&request.body).map_err(|_| Error::InvalidResponse)?;
            if body["query"]
                .as_str()
                .unwrap_or_default()
                .starts_with("query")
            {
                json!({"data":{"issue":{"id":"issue","team":{"organization":{"id":"org"}}}}})
            } else {
                json!({"data":{"commentCreate":{"success":true,"comment":{"id":"comment"}}}})
            }
        } else {
            json!({"id":"100","data":{"id":"100"}})
        };
        Ok(Response {
            status: 200,
            headers: BTreeMap::new(),
            body: value.to_string().into_bytes(),
        })
    }
}
struct DemoWebHost;
impl Authenticator for DemoWebHost {
    fn authenticate(&self, request: &WebhookRequest) -> Result<WebIdentity> {
        if request.header_value("authorization") != Some("synthetic-offline-session") {
            return Err(Error::Authentication);
        }
        Ok(WebIdentity {
            user: "demo-user".into(),
            conversation: "demo-conversation".into(),
        })
    }
}
#[async_trait]
impl Sink for DemoWebHost {
    async fn emit(&self, output: Output) -> Result<()> {
        print!("{}", Protocol::AiSdk.encode(&output));
        Ok(())
    }
}
fn key(provider: Provider, channel: &str, thread: Option<&str>) -> Result<ConversationKey> {
    ConversationKey::new(provider, "demo", channel, thread.map(Into::into))
}
async fn offline() -> AnyResult<()> {
    let transport = Arc::new(SimulatedApi);
    let discord = Discord::new("demo", "1", "2", "3", "synthetic", &"00".repeat(32))?
        .transport(transport.clone());
    let github = GitHub::new("demo", "owner/repo", "synthetic", "synthetic", "agent")?
        .transport(transport.clone());
    let linear =
        Linear::new("demo", "org", "agent", "synthetic", "synthetic")?.transport(transport.clone());
    let x = X::new("demo", "1", "synthetic", "synthetic")?.transport(transport.clone());
    // Output-only tour: a valid runtime-generated public key; real JWT verification is
    // exercised in the Teams contracts. No private key is persisted.
    let teams = Teams::new(
        "demo",
        "app",
        "tenant",
        "https://smba.trafficmanager.net/teams",
        "synthetic",
        offline_keys()?,
    )?
    .transport(transport);
    let adapters: Vec<(Box<dyn Adapter>, ConversationKey)> = vec![
        (Box::new(discord), key(Provider::Discord, "4", None)?),
        (Box::new(teams), key(Provider::Teams, "conversation", None)?),
        (
            Box::new(github),
            key(Provider::Github, "owner/repo", Some("issue:12"))?,
        ),
        (Box::new(linear), key(Provider::Linear, "issue", None)?),
        (Box::new(x), key(Provider::X, "dm:2", None)?),
    ];
    for (adapter, key) in adapters {
        let receipt = adapter
            .post(
                &key,
                Content::Markdown("Synthetic offline agent reply.".into()),
            )
            .await?;
        println!(
            "{}: simulated API acceptance, {} receipt; no provider traffic",
            adapter.provider().as_str(),
            receipt.messages.len()
        );
    }
    let web = Web::new("demo", Arc::new(DemoWebHost), Arc::new(DemoWebHost))?;
    let channels = Channels::builder()
        .adapter(web)
        .on_message(|ctx| async move {
            ctx.thread()
                .post(format!("echo: {}", ctx.message().text))
                .await?;
            Ok(())
        })
        .build()?;
    let input=WebhookRequest::post(json!({"id":"demo-conversation","messages":[{"role":"user","id":"input","parts":[{"type":"text","text":"Synthetic web input"}]}]}).to_string().into_bytes()).header("authorization","synthetic-offline-session");
    let ingress = channels.receive(Provider::Web, "demo", &input)?;
    for event in ingress.events {
        channels.dispatch(event).await?;
    }
    println!("web: authenticated synthetic input -> handler -> AI SDK SSE; host owns connection");
    Ok(())
}
fn offline_keys() -> Result<SigningKeys> {
    use aws_lc_rs::{
        rsa::KeySize,
        signature::{KeyPair, RsaKeyPair},
    };
    use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD as B64};
    let pair = RsaKeyPair::generate(KeySize::Rsa2048).map_err(|_| Error::Transport)?;
    fn tlv(bytes: &[u8], offset: &mut usize) -> Vec<u8> {
        *offset += 1;
        let mut len = usize::from(bytes[*offset]);
        *offset += 1;
        if len & 128 != 0 {
            let count = len & 127;
            len = 0;
            for _ in 0..count {
                len = (len << 8) | usize::from(bytes[*offset]);
                *offset += 1;
            }
        }
        let value = bytes[*offset..*offset + len].to_vec();
        *offset += len;
        value
    }
    let sequence = tlv(pair.public_key().as_ref(), &mut 0);
    let mut offset = 0;
    let modulus = tlv(&sequence, &mut offset);
    let exponent = tlv(&sequence, &mut offset);
    let modulus = modulus.strip_prefix(&[0]).unwrap_or(&modulus);
    let document = json!({"keys":[{"kid":"synthetic","kty":"RSA","n":B64.encode(modulus),"e":B64.encode(exponent),"endorsements":["msteams"]}]});
    SigningKeys::from_trusted_json(document.to_string().as_bytes(), 0)
}
fn env(key: &'static str) -> Result<String> {
    std::env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .ok_or(Error::InvalidInput(key))
}
async fn live(name: &str) -> AnyResult<()> {
    if env("CHANNELKIT_LIVE_PROVIDER")? != name {
        return Err("CHANNELKIT_LIVE_PROVIDER must explicitly name the designated provider".into());
    }
    let installation = "designated-live-test";
    let (adapter, key): (Box<dyn Adapter>, ConversationKey) = match name {
        "discord" => (
            Box::new(Discord::new(
                installation,
                env("DISCORD_APPLICATION_ID")?,
                env("DISCORD_GUILD_ID")?,
                env("DISCORD_BOT_USER_ID")?,
                env("DISCORD_BOT_TOKEN")?,
                &env("DISCORD_PUBLIC_KEY")?,
            )?),
            ConversationKey::new(
                Provider::Discord,
                installation,
                env("DISCORD_TEST_CHANNEL")?,
                None,
            )?,
        ),
        "github" => {
            let issue = env("GITHUB_TEST_ISSUE")?;
            channelkit::http::provider::decimal(&issue)?;
            let repository = env("GITHUB_REPOSITORY")?;
            (
                Box::new(GitHub::from_env(installation)?),
                ConversationKey::new(
                    Provider::Github,
                    installation,
                    repository,
                    Some(format!("issue:{issue}")),
                )?,
            )
        }
        "linear" => (
            Box::new(Linear::new(
                installation,
                env("LINEAR_ORGANIZATION_ID")?,
                env("LINEAR_APP_USER_ID")?,
                env("LINEAR_ACCESS_TOKEN")?,
                env("LINEAR_WEBHOOK_SECRET")?,
            )?),
            ConversationKey::new(
                Provider::Linear,
                installation,
                env("LINEAR_TEST_ISSUE")?,
                None,
            )?,
        ),
        "x" => (
            Box::new(X::new(
                installation,
                env("X_USER_ID")?,
                env("X_ACCESS_TOKEN")?,
                env("X_CONSUMER_SECRET")?,
            )?),
            ConversationKey::new(
                Provider::X,
                installation,
                format!("dm:{}", env("X_TEST_DM_PEER")?),
                None,
            )?,
        ),
        "teams" => {
            // Check every prerequisite before the public-key network fetch.
            let app = env("TEAMS_APP_ID")?;
            let tenant = env("TEAMS_TENANT_ID")?;
            let service = env("TEAMS_SERVICE_URL")?;
            let token = env("TEAMS_ACCESS_TOKEN")?;
            let conversation = env("TEAMS_TEST_CONVERSATION")?;
            let keys =
                SigningKeys::fetch(Arc::new(channelkit::http::ReqwestTransport::new()?)).await?;
            (
                Box::new(Teams::new(
                    installation,
                    app,
                    tenant,
                    &service,
                    token,
                    keys,
                )?),
                ConversationKey::new(Provider::Teams, installation, conversation, None)?,
            )
        }
        _ => {
            return Err(
                "choose discord, teams, github, linear, or x; Web is tested in the host".into(),
            );
        }
    };
    let receipt = adapter
        .post(
            &key,
            Content::Text(
                "Channelkit designated integration smoke: synthetic test message.".into(),
            ),
        )
        .await?;
    println!("{name}: API acceptance confirmed; inbound/readback/delivery NOT verified");
    if name == "x" {
        println!(
            "x: DM retained; deletion unsupported; only the designated opted-in test peer was targeted"
        );
    } else {
        for message in &receipt.messages {
            adapter.delete(message).await?;
        }
        println!("{name}: cleanup of this test's own receipt confirmed");
    }
    Ok(())
}
