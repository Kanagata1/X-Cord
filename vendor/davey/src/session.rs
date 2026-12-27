#[cfg(feature = "napi")]
use napi_derive::napi;
use num_derive::FromPrimitive;
use openmls::{
  group::{ProcessMessageError, *},
  prelude::{hash_ref::ProposalRef, tls_codec::Serialize, *},
  schedule::EpochAuthenticator,
};
use openmls_basic_credential::SignatureKeyPair;
use openmls_rust_crypto::OpenMlsRustCrypto;
use openmls_traits::storage::StorageProvider;
#[cfg(feature = "pyo3")]
use pyo3::prelude::*;
use std::{
  borrow::Cow,
  collections::{HashMap, HashSet},
  fmt::Debug,
  num::NonZeroU16,
  sync::PoisonError,
};
use tracing::{debug, trace, warn};
use zeroize::Zeroize;

use crate::{
  errors::*, generate_key_fingerprint, pairwise_fingerprints_internal,
  signing_key_pair::SigningKeyPair,
};

use super::{
  cryptor::{
    AES_GCM_128_KEY_BYTES, Codec, MediaType, OPUS_SILENCE_PACKET,
    decryptor::{DecryptionStats, Decryptor},
    encryptor::{EncryptionStats, Encryptor},
    hash_ratchet::HashRatchet,
  },
  generate_displayable_code_internal,
};

const USER_MEDIA_KEY_BASE_LABEL: &str = "Discord Secure Frames v0";

fn dave_protocol_version_to_ciphersuite(
  protocol_version: NonZeroU16,
) -> Result<Ciphersuite, UnsupportedProtocolVersion> {
  match protocol_version.get() {
    1 => Ok(Ciphersuite::MLS_128_DHKEMP256_AES128GCM_SHA256_P256),
    _ => Err(UnsupportedProtocolVersion(protocol_version)),
  }
}

fn dave_protocol_version_to_capabilities(
  protocol_version: NonZeroU16,
) -> Result<Capabilities, UnsupportedProtocolVersion> {
  match protocol_version.get() {
    1 => Ok(
      Capabilities::builder()
        .versions(vec![ProtocolVersion::Mls10])
        .ciphersuites(vec![dave_protocol_version_to_ciphersuite(
          protocol_version,
        )?])
        .extensions(vec![])
        .proposals(vec![])
        .credentials(vec![CredentialType::Basic])
        .build(),
    ),
    _ => Err(UnsupportedProtocolVersion(protocol_version)),
  }
}

#[cfg_attr(feature = "napi", napi)]
pub const DAVE_PROTOCOL_VERSION: u16 = 1;

#[cfg_attr(feature = "napi", napi)]
#[cfg_attr(
  feature = "pyo3",
  pyclass(eq, eq_int, rename_all = "snake_case", from_py_object)
)]
#[derive(Clone, Copy, Debug, FromPrimitive, PartialEq, Eq)]
pub enum ProposalsOperationType {
  APPEND = 0,
  REVOKE = 1,
}

#[cfg_attr(feature = "napi", napi)]
#[cfg_attr(
  feature = "pyo3",
  pyclass(eq, eq_int, rename_all = "snake_case", from_py_object)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum SessionStatus {
  INACTIVE = 0,
  PENDING = 1,
  AWAITING_RESPONSE = 2,
  ACTIVE = 3,
}

pub struct CommitWelcome {
  pub commit: Vec<u8>,
  pub welcome: Option<Vec<u8>>,
}

pub struct DaveSession {
  protocol_version: NonZeroU16,
  provider: OpenMlsRustCrypto,
  ciphersuite: Ciphersuite,
  group_id: GroupId,
  signer: SignatureKeyPair,
  credential_with_key: CredentialWithKey,

  external_sender: Option<ExternalSender>,
  join_key_package_ref: Option<KeyPackageRef>,
  group: Option<MlsGroup>,
  pending_commit_bytes: Option<Vec<u8>>,
  status: SessionStatus,
  is_ready: bool,

  privacy_code: String,
  encryptor: Encryptor,
  decryptors: HashMap<u64, Decryptor>,
  pending_mls_transitions: Vec<u16>,
  pending_transitions: HashMap<u16, u16>,
  passthrough_mode: bool,
}

impl DaveSession {
  pub fn new(
    protocol_version: NonZeroU16,
    user_id: u64,
    channel_id: u64,
    key_pair: Option<&SigningKeyPair>,
  ) -> Result<Self, InitError> {
    let (ciphersuite, group_id, signer, credential_with_key) =
      Self::common_init(protocol_version, user_id, channel_id, key_pair)?;

    Ok(DaveSession {
      protocol_version,
      ciphersuite,
      provider: OpenMlsRustCrypto::default(),
      group_id,
      signer,
      credential_with_key,
      external_sender: None,
      join_key_package_ref: None,
      group: None,
      pending_commit_bytes: None,
      status: SessionStatus::INACTIVE,
      is_ready: false,
      privacy_code: String::new(),
      pending_mls_transitions: Vec::new(),
      encryptor: Encryptor::new(),
      decryptors: HashMap::new(),
      pending_transitions: HashMap::new(),
      passthrough_mode: false,
    })
  }

