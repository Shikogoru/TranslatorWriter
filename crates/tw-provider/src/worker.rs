use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use tw_core::{CandidateSet, Epoch, TranslateError, TranslationRequest, Translator};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationResult {
    pub epoch: Epoch,
    pub result: Result<CandidateSet, TranslateError>,
}

pub struct Worker;

impl Worker {
    pub fn spawn<T: Translator + Send + 'static>(
        translator: T,
    ) -> (
        Sender<TranslationRequest>,
        Receiver<TranslationResult>,
        JoinHandle<()>,
    ) {
        let (req_tx, req_rx) = mpsc::channel::<TranslationRequest>();
        let (res_tx, res_rx) = mpsc::channel::<TranslationResult>();

        let handle = thread::spawn(move || {
            while let Ok(mut latest) = req_rx.recv() {
                // Xả hàng đợi để chỉ dịch request mới nhất khi người dùng gõ nhanh.
                while let Ok(newer) = req_rx.try_recv() {
                    latest = newer;
                }
                let result = translator.translate(&latest);
                if res_tx
                    .send(TranslationResult {
                        epoch: latest.epoch,
                        result,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        (req_tx, res_rx, handle)
    }
}
