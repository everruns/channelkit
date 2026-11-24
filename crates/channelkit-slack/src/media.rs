//! Modern external uploads. The host owns retention, authorization and retry policy.
use super::*;

#[derive(Clone, Debug, Default)]
pub struct SlackUploadOptions {
    /// Native Slack initial comment; the host owns mention policy.
    pub initial_comment: Option<String>,
    /// A Markdown-block comment; mutually exclusive with the native comment.
    pub markdown_comment: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlackUploadedFile {
    pub id: String,
    pub permalink: Option<String>,
}

impl SlackUploadOptions {
    fn validate(&self) -> Result<()> {
        if (self.initial_comment.is_some() && self.markdown_comment.is_some())
            || self
                .initial_comment
                .as_ref()
                .is_some_and(|text| text.len() > 160000 || text.chars().count() > 40000)
            || self
                .markdown_comment
                .as_ref()
                .is_some_and(|text| text.len() > 48000 || text.chars().count() > 12000)
        {
            return Err(Error::InvalidInput("Slack upload comment bounds"));
        }
        Ok(())
    }
}

impl Slack {
    pub async fn upload(
        &self,
        target: &ConversationKey,
        filename: &str,
        bytes: &[u8],
    ) -> Result<String> {
        self.upload_with_options(target, filename, bytes, &SlackUploadOptions::default())
            .await
            .map(|file| file.id)
    }
    pub async fn upload_with_options(
        &self,
        target: &ConversationKey,
        filename: &str,
        bytes: &[u8],
        options: &SlackUploadOptions,
    ) -> Result<SlackUploadedFile> {
        self.check_scope(target)?;
        options.validate()?;
        if bytes.is_empty()
            || bytes.len() > 20 * 1024 * 1024
            || filename.is_empty()
            || filename.len() > 255
        {
            return Err(Error::InvalidInput("upload bounds"));
        }
        // Slack's live upload endpoint rejects JSON parameters despite advertising JSON support.
        let mut request = Request::json(
            format!("{}/files.getUploadURLExternal", self.api),
            self.token()?,
            &Value::Null,
        );
        request.headers.insert(
            "content-type".into(),
            "application/x-www-form-urlencoded".into(),
        );
        request.body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("filename", filename)
            .append_pair("length", &bytes.len().to_string())
            .finish()
            .into_bytes();
        let result = self.execute_api_request(request, false).await?;
        let id = required(&result, "file_id")?.to_owned();
        let url = required(&result, "upload_url")?;
        validate_slack_media_url(url)?;
        let response = self
            .transport
            .execute(Request {
                method: "POST".into(),
                url: url.into(),
                headers: std::collections::BTreeMap::new(),
                body: bytes.to_vec(),
                max_response_bytes: 64 * 1024,
            })
            .await?;
        if response.status / 100 != 2 {
            return Err(Error::Rejected {
                code: "file_upload_failed".into(),
            });
        }
        let mut completion =
            json!({"files":[{"id":id,"title":filename}],"channel_id":target.channel});
        if let Some(thread) = &target.thread {
            completion["thread_ts"] = json!(thread);
        }
        if let Some(comment) = &options.initial_comment {
            completion["initial_comment"] = json!(comment);
        }
        if let Some(comment) = &options.markdown_comment {
            completion["blocks"] = json!([{"type":"markdown","text":comment}]);
        }
        let response = self
            .api_call("files.completeUploadExternal", completion, true)
            .await?;
        let permalink = response["files"]
            .as_array()
            .and_then(|files| files.first())
            .and_then(|file| file["permalink"].as_str())
            .map(str::to_owned);
        Ok(SlackUploadedFile { id, permalink })
    }
}