  pub fn reinit(
    &mut self,
    protocol_version: NonZeroU16,
    user_id: u64,
    channel_id: u64,
    key_pair: Option<&SigningKeyPair>,
  ) -> Result<(), ReinitError> {
    let same_identity = user_id == self.user_id() && channel_id == self.channel_id();
    self.reset()?;

    let (ciphersuite, group_id, signer, credential_with_key) =
      Self::common_init(protocol_version, user_id, channel_id, key_pair)?;

    self.protocol_version = protocol_version;
    self.ciphersuite = ciphersuite;
    self.group_id = group_id;
    self.signer = signer;
    self.credential_with_key = credential_with_key;
    self.privacy_code.clear();
    self.pending_mls_transitions.clear();
    if !same_identity {
      self.encryptor = Encryptor::new();
      self.decryptors.clear();
      self.passthrough_mode = false;
    }
    // A reinit drops the established group even for the same identity, so the
    // retained sending key is not usable until the replacement transition
    // executes (prepare stages decryptors; execute sets the new ratchet).
    self.is_ready = false;

    if self.external_sender.is_some() {
      self.create_pending_group()?;
    }

    Ok(())
  }

  fn common_init(
    protocol_version: NonZeroU16,
    user_id: u64,
    channel_id: u64,
    key_pair: Option<&SigningKeyPair>,
  ) -> Result<(Ciphersuite, GroupId, SignatureKeyPair, CredentialWithKey), InitError> {
    let ciphersuite = dave_protocol_version_to_ciphersuite(protocol_version)?;
    let credential = BasicCredential::new(user_id.to_be_bytes().into());
    let group_id = GroupId::from_slice(&channel_id.to_be_bytes());
    let signer = if let Some(key_pair) = key_pair {
      SignatureKeyPair::from_raw(
        ciphersuite.signature_algorithm(),
        key_pair.private.clone(),
        key_pair.public.clone(),
      )
    } else {
      SignatureKeyPair::new(ciphersuite.signature_algorithm())?
    };
    let credential_with_key = CredentialWithKey {
      credential: credential.into(),
      signature_key: signer.public().into(),
    };

    Ok((ciphersuite, group_id, signer, credential_with_key))
  }

  pub fn reset(&mut self) -> Result<(), ResetError> {
    debug!("Resetting MLS session");

    // Delete group, its stored state goes with the storage
    self.group = None;
    self.wipe_storage();
    self.is_ready = false;

    self.join_key_package_ref = None;
    self.pending_commit_bytes = None;
    self.pending_transitions.clear();
    self.pending_mls_transitions.clear();
    self.status = SessionStatus::INACTIVE;

    Ok(())
  }

  fn wipe_storage(&self) {
    let mut values = self
      .provider
      .storage()
      .values
      .write()
      .unwrap_or_else(PoisonError::into_inner);
    for value in values.values_mut() {
      value.zeroize();
    }
    values.clear();
  }

  pub fn protocol_version(&self) -> NonZeroU16 {
    self.protocol_version
  }

  pub fn user_id(&self) -> u64 {
    u64::from_be_bytes(
      self
        .credential_with_key
        .credential
        .serialized_content()
        .try_into()
        .expect("Failed to convert our user id"),
    )
  }

  pub fn channel_id(&self) -> u64 {
    u64::from_be_bytes(
      self
        .group_id
        .as_slice()
        .try_into()
        .expect("failed to convert channel id"),
    )
  }

  pub fn group(&self) -> Option<&MlsGroup> {
    self.group.as_ref()
  }

  pub fn epoch(&self) -> Option<GroupEpoch> {
    self.group.as_ref().map(|group| group.epoch())
  }

  pub fn own_leaf_index(&self) -> Option<LeafNodeIndex> {
    self.group.as_ref().map(|group| group.own_leaf_index())
  }

  pub fn ciphersuite(&self) -> Ciphersuite {
    self.ciphersuite
  }

  pub fn status(&self) -> SessionStatus {
    self.status
  }

  pub fn is_ready(&self) -> bool {
    self.is_ready
  }

  pub fn can_encrypt(&self) -> bool {
    self.is_ready && self.encryptor.has_key_ratchet()
  }

  pub fn get_epoch_authenticator(&self) -> Option<&EpochAuthenticator> {
    self.group.as_ref().map(|group| group.epoch_authenticator())
  }

  pub fn voice_privacy_code(&self) -> Option<&str> {
    (!self.privacy_code.is_empty()).then_some(&self.privacy_code)
  }

  pub fn set_external_sender(
    &mut self,
    external_sender_data: &[u8],
  ) -> Result<(), SetExternalSenderError> {
    if self.has_established_group() {
      return Err(SetExternalSenderError::AlreadyInGroup);
    }

    // Delete group to avoid clashing
    if let Some(mut group) = self.group.take() {
      group.delete(self.provider.storage())?;
    }
    self.pending_commit_bytes = None;

    let external_sender = ExternalSender::tls_deserialize_exact_bytes(external_sender_data)?;

    self.external_sender = Some(external_sender);
    debug!("External sender set.");

    self.create_pending_group()?;

    Ok(())
  }

