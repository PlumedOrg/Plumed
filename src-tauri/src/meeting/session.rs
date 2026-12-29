//! The state of one meeting, independent of the audio source and the models:
//! chunk words and speaker probabilities come in, transcript lines go out.

use super::speakers::SpeakerTrack;
use super::transcript::{Line, Transcript};
use super::voices::{Match, Target};
use super::words::TimedWord;

/// How long the end of a chunk is held back when its cut may be repeated: a
/// forced cut repeats this much audio at the head of the next chunk (see
/// `audio::chunking`), whose words replace the held ones. A clean cut
/// (`tail_final`) holds nothing.
const HOLD_SECS: f64 = 1.0;

pub struct MeetingCore {
    /// Transcribed words not yet in the transcript, in time order.
    pending: Vec<TimedWord>,
    /// Pending words starting from here may still be replaced by the next chunk.
    stable_until: f64,
    finished: bool,
    speakers: SpeakerTrack,
    /// Voice id of each diarization slot, given when it is first needed.
    slot_voice: Vec<Option<usize>>,
    next_voice: usize,
    last_speaker: usize,
    /// Voices were merged since `take_relabeled`: past lines changed.
    relabeled: bool,
    pub transcript: Transcript,
}

impl MeetingCore {
    pub fn new(speakers: SpeakerTrack) -> Self {
        Self {
            pending: Vec::new(),
            stable_until: 0.0,
            finished: false,
            slot_voice: vec![None; speakers.num_speakers()],
            speakers,
            next_voice: 0,
            last_speaker: 0,
            relabeled: false,
            transcript: Transcript::default(),
        }
    }

    /// Continues a backed up transcript: the next audio comes from frame
    /// `frame` of the timeline on. `slot_voice` is the backed up voice of
    /// each slot, when the diarization model is unchanged: the slots keep
    /// their voices and new ones get ids above every restored voice.
    /// Otherwise new slots get new voices (unless `link` finds them among
    /// the old ones).
    pub fn resume(
        &mut self,
        lines: Vec<Line>,
        frame: usize,
        slot_voice: Option<Vec<Option<usize>>>,
    ) {
        self.last_speaker = lines.last().map_or(0, |line| line.speaker);
        self.next_voice = lines.iter().map(|line| line.speaker + 1).max().unwrap_or(0);
        if let Some(mapping) = slot_voice {
            if mapping.len() == self.slot_voice.len() {
                self.next_voice = self.next_voice.max(
                    mapping
                        .iter()
                        .flatten()
                        .map(|voice| voice + 1)
                        .max()
                        .unwrap_or(0),
                );
                self.slot_voice = mapping;
            }
        }
        self.transcript.lines = lines;
        self.speakers.skip_to(frame);
    }

    /// The voice id of each slot, to back up with the transcript.
    pub fn slot_voice(&self) -> &[Option<usize>] {
        &self.slot_voice
    }

    /// Adds the words of the chunk `[chunk_start, chunk_end)`, whose first
    /// `overlap_secs` repeat the end of the previous chunk. A word heard by
    /// both chunks (their times overlap) is kept from the new chunk when that
    /// one heard it finish after the previous chunk's audio end (the old chunk
    /// truncated it at the cut), otherwise from the old one (heard whole, with
    /// more left context). `tail_final` marks a clean cut (silence or end of
    /// stream): nothing repeats this chunk's end, so its held last second is
    /// released at once instead of waiting for the next chunk.
    pub fn add_chunk(
        &mut self,
        words: Vec<TimedWord>,
        chunk_start: f64,
        chunk_end: f64,
        overlap_secs: f64,
        tail_final: bool,
    ) {
        // Audio end of the previous chunk: the new chunk repeats up to here.
        let previous_end = chunk_start + overlap_secs;
        let overlaps = |a: &TimedWord, b: &TimedWord| a.start < b.end && b.start < a.end;
        // Drop old words starting in the previous chunk's trailing pad, and the
        // old versions a new word proves truncated (it finishes after the
        // previous chunk's audio end).
        self.pending.retain(|old| {
            old.start < previous_end
                && !words
                    .iter()
                    .any(|new| new.end > previous_end && overlaps(old, new))
        });
        // Drop the new duplicates of old words still held (heard whole by both).
        let new_words: Vec<TimedWord> = words
            .into_iter()
            .filter(|new| !self.pending.iter().any(|old| overlaps(old, new)))
            .collect();
        self.pending.extend(new_words);
        self.pending.sort_by(|a, b| a.start.total_cmp(&b.start));
        self.stable_until = if tail_final {
            chunk_end
        } else {
            chunk_end - HOLD_SECS
        };
        self.finished = false;
    }

