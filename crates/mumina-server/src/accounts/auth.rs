//! The three ways a device proves which account it belongs to. Its key is already proven.

use std::net::IpAddr;
use std::time::Instant;

use mumina_protocol::{AccountId, AuthCredential, AuthErrorCode, PublicKeyBytes};

use super::Accounts;
use crate::store::accounts::{self as db, AuthFailure, Login, Redemption};

impl Accounts {
    /// Decide whether `device`, connecting from `address`, may come in.
    pub(crate) async fn authenticate(
        &self,
        device: PublicKeyBytes,
        credential: AuthCredential,
        address: IpAddr,
    ) -> Result<Login, AuthFailure> {
        // Before an invite or a code is used up for nothing.
        if self.state.read().await.is_full() {
            return Err(AuthFailure::refused(AuthErrorCode::ServerFull));
        }
        match credential {
            AuthCredential::EnrolledDevice => self.log_in(device).await,
            AuthCredential::RedeemInvite {
                token,
                username,
                display_name,
                device_label,
            } => {
                let request = Redemption {
                    token,
                    device,
                    username,
                    display_name,
                    device_label,
                };
                self.redeem_invite(request, address).await
            }
            AuthCredential::PairDevice { code, device_label } => {
                self.pair(device, &code, device_label, address).await
            }
        }
    }

    async fn log_in(&self, device: PublicKeyBytes) -> Result<Login, AuthFailure> {
        let allow_bots = self.config.get().allow_bots;
        self.store
            .accounts_db(move |conn, now| db::log_in(conn, &device, allow_bots, now))
            .await
    }

    async fn redeem_invite(
        &self,
        request: Redemption,
        address: IpAddr,
    ) -> Result<Login, AuthFailure> {
        if !self.guesses().attempts.begin(address, Instant::now()) {
            return Err(AuthFailure::refused(AuthErrorCode::TooManyAttempts));
        }
        let allow_bots = self.config.get().allow_bots;
        let result = self
            .store
            .accounts_db(move |conn, now| db::redeem_invite(conn, &request, allow_bots, now))
            .await;
        let wrong = matches!(
            result,
            Err(AuthFailure::Refused {
                code: AuthErrorCode::InvalidInvite,
                ..
            })
        );
        if !wrong {
            self.guesses().attempts.forgive(address);
        }
        result
    }

    async fn pair(
        &self,
        device: PublicKeyBytes,
        code: &str,
        label: String,
        address: IpAddr,
    ) -> Result<Login, AuthFailure> {
        let Some(account) = self.redeem_code(code, address)? else {
            // The answer to an earlier, successful try may have got lost.
            return match self.log_in(device).await {
                Err(AuthFailure::Refused {
                    code: AuthErrorCode::NotEnrolled,
                    ..
                }) => Err(AuthFailure::refused(AuthErrorCode::InvalidPairingCode)),
                other => other,
            };
        };
        let allow_bots = self.config.get().allow_bots;
        self.store
            .accounts_db(move |conn, now| {
                db::pair_device(conn, &account, &device, &label, allow_bots, now)
            })
            .await
    }

    /// The account a pairing code belongs to. The code is used up.
    fn redeem_code(&self, code: &str, address: IpAddr) -> Result<Option<AccountId>, AuthFailure> {
        let now = Instant::now();
        let mut guesses = self.guesses();
        if !guesses.attempts.begin(address, now) {
            return Err(AuthFailure::refused(AuthErrorCode::TooManyAttempts));
        }
        let account = guesses.pairings.redeem(code, now);
        if account.is_some() {
            guesses.attempts.forgive(address);
        }
        Ok(account)
    }
}