  pub fn create_key_package(&mut self) -> Result<Vec<u8>, CreateKeyPackageError> {
    // Set lifetime to max time span: https://daveprotocol.com/#validation
    let lifetime = {
      const MAX_TIMESPAN_LIFETIME: [u8; 0x10] = [
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // not_before
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, // not_after
      ];
      Lifetime::tls_deserialize_exact_bytes(&MAX_TIMESPAN_LIFETIME)
        .expect("failed to deserialize statically defined lifetime")
    };

    // This key package is stored in the provider for later
    let key_package = KeyPackage::builder()
      .key_package_extensions(Extensions::empty())
      .leaf_node_capabilities(dave_protocol_version_to_capabilities(self.protocol_version).unwrap())
      .key_package_lifetime(lifetime)
      .build(
        self.ciphersuite,
        &self.provider,
        &self.signer,
        self.credential_with_key.clone(),
      )?;

    // Only the latest key package can be used to join, so delete the previous one
    if let Some(old_ref) = self.join_key_package_ref.take() {
      self
        .provider
        .storage()
        .delete_key_package(&old_ref)
        .map_err(|_| KeyPackageNewError::StorageError)?;
    }
    self.join_key_package_ref = Some(
      key_package
        .key_package()
        .hash_ref(self.provider.crypto())
        .map_err(KeyPackageNewError::LibraryError)?,
    );

    let buffer = key_package
      .key_package()
      .tls_serialize_detached()
      .expect("failed to serialize key package");

    debug!("Created key package for channel {}", self.channel_id());

    Ok(buffer)
  }

  fn create_pending_group(&mut self) -> Result<(), PendingGroupError> {
    let Some(external_sender) = &self.external_sender else {
      return Err(PendingGroupError::NoExternalSender);
    };

    let mls_group_create_config = MlsGroupCreateConfig::builder()
      .with_group_context_extensions(Extensions::single(Extension::ExternalSenders(vec![
        external_sender.clone(),
      ]))?)
      .ciphersuite(self.ciphersuite)
      .capabilities(dave_protocol_version_to_capabilities(self.protocol_version).unwrap())
      .use_ratchet_tree_extension(true)
      .wire_format_policy(PURE_PLAINTEXT_WIRE_FORMAT_POLICY)
      .build();

    let group = MlsGroup::new_with_group_id(
      &self.provider,
      &self.signer,
      &mls_group_create_config,
      self.group_id.clone(),
      self.credential_with_key.clone(),
    )?;

    self.group = Some(group);
    self.status = SessionStatus::PENDING;

    debug!("Created pending group for channel {}", self.channel_id());

    Ok(())
  }