    /// Speaker rows from absolute row `frame` on (see `SpeakerTrack::push_at`).
    pub fn add_speaker_probs(&mut self, frame: usize, rows: &[f32]) {
        self.speakers.push_at(frame, rows);
    }

    /// Silence rows up to absolute frame `frame`: a wall-clock gap where no
    /// audio was captured (see `SpeakerTrack::fill_silence_to`).
    pub fn fill_silence_to(&mut self, frame: usize) {
        self.speakers.fill_silence_to(frame);
    }

    /// The absolute frame up to which the speakers are known.
    pub fn covered_frame(&self) -> usize {
        self.speakers.frames_end()
    }

    /// The audio has ended (for now): no chunk will replace the held words.
    /// A later recording continues the meeting through `add_chunk`.
    pub fn finish(&mut self) {
        self.finished = true;
    }

    /// Moves to the transcript every pending word that is settled (not held
    /// back) and whose speakers are known. Returns the indices of the lines
    /// that changed, in increasing order.
    pub fn release(&mut self) -> Vec<usize> {
        let covered = self.speakers.covered_secs();
        let settled = self
            .pending
            .iter()
            .take_while(|w| (self.finished || w.start < self.stable_until) && w.end <= covered)
            .count();
        let mut changed: Vec<usize> = Vec::new();
        let settled: Vec<TimedWord> = self.pending.drain(..settled).collect();
        for word in settled {
            let speaker = match self.speakers.speaker_of(word.start, word.end) {
                Some(slot) => self.voice_of(slot),
                None => self.last_speaker,
            };
            self.last_speaker = speaker;
            let line = self.transcript.push(speaker, &word);
            if changed.last() != Some(&line) {
                changed.push(line);
            }
        }
        let oldest_needed = self.pending.first().map_or(covered, |w| w.start);
        self.speakers.drop_before(oldest_needed);
        changed
    }

    fn voice_of(&mut self, slot: usize) -> usize {
        *self.slot_voice[slot].get_or_insert_with(|| {
            self.next_voice += 1;
            self.next_voice - 1
        })
    }

    /// A slot sounds like another slot or voice: they become one voice,
    /// the older id. Returns the merge `(from, into)` when there was one.
    pub fn link(&mut self, found: Match) -> Option<(usize, usize)> {
        let target = match found.like {
            Target::Slot(other) => self.slot_voice[other],
            Target::Voice(voice) => Some(voice),
        };
        match (self.slot_voice[found.slot], target) {
            (Some(a), Some(b)) if a != b => {
                let (from, into) = (a.max(b), a.min(b));
                self.merge(from, into);
                Some((from, into))
            }
            (Some(_), Some(_)) => None,
            (None, Some(voice)) => {
                self.slot_voice[found.slot] = Some(voice);
                None
            }
            (_, None) => {
                // a slot never needs a voice before its first word
                let voice = self.voice_of(found.slot);
                if let Target::Slot(other) = found.like {
                    self.slot_voice[other] = Some(voice);
                }
                None
            }
        }
    }

    fn merge(&mut self, from: usize, into: usize) {
        for voice in self.slot_voice.iter_mut().flatten() {
            if *voice == from {
                *voice = into;
            }
        }
        if self.last_speaker == from {
            self.last_speaker = into;
        }
        self.transcript.relabel(from, into);
        self.relabeled = true;
    }

