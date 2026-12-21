//! A memória do próprio processo, para o log: com a tela no ar, o app anota de tempos em tempos
//! quanto está usando, e um vazamento aparece no `log.txt` sem precisar do Gerenciador de Tarefas.

/// A memória privada do processo em bytes (a coluna "Memória" do Gerenciador de Tarefas). Fora do
/// Windows, o RSS. `None` se o sistema não disser.
#[cfg(windows)]
#[allow(unsafe_code, reason = "o GetProcessMemoryInfo só existe no Win32")]
pub fn private_bytes() -> Option<u64> {
    use windows::Win32::System::{
        ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
        },
        Threading::GetCurrentProcess,
    };
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS_EX>()).ok()?;
    // O EX começa com os campos do básico: a função aceita os dois, pelo tamanho.
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
            size,
        )
    };
    ok.is_ok().then_some(counters.PrivateUsage as u64)
}

#[cfg(target_os = "linux")]
pub fn private_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn private_bytes() -> Option<u64> {
    None
}

/// `bytes` em MB, para o log.
pub fn mb(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_process_knows_its_own_memory() {
        let Some(bytes) = super::private_bytes() else { return };
        // Um processo de teste usa mais que 1 MB e bem menos que 64 GB.
        assert!((1 << 20..64 << 30).contains(&bytes), "{bytes}");
        assert_eq!(super::mb(5 * 1024 * 1024 + 1), 5);
    }
}