  pub fn process_proposals(
    &mut self,
    operation_type: ProposalsOperationType,
    proposals: &[u8],
    expected_user_ids: Option<&[u64]>,
  ) -> Result<Option<CommitWelcome>, ProcessProposalsError> {
    let Some(group) = &mut self.group else {
      return Err(ProcessProposalsError::NoGroup);
    };

    debug!("Processing proposals, optype {:?}", operation_type);

    let proposals: Vec<u8> = VLBytes::tls_deserialize_exact_bytes(proposals)
      .map_err(ProcessProposalsError::DeserializeProposalFailed)?
      .into();

    if operation_type == ProposalsOperationType::APPEND {
      let mut remaining_bytes: &[u8] = &proposals;
      while !remaining_bytes.is_empty() {
        let (mls_message, leftover) = MlsMessageIn::tls_deserialize_bytes(remaining_bytes)
          .map_err(ProcessProposalsError::DeserializeMessageFailed)?;
        remaining_bytes = leftover;

        let protocol_message = mls_message
          .try_into_protocol_message()
          .map_err(ProcessProposalsError::MessageNotPrivateOrPublic)?;

        let ProtocolMessage::PublicMessage(public_message) = &protocol_message else {
          return Err(ProcessProposalsError::UnexpectedWireFormat);
        };

        if public_message.epoch() != group.epoch() {
          return Err(ProcessProposalsError::EpochMismatch);
        }

        if public_message.content_type() != ContentType::Proposal {
          return Err(ProcessProposalsError::UnexpectedContentType);
        }

        if !matches!(public_message.sender(), Sender::External(_)) {
          return Err(ProcessProposalsError::UnexpectedSenderType);
        }

        let processed_message = group.process_message(&self.provider, protocol_message)?;

        match processed_message.into_content() {
          ProcessedMessageContent::ProposalMessage(proposal) => {
            if !matches!(proposal.proposal(), Proposal::Add(_) | Proposal::Remove(_)) {
              return Err(ProcessProposalsError::UnexpectedProposalType);
            }

            if let Proposal::Add(add_proposal) = proposal.proposal() {
              let incoming_user_id = u64::from_be_bytes(
                add_proposal
                  .key_package()
                  .leaf_node()
                  .credential()
                  .serialized_content()
                  .try_into()
                  .map_err(ProcessProposalsError::CredentialContentConvertFailed)?,
              );

              debug!("Storing add proposal for user {incoming_user_id}");

              if let Some(ids) = expected_user_ids
                && !ids.contains(&incoming_user_id)
              {
                return Err(ProcessProposalsError::UnexpectedUser(incoming_user_id));
              }
            } else if let Proposal::Remove(remove_proposal) = proposal.proposal() {
              let leaf_index = remove_proposal.removed();
              let member = group.member(leaf_index);
              let outgoing_user_id = {
                if let Some(member) = member {
                  u64::from_be_bytes(
                    member
                      .serialized_content()
                      .try_into()
                      .unwrap_or([0, 0, 0, 0, 0, 0, 0, 0]),
                  )
                } else {
                  0u64
                }
              };
              debug!(
                "Storing remove proposal for user {outgoing_user_id} (leaf index: {leaf_index})",
              );
            }

            group
              .store_pending_proposal(self.provider.storage(), *proposal)
              .map_err(ProcessProposalsError::StorePendingProposalFailed)?;
          }
          _ => return Err(ProcessProposalsError::MessageNotProposal),
        }
      }
    } else {
      let mut remaining_bytes: &[u8] = &proposals;
      while !remaining_bytes.is_empty() {
        let (proposal_ref, leftover) = ProposalRef::tls_deserialize_bytes(remaining_bytes)
          .map_err(ProcessProposalsError::DeserializeProposalRefFailed)?;
        remaining_bytes = leftover;

        debug!("Removing pending proposal {:?}", proposal_ref);
        group.remove_pending_proposal(self.provider.storage(), &proposal_ref)?;
      }
    }

    // Revert to previous state if there arent any more pending proposals
    let queued_proposal = group.pending_proposals().next();
    if queued_proposal.is_none() {
      debug!("No proposals left to commit, reverting to previous state");
      group
        .clear_pending_commit(self.provider.storage())
        .map_err(ProcessProposalsError::RemovingPendingCommitFailed)?;
      self.pending_commit_bytes = None;
      if self.status == SessionStatus::AWAITING_RESPONSE {
        self.status = {
          if group.epoch().as_u64() != 0 {
            SessionStatus::ACTIVE
          } else {
            SessionStatus::PENDING
          }
        }
      }
      return Ok(None);
    }

    validate_projected_roster(group, group.pending_proposals(), None)?;

    if group.pending_commit().is_some() {
      warn!("A pending commit was already created! Removing...");
      group
        .clear_pending_commit(self.provider.storage())
        .map_err(ProcessProposalsError::RemovingPendingCommitFailed)?;
      self.pending_commit_bytes = None;
    }

    let (commit, welcome, _group_info) = group
      .commit_to_pending_proposals(&self.provider, &self.signer)
      .map_err(ProcessProposalsError::CommitToPendingProposalsFailed)?;

    self.status = SessionStatus::AWAITING_RESPONSE;

    let commit = commit
      .tls_serialize_detached()
      .expect("failed to serialize commit");
    self.pending_commit_bytes = Some(commit.clone());

    let welcome = welcome.map(|mls_message_out| {
      let MlsMessageBodyOut::Welcome(welcome) = mls_message_out.body() else {
        unreachable!("commit returned a non-welcome message as the welcome")
      };

      welcome
        .tls_serialize_detached()
        .expect("failed to serialize welcome")
    });

    Ok(Some(CommitWelcome { commit, welcome }))
  }

  pub fn process_welcome(
    &mut self,
    welcome: &[u8],
    recognized_user_ids: Option<&[u64]>,
  ) -> Result<(), ProcessWelcomeError> {
    // Our pending group is the only group at epoch 0, so any other group is already established
    if let Some(group) = &self.group
      && group.epoch().as_u64() != 0
    {
      return Err(ProcessWelcomeError::AlreadyInGroup);
    }

    let Some(external_sender) = &self.external_sender else {
      return Err(ProcessWelcomeError::NoExternalSender);
    };

    debug!("Processing welcome");

    let mls_group_config = MlsGroupJoinConfig::builder()
      .use_ratchet_tree_extension(true)
      .wire_format_policy(PURE_PLAINTEXT_WIRE_FORMAT_POLICY)
      .build();

    let welcome = Welcome::tls_deserialize_exact_bytes(welcome)?;

    let staged_join =
      StagedWelcome::build_from_welcome(&self.provider, &mls_group_config, welcome)?
        .replace_old_group()
        .build()?;

    if staged_join.group_context().group_id() != &self.group_id {
      return Err(ProcessWelcomeError::UnexpectedGroupId);
    }

    let external_senders = staged_join.group_context().extensions().external_senders();
    let Some(external_senders) = external_senders else {
      return Err(ProcessWelcomeError::ExpectedExternalSenderExtension);
    };

    let [join_external_sender] = external_senders.as_slice() else {
      return Err(ProcessWelcomeError::ExpectedOneExternalSender);
    };

    if join_external_sender != external_sender {
      return Err(ProcessWelcomeError::UnexpectedExternalSender);
    }

    validate_roster(staged_join.members().map(|member| member.credential))?;

    if let Some(ids) = recognized_user_ids {
      for member in staged_join.members() {
        let user_id = u64::from_be_bytes(
          member
            .credential
            .serialized_content()
            .try_into()
            .map_err(ProcessWelcomeError::CredentialContentConvertFailed)?,
        );

        if !ids.contains(&user_id) {
          return Err(ProcessWelcomeError::UnrecognizedUser(user_id));
        }
      }
    }

    if let Some(mut pending_group) = self.group.take() {
      pending_group
        .delete(self.provider.storage())
        .map_err(ProcessWelcomeError::DeletingPendingGroupFailed)?;
    }

    let group = staged_join.into_group(&self.provider)?;

    debug!(
      "Welcomed to group successfully, our leaf index is {:?}, our epoch is {:?}",
      group.own_leaf_index().u32(),
      group.epoch().as_u64()
    );
    self.group = Some(group);
    self.join_key_package_ref = None;
    self.pending_commit_bytes = None;
    self.status = SessionStatus::ACTIVE;

    Ok(())
  }