    /// Whether voices were merged since the last call (the line indices
    /// of `release` no longer tell what changed).
    pub fn take_relabeled(&mut self) -> bool {
        std::mem::take(&mut self.relabeled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 0.1;

    fn word(start: f64, text: &str) -> TimedWord {
        timed(start, start + 0.4, text)
    }

    fn timed(start: f64, end: f64, text: &str) -> TimedWord {
        TimedWord {
            start,
            end,
            text: text.into(),
        }
    }

    /// Rows for `secs` seconds where only `speaker` (of 2) talks.
    fn rows(speaker: usize, secs: f64) -> Vec<f32> {
        let mut row = [0.0f32; 2];
        row[speaker] = 0.9;
        (0..(secs / FRAME).round() as usize)
            .flat_map(|_| row)
            .collect()
    }

    fn texts(core: &MeetingCore) -> Vec<(usize, &str)> {
        core.transcript
            .lines
            .iter()
            .map(|l| (l.speaker, l.text.as_str()))
            .collect()
    }

    #[test]
    fn words_wait_for_the_diarization_then_split_by_speaker() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        core.add_chunk(
            vec![
                word(0.5, "Bonjour."),
                word(2.5, "Salut."),
                word(3.5, "Ça va ?"),
            ],
            0.0,
            10.0,
            0.0,
            false,
        );
        assert!(core.release().is_empty()); // no speakers known yet
        core.add_speaker_probs(0, &rows(0, 2.0));
        assert_eq!(core.release(), vec![0]);
        assert_eq!(texts(&core), vec![(0, "Bonjour.")]);
        core.add_speaker_probs(20, &rows(1, 3.0));
        assert_eq!(core.release(), vec![1]);
        assert_eq!(texts(&core), vec![(0, "Bonjour."), (1, "Salut. Ça va ?")]);
    }

    #[test]
    fn a_word_waiting_for_the_diarization_is_released_by_a_wall_clock_gap() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        core.add_chunk(vec![word(8.0, "avant")], 0.0, 10.0, 0.0, true);
        core.add_speaker_probs(0, &rows(0, 5.0)); // the diarization is only up to 5 s
        assert!(core.release().is_empty(), "8 s is not covered yet");
        // a 10 s wall-clock gap: silence rows up to 20 s (frame 200)
        core.fill_silence_to(200);
        assert_eq!(core.covered_frame(), 200);
        assert_eq!(core.release(), vec![0]);
        // no one is heard in the gap: the word goes to the previous speaker
        assert_eq!(texts(&core), vec![(0, "avant")]);
    }

