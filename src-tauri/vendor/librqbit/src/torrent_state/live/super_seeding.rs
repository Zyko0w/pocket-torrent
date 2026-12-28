//! Super-partage (BEP 16), ajouté pour Pocket Torrent : le premier partageur d'un torrent cache
//! qu'il a tout, et propose à chaque pair des pièces que les autres n'ont pas. Une nouvelle n'est
//! proposée à ce pair que lorsqu'il a transmis la précédente à quelqu'un d'autre : la source
//! envoie à peu près une copie complète au lieu de plusieurs avant que l'essaim se suffise.
//!
//! Décidé à l'ouverture de chaque connexion (`PeerHandler::super_seeding`), seulement quand
//! toutes les pièces sont là. Une pièce demandée sans avoir été proposée est servie quand même.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use peer_binary_protocol::Message;
use tokio::sync::Notify;
use tracing::trace;

use crate::peer_connection::WriterRequest;
use crate::type_aliases::BF;

use super::{TorrentStateLive, peer::PeerTx};

/// Pièces proposées à la fois à un pair ; davantage s'il est seul (personne à qui transmettre).
const OFFERS: usize = 2;
const OFFERS_ALONE: usize = 8;
/// Attente au plus qu'un pair transmette une pièce, ou s'intéresse à celle qu'on lui propose.
const PATIENCE: Duration = Duration::from_secs(60);
/// Un pair qui n'a rien annoncé après ce délai n'a aucune pièce.
const BITFIELD_WAIT: Duration = Duration::from_secs(2);
/// Écart au moins entre deux tours, pour ne pas recalculer à chaque « have » reçu.
const MIN_INTERVAL: Duration = Duration::from_millis(50);

struct Offer {
    piece: usize,
    offered_at: Instant,
    /// Depuis quand le pair a la pièce, ou l'a demandée. Beaucoup de clients (le nôtre aussi)
    /// n'envoient pas de « have » à celui qui leur a annoncé la pièce : sans compter la demande,
    /// on attendrait toujours.
    received_at: Option<Instant>,
}

struct PeerOffers {
    /// Pas de proposition avant ce moment (le pair n'a pas encore dit ce qu'il a).
    ready_at: Instant,
    offers: Vec<Offer>,
    /// Pièces déjà annoncées à ce pair.
    revealed: HashSet<usize>,
}

/// Ce qu'un tour a besoin de savoir d'un pair connecté.
struct PeerView {
    addr: SocketAddr,
    bitfield: BF,
    interested: bool,
    complete: bool,
}

#[derive(Default)]
struct Plan {
    peers: HashMap<SocketAddr, PeerOffers>,
    /// Nombre de fois où chaque pièce a été proposée, tous pairs confondus.
    offered: Vec<u32>,
}

impl Plan {
    /// Fait avancer chaque pair et renvoie les pièces à annoncer.
    fn round(
        &mut self,
        now: Instant,
        views: &[PeerView],
        total_pieces: usize,
        availability: impl Fn(usize) -> u16,
    ) -> Vec<(SocketAddr, usize)> {
        self.offered.resize(total_pieces, 0);
        let downloading = views.iter().filter(|v| !v.complete).count();
        let mut announce = Vec::new();
        for view in views.iter().filter(|v| !v.complete) {
            let Some(peer) = self.peers.get_mut(&view.addr) else {
                continue;
            };
            if now < peer.ready_at {
                continue;
            }
            let alone = downloading <= 1;
            let has = |piece: usize| view.bitfield.get(piece).is_some_and(|b| *b);
            peer.offers.retain_mut(|offer| {
                let own = has(offer.piece);
                if availability(offer.piece) > u16::from(own) {
                    return false; // vue chez un autre : transmise
                }
                if own {
                    offer.received_at.get_or_insert(now);
                }
                match offer.received_at {
                    Some(at) => !alone && now.duration_since(at) < PATIENCE,
                    // pas encore demandée, ou jamais (fichier non choisi par le pair)
                    None => view.interested || now.duration_since(offer.offered_at) < PATIENCE,
                }
            });
            let wanted = if alone { OFFERS_ALONE } else { OFFERS };
            while peer.offers.len() < wanted {
                // la moins répandue, puis la moins proposée
                let next = (0..total_pieces)
                    .filter(|piece| !has(*piece) && !peer.revealed.contains(piece))
                    .min_by_key(|&piece| {
                        let offered = self.offered.get(piece).copied().unwrap_or(0);
                        (
                            u32::from(availability(piece)).saturating_add(offered),
                            offered,
                        )
                    });
                let Some(piece) = next else { break };
                if let Some(count) = self.offered.get_mut(piece) {
                    *count = count.saturating_add(1);
                }
                peer.revealed.insert(piece);
                peer.offers.push(Offer {
                    piece,
                    offered_at: now,
                    received_at: None,
                });
                announce.push((view.addr, piece));
            }
        }
        announce
    }
}

