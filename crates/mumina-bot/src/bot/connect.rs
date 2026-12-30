use super::*;

impl Bot {
    /// Load (or create) the bot identity, verify the server certificate (pinned, invite link or
    /// TOFU) and sign in. A bot the server does not know yet redeems its invite.
    pub async fn connect(config: BotConfig) -> Result<Self, BotError> {
        let identity_path = config.identity_path();
        let known_path = config.known_servers_path();
        let (identity, mut known, device_label) = tokio::task::spawn_blocking(move || {
            if let Some(parent) = identity_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let identity = IdentityKeypair::load_or_create(&identity_path)?;
            let known = KnownServers::load(&known_path)?;
            Ok::<_, BotError>((
                identity,
                known,
                mumina_session::device_label::default_device_label(),
            ))
        })
        .await
        .map_err(|e| BotError::Task(e.to_string()))??;

        let (target, token) = config.resolve()?;
        let explicit = config
            .fingerprint
            .as_deref()
            .map(mumina_crypto::parse_cert_fingerprint)
            .transpose()?;
        let pinned = explicit
            .or(target.fingerprint)
            .or_else(|| known.get(&target.key()));

        let addrs: Vec<SocketAddr> = tokio::net::lookup_host((target.host.as_str(), target.port))
            .await
            .map_err(|e| BotError::Config(format!("cannot resolve {}: {e}", target.host)))?
            .collect();
        if addrs.is_empty() {
            return Err(BotError::Config(format!("{} has no address", target.host)));
        }

        let settings = SessionOptions {
            media_probe: Some(mumina_video::media::probe_details),
            ..Default::default()
        };
        let invite = token.map(|token| AuthCredential::RedeemInvite {
            token,
            username: suggest_username(&config.nickname),
            display_name: config.nickname.clone(),
            device_label,
        });
        let sign_in = SignIn {
            identity: &identity,
            settings,
            target: &target,
            invite,
            trust_on_first_use: config.trust_on_first_use,
        };

        let mut last_err: Option<BotError> = None;
        for addr in addrs {
            match sign_in.connect(addr, pinned).await {
                Ok((session, fingerprint)) => {
                    if pinned.is_none() || known.get(&target.key()) != Some(fingerprint) {
                        known.insert(target.key(), fingerprint);
                        let path = config.known_servers_path();
                        let saved = tokio::task::spawn_blocking(move || known.save(&path)).await;
                        if !matches!(saved, Ok(Ok(()))) {
                            warn!("could not save the server pin to known_servers.txt");
                        }
                    }
                    let bot = Self::start(session, &identity, &config)?;
                    bot.check_account().await;
                    return Ok(bot);
                }
                // `Config` covers timeouts too: the next address may still work.
                Err(err) if err.is_fatal() && !matches!(err, BotError::Config(_)) => {
                    return Err(err);
                }
                Err(err) => last_err = Some(err),
            }
        }
        Err(last_err.unwrap_or_else(|| BotError::Config("connection failed".into())))
    }

    fn start(
        session: ClientSession,
        identity: &IdentityKeypair,
        config: &BotConfig,
    ) -> Result<Self, BotError> {
        let session = Arc::new(session);
        let channel = Arc::new(AtomicU16::new(0));
        let (events_tx, events_rx) = mpsc::channel::<BotEvent>(1024);
        let speaker = VoiceSpeaker::spawn(
            Arc::clone(&session),
            Arc::clone(&channel),
            config.audio_mode,
            config.voice_bitrate_kbps,
            events_tx.clone(),
        )?;
        let listener = if config.receive_voice {
            Some(Arc::new(VoiceListener::spawn(events_tx.clone())?))
        } else {
            None
        };

        let events_weak = events_tx.downgrade();
        let mut tasks = Vec::new();
        tasks.push(tokio::spawn(pump_session_events(
            Arc::clone(&session),
            Arc::clone(&channel),
            listener.clone(),
            events_tx,
        )));
        let voice_session = Arc::clone(&session);
        tasks.push(tokio::spawn(async move {
            while let Some(dgram) = voice_session.recv_voice_datagram().await {
                if let Some(listener) = &listener {
                    listener.push(ListenerMsg::Packet(dgram));
                }
            }
        }));
        // Keep the control stream alive and RTT (used for party sync) fresh.
        let ping_session = Arc::clone(&session);
        tasks.push(tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            let mut nonce = 1u64;
            loop {
                interval.tick().await;
                if ping_session.ping(nonce).await.is_err() {
                    break;
                }
                nonce = nonce.wrapping_add(1);
            }
        }));

        info!(
            session_id = session.session_id(),
            server = session.server_name(),
            "bot connected"
        );
        Ok(Self {
            session,
            identity_fingerprint: identity.fingerprint(),
            nickname: config.nickname.clone(),
            audio_mode: config.audio_mode,
            channel,
            speaker,
            events: Mutex::new(events_rx),
            events_tx: events_weak,
            panels: Mutex::new(None),
            panel_task: std::sync::Mutex::new(None),
            tasks,
        })
    }

    /// Bring the account in line with the configuration.
    async fn check_account(&self) {
        let account = self.session.account();
        if account.role != Role::Bot {
            warn!("this is not a bot account, so people see no BOT badge; use a bot invite");
        }
        if let Err(err) = self.set_display_name(&self.nickname).await {
            warn!(error = %err, "could not change the bot's name");
        }
    }

    /// What people see the bot as. The server may still refuse it (`BotEvent::Error`).
    pub async fn set_display_name(&self, name: &str) -> Result<(), BotError> {
        let name = name.trim();
        if self.session.account().display_name != name {
            let request = AccountRequest::SetDisplayName {
                display_name: name.to_string(),
            };
            self.session.account_request(request).await?;
        }
        Ok(())
    }

    // ---- identity & roster ------------------------------------------------------------------
}