  pub fn process_commit(&mut self, commit: &[u8]) -> Result<bool, ProcessCommitError> {
    let Some(group) = &mut self.group else {
      warn!("Ignoring commit without a group");
      return Ok(false);
    };

    if self.status == SessionStatus::PENDING {
      warn!("Ignoring commit for a pending group without queued proposals");
      return Ok(false);
    }

    if group.pending_proposals().next().is_none() {
      return Err(ProcessCommitError::NoQueuedProposals);
    }

    debug!("Processing commit");

    let mls_message = MlsMessageIn::tls_deserialize_exact_bytes(commit)
      .map_err(ProcessCommitError::DeserializeMessage)?;

    let protocol_message = mls_message
      .try_into_protocol_message()
      .map_err(ProcessCommitError::MessageNotPrivateOrPublic)?;

    let is_own_commit = self.pending_commit_bytes.as_deref() == Some(commit);
    if group.epoch().as_u64() == 0 && !is_own_commit {
      return Err(ProcessCommitError::CommitBeforeWelcome);
    }

    if protocol_message.group_id().as_slice() != self.group_id.as_slice() {
      return Err(ProcessCommitError::MessageForDifferentGroup);
    }

    let ProtocolMessage::PublicMessage(public_message) = &protocol_message else {
      return Err(ProcessCommitError::UnexpectedWireFormat);
    };

    if public_message.epoch() != group.epoch() {
      return Err(ProcessCommitError::EpochMismatch);
    }

    if public_message.content_type() != ContentType::Commit {
      return Err(ProcessCommitError::UnexpectedContentType);
    }

    let Sender::Member(committer) = *public_message.sender() else {
      return Err(ProcessCommitError::UnexpectedSenderType);
    };

    match group.process_message(&self.provider, protocol_message) {
      Ok(message) => match message.into_content() {
        ProcessedMessageContent::StagedCommitMessage(staged_commit) => {
          validate_staged_commit(group, &staged_commit, committer)?;
          group.merge_staged_commit(&self.provider, *staged_commit)?;
        }
        _ => return Err(ProcessCommitError::ProcessedMessageNotStagedCommit),
      },
      Err(ProcessMessageError::InvalidCommit(StageCommitError::OwnCommit)) => {
        // This is our own commit, so merge our pending commit instead.
        match &self.pending_commit_bytes {
          Some(expected) if expected.as_slice() == commit => {
            debug!("Found own commit, merging pending commit instead.");
            let Some(staged_commit) = group.pending_commit() else {
              return Err(ProcessCommitError::NoPendingCommit);
            };
            validate_staged_commit(group, staged_commit, group.own_leaf_index())?;
            group.merge_pending_commit(&self.provider)?;
          }
          Some(_) => return Err(ProcessCommitError::OwnCommitMismatch),
          None => return Err(ProcessCommitError::NoPendingCommit),
        }
      }
      Err(error) => return Err(ProcessCommitError::ProcessingMessageFailed(error)),
    }
    self.pending_commit_bytes = None;

    debug!(
      "Commit processed successfully, our leaf index is {:?}, our epoch is {:?}",
      group.own_leaf_index().u32(),
      group.epoch().as_u64()
    );
    self.status = SessionStatus::ACTIVE;

    Ok(true)
  }

  pub fn prepare_transition(
    &mut self,
    transition_id: u16,
    protocol_version: u16,
  ) -> Result<(), TransitionError> {
    self.prepare_transition_kind(transition_id, protocol_version, false)
  }

  pub fn prepare_protocol_transition(
    &mut self,
    transition_id: u16,
    protocol_version: u16,
  ) -> Result<(), TransitionError> {
    self.prepare_transition_kind(transition_id, protocol_version, true)
  }

  pub fn prepare_mls_transition(
    &mut self,
    transition_id: u16,
    protocol_version: u16,
  ) -> Result<(), TransitionError> {
    self.prepare_transition_kind(transition_id, protocol_version, false)
  }