#[derive(Default)]
pub(super) struct SuperSeeder {
    plan: Mutex<Plan>,
    notify: Notify,
}

impl SuperSeeder {
    pub fn connected(&self, addr: SocketAddr) {
        self.plan.lock().peers.insert(
            addr,
            PeerOffers {
                ready_at: Instant::now() + BITFIELD_WAIT,
                offers: Vec::new(),
                revealed: HashSet::new(),
            },
        );
        self.notify.notify_one();
    }

    pub fn disconnected(&self, addr: SocketAddr) {
        self.plan.lock().peers.remove(&addr);
        self.notify.notify_one();
    }

    pub fn bitfield_received(&self, addr: SocketAddr) {
        if let Some(peer) = self.plan.lock().peers.get_mut(&addr) {
            peer.ready_at = Instant::now();
        }
        self.notify.notify_one();
    }

    /// Ce pair demande un bloc de cette pièce.
    pub fn requested(&self, addr: SocketAddr, piece: usize) {
        let mut plan = self.plan.lock();
        let offer = plan
            .peers
            .get_mut(&addr)
            .and_then(|peer| peer.offers.iter_mut().find(|o| o.piece == piece));
        if let Some(offer) = offer
            && offer.received_at.is_none()
        {
            offer.received_at = Some(Instant::now());
            self.notify.notify_one();
        }
    }

    /// Un pair a une pièce de plus.
    pub fn wake(&self) {
        self.notify.notify_one();
    }

    fn is_idle(&self) -> bool {
        self.plan.lock().peers.is_empty()
    }
}

impl TorrentStateLive {
    pub(crate) fn has_every_piece(&self) -> bool {
        self.get_approx_have_bytes() >= self.lengths.total_length()
    }

    pub(super) fn super_seeding_active(&self) -> bool {
        self.shared.is_super_seeding() && self.has_every_piece()
    }

    pub(super) async fn task_super_seeder(self: Arc<Self>) -> crate::Result<()> {
        loop {
            let notified = self.super_seeder.notify.notified();
            if self.super_seeder.is_idle() {
                notified.await;
            } else {
                let _ = tokio::time::timeout(Duration::from_secs(1), notified).await;
            }
            self.super_seeding_round();
            tokio::time::sleep(MIN_INTERVAL).await;
        }
    }