/// Everything one sign-in needs, whichever address of the server it goes to.
struct SignIn<'a> {
    identity: &'a IdentityKeypair,
    settings: SessionOptions,
    target: &'a ServerTarget,
    /// Redeemed when the server does not know the bot yet.
    invite: Option<AuthCredential>,
    trust_on_first_use: bool,
}

impl SignIn<'_> {
    /// Returns the session and the certificate fingerprint of the server.
    async fn connect(
        &self,
        addr: SocketAddr,
        pinned: Option<[u8; 32]>,
    ) -> Result<(ClientSession, [u8; 32]), BotError> {
        let fingerprint = match pinned {
            Some(fingerprint) => fingerprint,
            None => self.probe(addr).await?,
        };
        let known = self
            .attempt(addr, fingerprint, AuthCredential::EnrolledDevice)
            .await;
        let session = match (known, &self.invite) {
            (Err(BotError::NoAccount), Some(invite)) => {
                info!("redeeming the bot's invite");
                self.attempt(addr, fingerprint, invite.clone()).await?
            }
            (known, _) => known?,
        };
        Ok((session, fingerprint))
    }

    /// Learn the fingerprint of an unknown server. The probe policy accepts no certificate, so
    /// nothing is sent to the server.
    async fn probe(&self, addr: SocketAddr) -> Result<[u8; 32], BotError> {
        let policy = Arc::new(TofuProbePolicy::probe());
        let result = self
            .session(addr, Arc::clone(&policy), AuthCredential::EnrolledDevice)
            .await?;
        let Some(observed) = policy.observed() else {
            return Err(result.err().map_or_else(
                || BotError::Config("server presented no certificate".into()),
                Into::into,
            ));
        };
        let shown = format_cert_fingerprint(&observed);
        if !self.trust_on_first_use {
            return Err(BotError::UnknownFingerprint { observed: shown });
        }
        info!(fingerprint = %shown, server = %self.target.key(), "trusting server certificate on first use");
        Ok(observed)
    }

    async fn attempt(
        &self,
        addr: SocketAddr,
        expected: [u8; 32],
        credential: AuthCredential,
    ) -> Result<ClientSession, BotError> {
        let policy = Arc::new(TofuProbePolicy::pinned(expected));
        let result = self.session(addr, Arc::clone(&policy), credential).await?;
        result.map_err(|err| match policy.observed() {
            Some(actual) if actual != expected => BotError::FingerprintMismatch {
                expected: format_cert_fingerprint(&expected),
                actual: format_cert_fingerprint(&actual),
            },
            _ => match err {
                ClientError::Auth {
                    code: AuthErrorCode::NotEnrolled,
                    ..
                } => BotError::NoAccount,
                err => err.into(),
            },
        })
    }

    /// The outer error is a timeout.
    async fn session(
        &self,
        addr: SocketAddr,
        tofu_policy: Arc<TofuProbePolicy>,
        credential: AuthCredential,
    ) -> Result<Result<ClientSession, ClientError>, BotError> {
        let params = ConnectParams {
            server_addr: addr,
            server_name: self.target.host.clone(),
            credential,
            tofu_policy,
        };
        let connecting = ClientSession::connect(self.identity, self.settings.clone(), params);
        tokio::time::timeout(CONNECT_TIMEOUT, connecting)
            .await
            .map_err(|_| BotError::Config(format!("timed out connecting to {addr}")))
    }
}