  fn prepare_transition_kind(
    &mut self,
    transition_id: u16,
    protocol_version: u16,
    protocol_only: bool,
  ) -> Result<(), TransitionError> {
    debug!("Preparing transition {transition_id} to protocol version {protocol_version}");

    if protocol_version == 0 {
      for decryptor in self.decryptors.values_mut() {
        decryptor.expire_key_ratchets();
      }
    } else if self.has_established_group() {
      // A nonzero MLS transition keeps the old decryptor usable until op22
      // executes; expiry (and thus the overlap window) starts at execute.
      let defer_expiry = !protocol_only && transition_id != 0;
      self.update_ratchets_deferred_expiry(defer_expiry)?;
    }

    if transition_id == 0 {
      self.apply_transition_kind(protocol_version, protocol_only)?;
      if !protocol_only {
        self.publish_pending_privacy_code().map_err(|error| TransitionError::UpdatingRatchetsFailed(error))?;
      }
    } else {
      if !protocol_only {
        self.pending_mls_transitions.push(transition_id);
      }
      self
        .pending_transitions
        .insert(transition_id, protocol_version);
    }

    Ok(())
  }

  pub fn execute_transition(&mut self, transition_id: u16) -> Result<bool, TransitionError> {
    let Some(protocol_version) = self.pending_transitions.remove(&transition_id) else {
      debug!("No prepared transition to execute for {transition_id}");
      return Ok(false);
    };

    debug!("Executing transition {transition_id} to protocol version {protocol_version}");
    let protocol_only = !self.pending_mls_transitions.contains(&transition_id);
    if !protocol_only && protocol_version != 0 {
      // Peers keep sending with the old key until their own execute; only now
      // does the superseded decryptor start its ten-second overlap window.
      // The executed epoch's manager (installed at prepare) stays unexpired.
      for decryptor in self.decryptors.values_mut() {
        decryptor.expire_superseded_key_ratchets();
      }
    }
    self.apply_transition_kind(protocol_version, protocol_only)?;
    if !protocol_only {
      self.pending_mls_transitions.retain(|&id| id != transition_id);
      self.publish_pending_privacy_code().map_err(|error| TransitionError::UpdatingRatchetsFailed(error))?;
    }

    Ok(true)
  }

  #[allow(dead_code)]
  fn apply_transition(&mut self, protocol_version: u16) -> Result<(), TransitionError> {
    self.apply_transition_kind(protocol_version, false)
  }

  fn apply_transition_kind(
    &mut self,
    protocol_version: u16,
    protocol_only: bool,
  ) -> Result<(), TransitionError> {
    if protocol_version == 0 {
      self.reset()?;
      self.encryptor.clear_key_ratchet();
      self.privacy_code.clear();
    } else if protocol_only {
      // A protocol-only execute must not install a pending MLS sending key.
    } else if self.has_established_group() {
      let ratchet = self.get_key_ratchet(self.user_id())?;
      self.encryptor.set_key_ratchet(ratchet);
    } else {
      // Reinitialized with no group yet, so there is no key to encrypt with
      self.encryptor.clear_key_ratchet();
    }

    Ok(())
  }

  fn has_established_group(&self) -> bool {
    self
      .group
      .as_ref()
      .is_some_and(|group| group.epoch().as_u64() != 0)
  }

  pub fn get_verification_code(&self, user_id: u64) -> Result<String, GetVerificationCodeError> {
    let fingerprints = self.get_key_fingerprint_pair(0, user_id)?;
    let output = pairwise_fingerprints_internal(fingerprints)?;
    let code = generate_displayable_code_internal(&output, 45, 5)?;
    Ok(code)
  }

  pub fn get_pairwise_fingerprint(
    &self,
    version: u16,
    user_id: u64,
  ) -> Result<Vec<u8>, GetPairwiseFingerprintError> {
    let fingerprints = self.get_key_fingerprint_pair(version, user_id)?;
    let pairwise_fingerprint = pairwise_fingerprints_internal(fingerprints)?;

    Ok(pairwise_fingerprint)
  }

  pub fn get_key_fingerprint_pair(
    &self,
    version: u16,
    user_id: u64,
  ) -> Result<[Vec<u8>; 2], GetPairwiseFingerprintError> {
    if self.status == SessionStatus::PENDING {
      return Err(GetPairwiseFingerprintError::NoEstablishedGroup);
    }
    let Some(group) = &self.group else {
      return Err(GetPairwiseFingerprintError::NoEstablishedGroup);
    };

    let our_uid = self.user_id();
    let their_uid = user_id;

    let member = group.members().find(|member| {
      let uid = u64::from_be_bytes(
        member
          .credential
          .serialized_content()
          .try_into()
          .unwrap_or([0, 0, 0, 0, 0, 0, 0, 0]),
      );
      uid == their_uid
    });

    let Some(member) = member else {
      return Err(GetPairwiseFingerprintError::UserNotInGroup);
    };

    Ok([
      generate_key_fingerprint(version, self.signer.public(), our_uid)?,
      generate_key_fingerprint(version, &member.signature_key, their_uid)?,
    ])
  }

  #[allow(dead_code)]
  fn update_ratchets(&mut self) -> Result<(), UpdateRatchetsError> {
    self.update_ratchets_deferred_expiry(false)
  }

