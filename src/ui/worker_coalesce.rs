use std::collections::HashMap;
use std::sync::mpsc::Receiver;

use crate::model::{BrightnessLevel, MonitorId};
use crate::ui::state::UiCommand;

// Ardışık kaydırıcı ve tekerlek adımı komutlarını birleştiren geçici yığın
// Pending coalescing batch combining rapid slider drags and wheel step bursts
enum PendingBatch {
    Empty,
    Sliders {
        b_order: Vec<MonitorId>,
        latest_b: HashMap<MonitorId, BrightnessLevel>,
        c_order: Vec<MonitorId>,
        latest_c: HashMap<MonitorId, BrightnessLevel>,
    },
    StepAll(i16),
    StepIndividual {
        order: Vec<MonitorId>,
        deltas: HashMap<MonitorId, i16>,
    },
    StepBrightness {
        order: Vec<MonitorId>,
        deltas: HashMap<MonitorId, i16>,
    },
}

impl PendingBatch {
    fn push(&mut self, cmd: UiCommand, out: &mut Vec<UiCommand>) {
        match cmd {
            UiCommand::SetBrightness { id, level } => self.push_slider(true, id, level, out),
            UiCommand::SetContrast { id, level } => self.push_slider(false, id, level, out),
            UiCommand::StepAll(delta) => self.push_step_all(delta, out),
            UiCommand::StepMonitorIndividual { id, delta } => {
                self.push_step_map(true, id, delta, out);
            }
            UiCommand::StepBrightness { id, delta } => {
                self.push_step_map(false, id, delta, out);
            }
            other => {
                self.flush(out);
                // Ardışık aynı tür ayar değişikliklerinde yalnız sonuncusu (kaydırıcı sürükleme) kalır
                // Of consecutive same-kind setting changes (slider drag) only the last one is kept
                if let UiCommand::Setting(new) = &other {
                    if matches!(out.last(), Some(UiCommand::Setting(prev)) if prev.replaced_by(new)) {
                        out.pop();
                    }
                }
                out.push(other);
            }
        }
    }

    fn push_slider(
        &mut self,
        is_brightness: bool,
        id: MonitorId,
        level: BrightnessLevel,
        out: &mut Vec<UiCommand>,
    ) {
        if !matches!(self, Self::Sliders { .. }) {
            self.flush(out);
            *self = Self::Sliders {
                b_order: Vec::new(),
                latest_b: HashMap::new(),
                c_order: Vec::new(),
                latest_c: HashMap::new(),
            };
        }
        if let Self::Sliders { b_order, latest_b, c_order, latest_c } = self {
            if is_brightness {
                record_latest(b_order, latest_b, id, level);
            } else {
                record_latest(c_order, latest_c, id, level);
            }
        }
    }

    fn push_step_all(&mut self, delta: i16, out: &mut Vec<UiCommand>) {
        if let Self::StepAll(sum) = self {
            *sum = sum.saturating_add(delta);
            return;
        }
        self.flush(out);
        *self = Self::StepAll(delta);
    }

    fn push_step_map(
        &mut self,
        individual: bool,
        id: MonitorId,
        delta: i16,
        out: &mut Vec<UiCommand>,
    ) {
        let same_kind = if individual {
            matches!(self, Self::StepIndividual { .. })
        } else {
            matches!(self, Self::StepBrightness { .. })
        };
        if !same_kind {
            self.flush(out);
            *self = if individual {
                Self::StepIndividual { order: Vec::new(), deltas: HashMap::new() }
            } else {
                Self::StepBrightness { order: Vec::new(), deltas: HashMap::new() }
            };
        }
        match self {
            Self::StepIndividual { order, deltas } | Self::StepBrightness { order, deltas } => {
                record_delta(order, deltas, id, delta);
            }
            _ => {}
        }
    }

    fn flush(&mut self, out: &mut Vec<UiCommand>) {
        match std::mem::replace(self, Self::Empty) {
            Self::Empty => {}
            Self::Sliders { b_order, mut latest_b, c_order, mut latest_c } => {
                for id in b_order {
                    if let Some(level) = latest_b.remove(&id) {
                        out.push(UiCommand::SetBrightness { id, level });
                    }
                }
                for id in c_order {
                    if let Some(level) = latest_c.remove(&id) {
                        out.push(UiCommand::SetContrast { id, level });
                    }
                }
            }
            Self::StepAll(sum) if sum != 0 => out.push(UiCommand::StepAll(sum)),
            Self::StepAll(_) => {}
            Self::StepIndividual { order, mut deltas } => {
                flush_step_map(order, &mut deltas, out, |id, delta| {
                    UiCommand::StepMonitorIndividual { id, delta }
                });
            }
            Self::StepBrightness { order, mut deltas } => {
                flush_step_map(order, &mut deltas, out, |id, delta| {
                    UiCommand::StepBrightness { id, delta }
                });
            }
        }
    }
}

// Hızlı sürükleme ve ardışık tekerlek adımlarını birleştirerek gereksiz DDC/CI yazımını önler
// Coalesces rapid slider drags (latest-wins) and step bursts (delta sum) into single DDC/CI writes
pub fn drain_and_coalesce(first: UiCommand, rx: &Receiver<UiCommand>) -> Vec<UiCommand> {
    let mut batch = PendingBatch::Empty;
    let mut result = Vec::new();
    batch.push(first, &mut result);
    while let Ok(cmd) = rx.try_recv() {
        batch.push(cmd, &mut result);
    }
    batch.flush(&mut result);
    result
}

fn record_latest(
    order: &mut Vec<MonitorId>,
    latest: &mut HashMap<MonitorId, BrightnessLevel>,
    id: MonitorId,
    level: BrightnessLevel,
) {
    if !latest.contains_key(&id) {
        order.push(id.clone());
    }
    latest.insert(id, level);
}

fn record_delta(
    order: &mut Vec<MonitorId>,
    deltas: &mut HashMap<MonitorId, i16>,
    id: MonitorId,
    delta: i16,
) {
    if !deltas.contains_key(&id) {
        order.push(id.clone());
    }
    let entry = deltas.entry(id).or_insert(0);
    *entry = entry.saturating_add(delta);
}

fn flush_step_map(
    order: Vec<MonitorId>,
    deltas: &mut HashMap<MonitorId, i16>,
    out: &mut Vec<UiCommand>,
    make_cmd: impl Fn(MonitorId, i16) -> UiCommand,
) {
    for id in order {
        if let Some(delta) = deltas.remove(&id) {
            // Toplam sıfırsa iptal edilen adımlar için donanıma boş yazım gönderilmez
            // Drops cancelled step bursts whose net delta sums to zero
            if delta != 0 {
                out.push(make_cmd(id, delta));
            }
        }
    }
}