    fn super_seeding_round(&self) {
        if self.super_seeder.is_idle() {
            return;
        }
        let total_pieces = self.lengths.total_pieces() as usize;
        // les pairs d'abord, sans tenir le verrou des propositions (pris depuis leurs tâches)
        let mut senders: HashMap<SocketAddr, PeerTx> = HashMap::new();
        let mut views = Vec::new();
        for entry in &self.peers.states {
            let Some(live) = entry.value().get_live() else {
                continue;
            };
            senders.insert(*entry.key(), live.tx.clone());
            views.push(PeerView {
                addr: *entry.key(),
                bitfield: live.bitfield.clone(),
                interested: live.peer_interested,
                complete: live.seeder,
            });
        }
        let announce =
            self.super_seeder
                .plan
                .lock()
                .round(Instant::now(), &views, total_pieces, |piece| {
                    self.availability.get(piece)
                });
        for (addr, piece) in announce {
            if let (Some(tx), Ok(piece)) = (senders.get(&addr), u32::try_from(piece)) {
                trace!(peer = %addr, piece, "super seeding");
                let _ = tx.send(WriterRequest::Message(Message::Have(piece)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIECES: usize = 16;

    struct Swarm {
        plan: Plan,
        views: Vec<PeerView>,
        now: Instant,
    }

    impl Swarm {
        fn new(peers: u16) -> Self {
            let now = Instant::now();
            let mut plan = Plan::default();
            let views = (1..=peers)
                .map(|port| {
                    let addr = SocketAddr::from(([127, 0, 0, 1], port));
                    plan.peers.insert(
                        addr,
                        PeerOffers {
                            ready_at: now,
                            offers: Vec::new(),
                            revealed: HashSet::new(),
                        },
                    );
                    PeerView {
                        addr,
                        bitfield: BF::from_boxed_slice(vec![0u8; PIECES / 8].into_boxed_slice()),
                        interested: true,
                        complete: false,
                    }
                })
                .collect();
            Self { plan, views, now }
        }

        /// Pièces annoncées ce tour, par pair.
        fn round(&mut self) -> Vec<Vec<usize>> {
            let counts: Vec<u16> = (0..PIECES)
                .map(|p| self.views.iter().map(|v| u16::from(v.bitfield[p])).sum())
                .collect();
            let sent = self
                .plan
                .round(self.now, &self.views, PIECES, |p| counts[p]);
            self.views
                .iter()
                .map(|v| {
                    sent.iter()
                        .filter(|(a, _)| *a == v.addr)
                        .map(|(_, p)| *p)
                        .collect()
                })
                .collect()
        }

        fn give(&mut self, peer: usize, piece: usize) {
            self.views[peer].bitfield.set(piece, true);
        }
    }

    #[test]
    fn each_peer_gets_different_pieces() {
        let mut swarm = Swarm::new(3);
        let sent = swarm.round();
        assert!(sent.iter().all(|pieces| pieces.len() == OFFERS), "{sent:?}");
        let all: HashSet<usize> = sent.iter().flatten().copied().collect();
        assert_eq!(
            all.len(),
            3 * OFFERS,
            "aucune pièce proposée deux fois : {sent:?}"
        );
        assert!(
            swarm.round().iter().all(Vec::is_empty),
            "rien de plus sans nouvelle"
        );
    }

    #[test]
    fn next_piece_waits_until_the_previous_one_is_passed_on() {
        let mut swarm = Swarm::new(2);
        let first = swarm.round()[0][0];
        swarm.give(0, first);
        assert!(
            swarm.round()[0].is_empty(),
            "reçue mais pas encore transmise"
        );
        swarm.give(1, first);
        // l'autre client n'a pas à redire qu'il a ce qu'on lui a annoncé
        swarm.views[0].bitfield.set(first, false);
        let next = swarm.round();
        assert_eq!(next[0].len(), 1, "transmise : une nouvelle");
        assert!(
            next[1].is_empty(),
            "l'autre a toujours ses deux pièces à prendre"
        );
    }

    #[test]
    fn a_selfish_or_uninterested_peer_is_not_stuck_forever() {
        let mut swarm = Swarm::new(2);
        let first = swarm.round()[0][0];
        swarm.give(0, first);
        swarm.views[1].interested = false;
        assert!(swarm.round().iter().all(Vec::is_empty));
        swarm.now += PATIENCE;
        let sent = swarm.round();
        assert_eq!(sent[0].len(), 1, "gardée pour lui : la suite quand même");
        assert_eq!(
            sent[1].len(),
            OFFERS,
            "pièces dont il ne veut pas : d'autres proposées"
        );
    }

    #[test]
    fn a_lone_peer_receives_everything() {
        let mut swarm = Swarm::new(1);
        let mut received = HashSet::new();
        for _ in 0..PIECES {
            for piece in swarm.round()[0].clone() {
                assert!(received.insert(piece));
                swarm.give(0, piece);
            }
        }
        assert_eq!(received.len(), PIECES);
    }
}
