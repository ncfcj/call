//! Desde quando está em andamento a chamada de cada canal de voz, para o contador na tela.

use std::collections::HashMap;

use proto::{ChannelId, GuildId};

/// O começo da chamada de cada canal, no relógio do client em ms. Uma chamada pode ter começado
/// antes de o app abrir: aí o começo é negativo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CallClocks {
    starts: HashMap<ChannelId, (GuildId, i64)>,
}

impl CallClocks {
    /// O servidor disse que a chamada de `channel` está em andamento há `elapsed_ms`. Vale o
    /// começo mais antigo: o aviso que demorou a chegar não atrasa o contador, e um servidor que
    /// reiniciou não zera o de uma chamada que continuou.
    pub fn heard(&mut self, guild: GuildId, channel: ChannelId, elapsed_ms: u64, now_ms: i64) {
        let start = now_ms.saturating_sub_unsigned(elapsed_ms);
        let known = self.starts.entry(channel).or_insert((guild, start));
        known.1 = known.1.min(start);
    }

    /// Esquece as chamadas que não passam em `keep`: as que acabaram.
    pub fn retain(&mut self, keep: impl Fn(GuildId, ChannelId) -> bool) {
        self.starts.retain(|channel, (guild, _)| keep(*guild, *channel));
    }

    /// Há quantos ms a chamada de `channel` está em andamento, se souber.
    pub fn elapsed_ms(&self, channel: ChannelId, now_ms: i64) -> Option<u64> {
        let (_, start) = self.starts.get(&channel)?;
        Some(u64::try_from(now_ms.saturating_sub(*start)).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    #[test]
    fn keeps_the_oldest_start_until_the_call_is_forgotten() {
        let guild = GuildId(Uuid::from_u128(1));
        let (a, b) = (ChannelId(Uuid::from_u128(2)), ChannelId(Uuid::from_u128(3)));
        let mut clocks = CallClocks::default();
        assert_eq!(clocks.elapsed_ms(a, 0), None);

        // Começou antes de o app abrir.
        clocks.heard(guild, a, 60_000, 1_000);
        assert_eq!(clocks.elapsed_ms(a, 1_000), Some(60_000));
        assert_eq!(clocks.elapsed_ms(a, 3_000), Some(62_000));
        clocks.heard(guild, a, 0, 5_000);
        assert_eq!(clocks.elapsed_ms(a, 5_000), Some(64_000), "o servidor reiniciou");
        clocks.heard(guild, a, 70_000, 5_000);
        assert_eq!(clocks.elapsed_ms(a, 5_000), Some(70_000));

        clocks.heard(guild, b, 0, 5_000);
        clocks.retain(|g, channel| g == guild && channel == b);
        assert_eq!(clocks.elapsed_ms(a, 5_000), None);
        assert_eq!(clocks.elapsed_ms(b, 5_000), Some(0));
        clocks.heard(guild, a, 1_000, 9_000);
        assert_eq!(clocks.elapsed_ms(a, 9_000), Some(1_000), "outra chamada, do zero");
    }
}