  fn update_ratchets_deferred_expiry(
    &mut self,
    defer_expiry: bool,
  ) -> Result<(), UpdateRatchetsError> {
    let group = self
      .group
      .as_ref()
      .expect("update ratchets called without a group");
    debug!(
      "Updating MLS ratchets for {:?} users",
      group.members().count()
    );

    // Update decryptors
    for member in group.members() {
      let Ok(user_id_bytes) = TryInto::<[u8; 8]>::try_into(member.credential.serialized_content())
      else {
        warn!("Failed to get uid for member index {:?}", member.index);
        continue;
      };
      let uid = u64::from_be_bytes(user_id_bytes);

      // Exclude making a decryptor for ourselves
      if uid == self.user_id() {
        continue;
      }

      let ratchet = self.get_key_ratchet(uid)?;
      let passthrough_mode = self.passthrough_mode;
      let decryptor = self.decryptors.entry(uid).or_insert_with(|| {
        debug!("Creating decryptor for user {uid:?}");
        let mut decryptor = Decryptor::new();
        if passthrough_mode {
          decryptor.transition_to_passthrough_mode(true, 0);
        }
        decryptor
      });
      decryptor.transition_to_key_ratchet_deferred_expiry(ratchet, defer_expiry);
    }

    // Remove old decryptors
    let current_members: Vec<u64> = group
      .members()
      .map(|member| {
        u64::from_be_bytes(
          member
            .credential
            .serialized_content()
            .try_into()
            .unwrap_or([0, 0, 0, 0, 0, 0, 0, 0]),
        )
      })
      .collect();
    self
      .decryptors
      .retain(|&uid, _| current_members.contains(&uid));

    self.is_ready = true;

    Ok(())
  }

  fn publish_pending_privacy_code(&mut self) -> Result<(), UpdateRatchetsError> {
    let Some(group) = self.group.as_ref() else {
      return Ok(());
    };
    let epoch_authenticator = group.epoch_authenticator();
    let old_code = self.privacy_code.clone();
    self.privacy_code =
      generate_displayable_code_internal(epoch_authenticator.as_slice(), 30, 5).map_err(|error| {
        UpdateRatchetsError::GeneratingDisplayableCode(error)
      })?;
    if self.privacy_code != old_code {
      debug!("New Voice Privacy Code: {:?}", self.privacy_code);
    }
    Ok(())
  }

  fn get_key_ratchet(&self, user_id: u64) -> Result<HashRatchet, UpdateRatchetsError> {
    if self.status == SessionStatus::PENDING {
      return Err(UpdateRatchetsError::NoEstablishedGroup);
    }
    let Some(group) = &self.group else {
      return Err(UpdateRatchetsError::NoEstablishedGroup);
    };

    let base_secret = group
      .export_secret(
        self.provider.crypto(),
        USER_MEDIA_KEY_BASE_LABEL,
        &user_id.to_le_bytes(),
        AES_GCM_128_KEY_BYTES,
      )
      .map_err(UpdateRatchetsError::ExportingSecretFailed)?;

    trace!("Got base secret for user {:?}", user_id);
    Ok(HashRatchet::new(base_secret))
  }