    #[test]
    fn a_word_in_silence_goes_to_the_previous_speaker() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        core.add_chunk(
            vec![word(1.5, "Paul"), word(2.5, "hum")],
            0.0,
            10.0,
            0.0,
            false,
        );
        let mut probs = rows(1, 2.0);
        probs.extend(vec![0.0; 20 * 2]); // 2 s of silence
        core.add_speaker_probs(0, &probs);
        core.release();
        // slot 1 speaks first: voice 0
        assert_eq!(texts(&core), vec![(0, "Paul hum")]);
    }

    #[test]
    fn the_end_of_a_chunk_waits_for_the_next_one_or_the_finish() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        core.add_speaker_probs(0, &rows(0, 30.0));
        core.add_chunk(
            vec![word(1.0, "un"), word(9.5, "deux")],
            0.0,
            10.0,
            0.0,
            false,
        );
        core.release();
        assert_eq!(texts(&core), vec![(0, "un")]);
        core.finish();
        core.release();
        // the 8.5 s pause between the words splits them into two lines
        assert_eq!(texts(&core), vec![(0, "un"), (0, "deux")]);
    }

    #[test]
    fn a_clean_cut_releases_its_tail_without_waiting_for_the_next_chunk() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        core.add_speaker_probs(0, &rows(0, 30.0));
        // silence cut: the next chunk repeats nothing, the tail is final
        core.add_chunk(
            vec![word(1.0, "un"), word(9.5, "deux")],
            0.0,
            10.0,
            0.0,
            true,
        );
        core.release();
        // the 8.5 s pause between the words splits them into two lines
        assert_eq!(texts(&core), vec![(0, "un"), (0, "deux")]);
    }

    #[test]
    fn a_forced_cut_overlap_keeps_each_word_once() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        core.add_speaker_probs(0, &rows(0, 30.0));
        // the first chunk ends mid-word at 10 s; the second starts at 9 s
        core.add_chunk(
            vec![word(8.0, "avant"), word(9.2, "pareil"), word(9.8, "coup")],
            0.0,
            10.0,
            0.0,
            false,
        );
        core.add_chunk(
            vec![word(9.2, "pareil"), word(9.8, "coupé"), word(11.0, "après")],
            9.0,
            20.0,
            1.0,
            false,
        );
        core.finish();
        core.release();
        assert_eq!(texts(&core), vec![(0, "avant pareil coupé après")]);
    }

    #[test]
    fn a_long_word_straddling_a_forced_cut_is_taken_whole_from_the_next_chunk() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        core.add_speaker_probs(0, &rows(0, 30.0));
        // the first chunk ends at 10 s mid-word: the word starts at 9.3 s and
        // the cut truncates it; the second chunk starts at 9 s (1 s overlap)
        // and hears it whole, to 10.4 s
        core.add_chunk(
            vec![word(8.0, "avant"), timed(9.3, 10.0, "électro")],
            0.0,
            10.0,
            0.0,
            false,
        );
        core.add_chunk(
            vec![
                timed(9.3, 10.4, "électroencéphalogramme"),
                word(11.0, "après"),
            ],
            9.0,
            20.0,
            1.0,
            true,
        );
        core.finish();
        core.release();
        assert_eq!(
            texts(&core),
            vec![(0, "avant électroencéphalogramme après")]
        );
    }

    #[test]
    fn a_resumed_transcript_keeps_its_slot_voices() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        let before = vec![
            Line {
                speaker: 0,
                start: 0.0,
                end: 5.0,
                text: "Un.".into(),
            },
            Line {
                speaker: 1,
                start: 6.0,
                end: 9.0,
                text: "Deux.".into(),
            },
        ];
        // before the crash, slot 0 was voice 1 and slot 1 was voice 0
        core.resume(before, 500, Some(vec![Some(1), Some(0)]));
        core.add_chunk(vec![word(50.5, "Après.")], 50.0, 60.0, 0.0, false);
        core.add_speaker_probs(500, &rows(0, 2.0));
        core.finish();
        core.release();
        // slot 0 keeps its old voice 1, instead of a fresh id
        assert_eq!(texts(&core), vec![(0, "Un."), (1, "Deux."), (1, "Après.")]);
    }

    #[test]
    fn a_resumed_mapping_raises_the_next_voice() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        let before = vec![Line {
            speaker: 0,
            start: 0.0,
            end: 5.0,
            text: "Un.".into(),
        }];
        // slot 0 had voice 3 (a merge), slot 1 never spoke
        core.resume(before, 500, Some(vec![Some(3), None]));
        core.add_chunk(vec![word(50.5, "Après.")], 50.0, 60.0, 0.0, false);
        core.add_speaker_probs(500, &rows(1, 2.0));
        core.finish();
        core.release();
        // the unmapped slot takes a voice above every restored one
        assert_eq!(texts(&core), vec![(0, "Un."), (4, "Après.")]);
    }

    #[test]
    fn a_resumed_mapping_of_the_wrong_size_is_discarded() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        let before = vec![Line {
            speaker: 0,
            start: 0.0,
            end: 5.0,
            text: "Un.".into(),
        }];
        core.resume(before, 500, Some(vec![Some(7)])); // one slot, not two
        core.add_chunk(vec![word(50.5, "Après.")], 50.0, 60.0, 0.0, false);
        core.add_speaker_probs(500, &rows(0, 2.0));
        core.finish();
        core.release();
        // ignored: slot 0 gets a fresh voice above the lines'
        assert_eq!(texts(&core), vec![(0, "Un."), (1, "Après.")]);
    }

    #[test]
    fn a_resumed_transcript_goes_on_from_its_frame() {
        let mut core = MeetingCore::new(SpeakerTrack::new(2, FRAME));
        let before = Line {
            speaker: 1,
            start: 0.0,
            end: 99.0,
            text: "Avant la coupure.".into(),
        };
        core.resume(vec![before], 1000, None); // 100 s
        core.add_chunk(
            vec![word(100.5, "Après."), word(102.5, "Oui.")],
            100.0,
            110.0,
            0.0,
            false,
        );
        core.add_speaker_probs(1000, &rows(0, 2.0));
        core.add_speaker_probs(1020, &rows(1, 0.5));
        assert_eq!(core.release(), vec![1]);
        // a word without its frames yet waits; the new slot is a new voice
        assert_eq!(texts(&core), vec![(1, "Avant la coupure."), (2, "Après.")]);
        // until its voice turns out to be the old one
        assert_eq!(
            core.link(Match {
                slot: 0,
                like: Target::Voice(1)
            }),
            Some((2, 1))
        );
        assert!(core.take_relabeled());
        assert_eq!(texts(&core), vec![(1, "Avant la coupure. Après.")]);
    }

    #[test]
    fn linked_slots_share_the_older_voice_past_and_future() {
        let mut core = MeetingCore::new(SpeakerTrack::new(3, FRAME));
        core.add_chunk(
            vec![word(0.5, "Un."), word(2.5, "Deux."), word(4.5, "Trois.")],
            0.0,
            10.0,
            0.0,
            false,
        );
        let mut probs = [0.9f32, 0.0, 0.0].repeat(20);
        probs.extend([0.0f32, 0.9, 0.0].repeat(20));
        probs.extend([0.0f32, 0.0, 0.9].repeat(20));
        core.add_speaker_probs(0, &probs);
        core.release();
        assert_eq!(texts(&core), vec![(0, "Un."), (1, "Deux."), (2, "Trois.")]);
        assert!(!core.take_relabeled());

        let same = |slot, other| Match {
            slot,
            like: Target::Slot(other),
        };
        assert_eq!(core.link(same(2, 0)), Some((2, 0)));
        assert_eq!(core.link(same(0, 2)), None, "already one voice");
        assert!(core.take_relabeled());
        assert!(!core.take_relabeled());
        assert_eq!(texts(&core), vec![(0, "Un."), (1, "Deux."), (0, "Trois.")]);

        core.add_chunk(vec![word(6.5, "Quatre.")], 6.0, 16.0, 0.0, false);
        core.add_speaker_probs(60, &[0.0f32, 0.0, 0.9].repeat(20));
        core.finish();
        core.release();
        assert_eq!(
            texts(&core),
            vec![(0, "Un."), (1, "Deux."), (0, "Trois. Quatre.")]
        );
    }

    #[test]
    fn a_slot_linked_before_its_first_word_takes_the_voice_it_matches() {
        let mut core = MeetingCore::new(SpeakerTrack::new(3, FRAME));
        let same = |slot, other| Match {
            slot,
            like: Target::Slot(other),
        };
        assert_eq!(core.link(same(1, 2)), None);
        assert_eq!(core.link(same(0, 2)), None);
        assert!(!core.take_relabeled());
        core.add_chunk(
            vec![word(0.5, "Un."), word(2.5, "Deux.")],
            0.0,
            10.0,
            0.0,
            false,
        );
        let mut probs = [0.0f32, 0.9, 0.0].repeat(20);
        probs.extend([0.9f32, 0.0, 0.0].repeat(20));
        core.add_speaker_probs(0, &probs);
        core.finish();
        core.release();
        assert_eq!(texts(&core), vec![(0, "Un. Deux.")]);
    }
}
