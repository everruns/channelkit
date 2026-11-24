//! Discover the principal of a host-owned bot credential before configuration has a team.
use super::*;

/// Identifiers returned by Slack for the presented credential, never permission
/// granted by an inbound event. Hosts own installation and tenant binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlackIdentity {
    pub team_id: String,
    pub user_id: String,
}

/// Inspect a bot token through the host's transport. No installation, fake team,
/// signing secret, cache or retry is created. The caller binds the returned
/// identity to its own installation before constructing a scoped adapter.
pub async fn inspect_token(
    token: &str,
    api_origin: &str,
    transport: SharedTransport,
) -> Result<SlackIdentity> {
    if token.is_empty() || token.len() > 4096 {
        return Err(Error::InvalidInput("Slack bot token"));
    }
    validate_api_origin(api_origin)?;
    let value = execute(
        &transport,
        Request::json(
            format!("{}/auth.test", api_origin.trim_end_matches('/')),
            token,
            &json!({}),
        ),
        false,
    )
    .await?;
    let id = |field: &str| {
        value[field]
            .as_str()
            .filter(|id| !id.is_empty() && id.len() <= 256)
            .map(str::to_owned)
            .ok_or(Error::InvalidResponse)
    };
    Ok(SlackIdentity {
        team_id: id("team_id")?,
        user_id: id("user_id")?,
    })
}

pub(super) async fn execute(
    transport: &SharedTransport,
    request: Request,
    side_effect: bool,
) -> Result<Value> {
    let credential = request
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .and_then(|(_, value)| value.strip_prefix("Bearer "))
        .filter(|token| !token.is_empty())
        .map(str::to_owned);
    let result = transport.execute(request).await;
    let response = match result {
        Err(Error::Transport | Error::Capacity(_) | Error::InvalidResponse) if side_effect => {
            return Err(Error::DeliveryUnknown);
        }
        other => other?,
    };
    if let Some(error) = response.rate_limit() {
        return Err(error);
    }
    if response.status >= 500 && side_effect {
        return Err(Error::DeliveryUnknown);
    }
    let value = response.json().map_err(|error| {
        if side_effect {
            Error::DeliveryUnknown
        } else {
            error
        }
    })?;
    if response.status / 100 != 2 || value["ok"] != true {
        let code = safe_code(value["error"].as_str().unwrap_or("http_error"));
        if side_effect
            && matches!(
                code.as_str(),
                "fatal_error" | "internal_error" | "request_timeout"
            )
        {
            return Err(Error::DeliveryUnknown);
        }
        if code == "ratelimited" {
            return Err(Error::RateLimited {
                retry_after: std::time::Duration::from_secs(1),
            });
        }
        let code = if credential.as_ref().is_some_and(|token| {
            value["error"]
                .as_str()
                .is_some_and(|error| error.contains(token))
        }) {
            "provider_error".into()
        } else {
            code
        };
        return Err(Error::Rejected { code });
    }
    Ok(value)
}