  pub fn encrypt<'a>(
    &mut self,
    media_type: MediaType,
    codec: Codec,
    packet: &'a [u8],
  ) -> Result<Cow<'a, [u8]>, EncryptError> {
    if !self.is_ready {
      return Err(EncryptError::NotReady);
    }

    // Return the packet back to the client (passthrough) if the packet is an opus silence packet
    // This may change in the future, see: https://daveprotocol.com/#silence-packets
    if codec == Codec::OPUS && packet == OPUS_SILENCE_PACKET {
      return Ok(Cow::Borrowed(packet));
    }

    let mut encrypted_packet = Vec::new();
    self.encrypt_into(media_type, codec, packet, &mut encrypted_packet)?;

    Ok(Cow::Owned(encrypted_packet))
  }

  pub fn encrypt_into(
    &mut self,
    media_type: MediaType,
    codec: Codec,
    packet: &[u8],
    encrypted_packet: &mut Vec<u8>,
  ) -> Result<(), EncryptError> {
    if !self.is_ready {
      return Err(EncryptError::NotReady);
    }

    // Return the packet back to the client (passthrough) if the packet is an opus silence packet
    // This may change in the future, see: https://daveprotocol.com/#silence-packets
    if codec == Codec::OPUS && packet == OPUS_SILENCE_PACKET {
      encrypted_packet.clear();
      encrypted_packet.extend_from_slice(packet);
      return Ok(());
    }

    match self
      .encryptor
      .encrypt_to_vec(&media_type, codec, packet, encrypted_packet)
    {
      Err(EncryptorEncryptError::MissingKeyRatchet) => Err(EncryptError::NotReady),
      result => Ok(result?),
    }
  }

  pub fn encrypt_opus<'a>(&mut self, packet: &'a [u8]) -> Result<Cow<'a, [u8]>, EncryptError> {
    self.encrypt(MediaType::AUDIO, Codec::OPUS, packet)
  }

  pub fn get_encryption_stats(&self, media_type: Option<MediaType>) -> Option<&EncryptionStats> {
    Some(&self.encryptor.stats[media_type.unwrap_or(MediaType::AUDIO) as usize])
  }

  pub fn decrypt(
    &mut self,
    user_id: u64,
    media_type: MediaType,
    packet: &[u8],
  ) -> Result<Vec<u8>, DecryptError> {
    if !self.decryptors.contains_key(&user_id) {
      return Err(DecryptError::NoDecryptorForUser);
    }
    let mut frame = vec![0u8; Decryptor::get_max_plaintext_byte_size(media_type, packet.len())];
    let frame_length = self.decrypt_into(user_id, media_type, packet, &mut frame)?;

    frame.truncate(frame_length);
    Ok(frame)
  }

  pub fn decrypt_into(
    &mut self,
    user_id: u64,
    media_type: MediaType,
    packet: &[u8],
    frame: &mut [u8],
  ) -> Result<usize, DecryptError> {
    let Some(decryptor) = self.decryptors.get_mut(&user_id) else {
      return Err(DecryptError::NoDecryptorForUser);
    };

    Ok(decryptor.decrypt(media_type, packet, frame)?)
  }

  pub fn get_decryption_stats(
    &self,
    user_id: u64,
    media_type: MediaType,
  ) -> Result<Option<&DecryptionStats>, NoDecryptorForUser> {
    let Some(decryptor) = self.decryptors.get(&user_id) else {
      return Err(NoDecryptorForUser);
    };

    Ok(Some(&decryptor.stats[media_type as usize]))
  }

  pub fn get_user_ids(&self) -> Option<Vec<u64>> {
    self.group.as_ref().map(|group| {
      group
        .members()
        .map(|member| {
          u64::from_be_bytes(
            member
              .credential
              .serialized_content()
              .try_into()
              .unwrap_or([0, 0, 0, 0, 0, 0, 0, 0]),
          )
        })
        .collect()
    })
  }

  pub fn can_passthrough(&self, user_id: u64) -> bool {
    let Some(decryptor) = self.decryptors.get(&user_id) else {
      return false;
    };

    decryptor.can_passthrough()
  }

  pub fn set_passthrough_mode(&mut self, passthrough_mode: bool, transition_expiry: Option<u32>) {
    self.passthrough_mode = passthrough_mode;
    for decryptor in self.decryptors.values_mut() {
      decryptor
        .transition_to_passthrough_mode(passthrough_mode, transition_expiry.unwrap_or(10) as usize);
    }
  }
}

fn validate_roster(roster: impl IntoIterator<Item = Credential>) -> Result<(), RosterError> {
  let mut user_ids = HashSet::new();
  for credential in roster {
    if credential.credential_type() != CredentialType::Basic {
      return Err(RosterError::UnexpectedCredentialType);
    }
    let user_id = u64::from_be_bytes(
      credential
        .serialized_content()
        .try_into()
        .map_err(RosterError::CredentialContentConvertFailed)?,
    );
    if !user_ids.insert(user_id) {
      return Err(RosterError::DuplicateUser(user_id));
    }
  }
  Ok(())
}

fn validate_projected_roster<'a>(
  group: &MlsGroup,
  proposals: impl Iterator<Item = &'a QueuedProposal>,
  update_path: Option<(LeafNodeIndex, &LeafNode)>,
) -> Result<(), RosterError> {
  let mut roster: HashMap<LeafNodeIndex, Credential> = group
    .members()
    .map(|member| (member.index, member.credential))
    .collect();
  let mut added = Vec::new();

  for queued_proposal in proposals {
    match queued_proposal.proposal() {
      Proposal::Add(add_proposal) => {
        added.push(add_proposal.key_package().leaf_node().credential().clone());
      }
      Proposal::Remove(remove_proposal) => {
        roster.remove(&remove_proposal.removed());
      }
      Proposal::Update(update_proposal) => {
        if let Sender::Member(index) = queued_proposal.sender() {
          roster.insert(*index, update_proposal.leaf_node().credential().clone());
        }
      }
      _ => {}
    }
  }

  if let Some((committer, leaf_node)) = update_path {
    roster.insert(committer, leaf_node.credential().clone());
  }

  validate_roster(roster.into_values().chain(added))
}

fn validate_staged_commit(
  group: &MlsGroup,
  staged_commit: &StagedCommit,
  committer: LeafNodeIndex,
) -> Result<(), ProcessCommitError> {
  if staged_commit
    .queued_proposals()
    .any(|proposal| proposal.proposal_or_ref_type() != ProposalOrRefType::Reference)
  {
    return Err(ProcessCommitError::UnexpectedNonRefProposal);
  }

  let update_path = staged_commit
    .update_path_leaf_node()
    .map(|leaf_node| (committer, leaf_node));
  validate_projected_roster(group, staged_commit.queued_proposals(), update_path)?;

  Ok(())
}

impl Debug for DaveSession {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("DaveSession")
      .field("protocol_version", &self.protocol_version)
      .field("user_id", &self.user_id())
      .field("channel_id", &self.channel_id())
      .field("is_ready", &self.is_ready)
      .field("status", &self.status)
      .finish()
  }
}

impl Drop for DaveSession {
  fn drop(&mut self) {
    self.wipe_storage();
  }
}
