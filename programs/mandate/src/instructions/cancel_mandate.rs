use anchor_lang::prelude::*;
use anchor_spl::token::{Mint, Token, TokenAccount};

use crate::errors::MandateError;
use crate::events::MandateCancelledEvent;
use crate::state::{Mandate, MandateStatus};

#[derive(Accounts)]
pub struct CancelMandate<'info> {
    /// Authority who created the mandate - can always cancel to reclaim rent
    #[account(mut)]
    pub authority: Signer<'info>,

    /// Sender account (not required to sign - authority can cancel unilaterally)
    pub sender: SystemAccount<'info>,

    /// Recipient account
    pub recipient: SystemAccount<'info>,

    #[account(
        mut,
        close = authority,
        seeds = [b"mandate", authority.key().as_ref(), mandate.id.to_le_bytes().as_ref()],
        bump = mandate.bump,
        constraint = mandate.authority == authority.key() @ MandateError::InvalidAuthority,
        constraint = mandate.sender == sender.key() @ MandateError::UnauthorizedSender,
    )]
    pub mandate: Account<'info, Mandate>,

    pub mint: Account<'info, Mint>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = mandate.sender,
        associated_token::token_program = token_program,
    )]
    pub sender_token_account: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

impl<'info> CancelMandate<'info> {
    pub fn cancel(&mut self) -> Result<()> {
        let now = Clock::get()?.unix_timestamp;

        // Update mandate status before closing
        self.mandate.status = MandateStatus::Cancelled;

        // Note: We don't explicitly revoke the delegation here because:
        // 1. Only the token account owner (sender) can revoke a delegation, not the delegate
        // 2. When the mandate PDA is closed, it ceases to exist
        // 3. A delegation to a non-existent account is effectively useless
        // 4. The sender can always revoke the delegation themselves via their wallet

        // Emit cancellation event before account is closed
        emit!(MandateCancelledEvent {
            mandate_id: self.mandate.id,
            sender: self.sender.key(),
            cancelled_by: self.authority.key(),
            timestamp: now,
        });

        // Mandate account is automatically closed via 'close' constraint
        // Rent refund goes to authority (they paid for account creation)
        Ok(())
    }
}
