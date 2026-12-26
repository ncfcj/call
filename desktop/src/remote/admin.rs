//! O ajudante de administrador. O Windows não deixa um programa comum mexer nas janelas de um
//! programa de administrador. Quando o host libera isso, o Call abre a si mesmo como
//! administrador, com a confirmação do Windows (UAC), só para esse controle: o ajudante tem a
//! faixa, o atalho, o mouse e o teclado, e o app continua como estava, comum e na chamada.
//!
//! Os dois conversam por dois canais do Windows (named pipes) criados pelo app: num vão as
//! ações, no outro volta "abriu", "cortou" ou o erro. Cada lado confere o processo do outro. O
//! canal fechou, por qualquer motivo: o ajudante solta tudo e acaba.

use std::{
    fs::{File, OpenOptions},
    hash::{BuildHasher, RandomState},
    io::{self, Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use nexus_cliente::{Acao, ParticipanteId};
use nexus_proto::controle::{Mensagem, TAMANHO_MAXIMO};
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_CANCELLED, ERROR_PIPE_CONNECTED, HANDLE, HWND, RECT, WAIT_TIMEOUT,
        },
        Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect},
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
                GetNamedPipeServerProcessId, PIPE_NOWAIT, PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_TYPE_BYTE, PIPE_WAIT, SetNamedPipeHandleState,
            },
            Threading::{
                GetProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW, WaitForSingleObject,
            },
        },
        UI::{
            Shell::{
                SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
            },
            WindowsAndMessaging::{GetForegroundWindow, SW_SHOWNORMAL},
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

use super::{
    super::{ADMIN_ARG, Grant, Host, Shared, Target},
    monitor_info, process_of,
};

/// Quanto esperar o ajudante aparecer, depois da confirmação do Windows.
const START_IN: Duration = Duration::from_secs(15);

/// As respostas do ajudante. O erro vem com o texto até o fim do canal.
const OPENED: u8 = b'O';
const CUT: u8 = b'C';
const FAILED: u8 = b'E';

fn text(err: impl std::fmt::Display) -> String {
    err.to_string()
}

// --- No app --------------------------------------------------------------------------------------

/// Abre o ajudante e devolve a thread que leva as ações a ele. `on_cut` roda se a pessoa cortar
/// ou se o ajudante morrer. Espera a confirmação do Windows; `ready` roda depois dela e antes de
/// o ajudante abrir a faixa, e pode desistir.
pub fn elevate(
    grant: &Grant,
    actions: Receiver<Acao>,
    end: Arc<Shared>,
    ready: impl FnOnce() -> Result<(), String>,
    on_cut: Box<dyn Fn() + Send>,
) -> Result<JoinHandle<()>, String> {
    let random = RandomState::new();
    let app = std::process::id();
    let name = format!("call-controle-{app}-{:016x}", random.hash_one(Instant::now()));
    let to_helper = pipe(&format!("{name}-ida"))?;
    let from_helper = pipe(&format!("{name}-volta"))?;
    // O `ShellExecuteEx` quer uma thread com COM próprio.
    let helper = std::thread::spawn(move || start_as_admin(&name, app))
        .join()
        .map_err(|_| "o ajudante não abriu".to_owned())??;
    lead([to_helper, from_helper], &helper, grant, actions, end, ready, on_cut)
}

/// Com o ajudante aberto: espera ele chegar aos canais (a ida e a volta), manda o controle e, dali
/// em diante, as ações.
fn lead(
    [to_helper, from_helper]: [File; 2],
    helper: &OwnedHandle,
    grant: &Grant,
    actions: Receiver<Acao>,
    end: Arc<Shared>,
    ready: impl FnOnce() -> Result<(), String>,
    on_cut: Box<dyn Fn() + Send>,
) -> Result<JoinHandle<()>, String> {
    let deadline = Instant::now() + START_IN;
    let mut to_helper = connect(to_helper, helper, deadline)?;
    let mut from_helper = connect(from_helper, helper, deadline)?;

    let target = write_target(grant.target)?;
    ready()?;
    let header = format!("{} {target} {}", grant.guest.0, grant.name);
    write_block(&mut to_helper, header.as_bytes()).map_err(text)?;

    let mut answer = [0];
    from_helper.read_exact(&mut answer).map_err(|_| "o ajudante fechou".to_owned())?;
    if answer[0] != OPENED {
        let mut why = String::new();
        let _ = from_helper.read_to_string(&mut why);
        return Err(why);
    }
    let closing = end.clone();
    std::thread::spawn(move || {
        let mut said = [0];
        let cut = from_helper.read_exact(&mut said).is_ok();
        // Fechou porque o controle acabou aqui: não é um corte.
        if !closing.ended() {
            log::info!("controle remoto: {}", if cut { "cortado" } else { "o ajudante fechou" });
            on_cut();
        }
    });
    std::thread::Builder::new()
        .name("controle de administrador".into())
        .spawn(move || {
            for action in actions {
                let bytes = Mensagem { numero: 0, acao: action }.para_bytes();
                if end.ended() || write_block(&mut to_helper, &bytes).is_err() {
                    break;
                }
            }
        })
        .map_err(text)
}

/// Um canal novo, com o nome livre, só para este computador e um cliente. Cada um leva dados num
/// sentido só, mas é aberto nos dois: sem o direito de escrita, o `SetNamedPipeHandleState` do
/// [`connect`] responde "Acesso negado".
fn pipe(name: &str) -> Result<File, String> {
    let path = HSTRING::from(format!(r"\\.\pipe\{name}"));
    let handle = unsafe {
        CreateNamedPipeW(
            &path,
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            4096,
            4096,
            0,
            None,
        )
    };
    if handle.is_invalid() {
        return Err(text(windows::core::Error::from_thread()));
    }
    // O `handle` é válido e só nosso.
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

/// Abre este mesmo programa como administrador. O Windows pergunta à pessoa.
fn start_as_admin(pipe: &str, app: u32) -> Result<OwnedHandle, String> {
    let exe = HSTRING::from(std::env::current_exe().map_err(text)?.as_path());
    let args = HSTRING::from(format!("{ADMIN_ARG} {pipe} {app}"));
    // Sem uma janela do app em primeiro plano, a pergunta só pisca na barra de tarefas.
    let front = unsafe { GetForegroundWindow() };
    let owner = if process_of(front) == app { front } else { HWND::default() };
    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        hwnd: owner,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..SHELLEXECUTEINFOW::default()
    };
    let started = unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let started = ShellExecuteExW(&raw mut info);
        if com.is_ok() {
            CoUninitialize();
        }
        started
    };
    match started {
        Ok(()) if !info.hProcess.is_invalid() => {
            Ok(unsafe { OwnedHandle::from_raw_handle(info.hProcess.0) })
        }
        Ok(()) => Err("o ajudante não abriu".into()),
        Err(err) if err.code() == ERROR_CANCELLED.to_hresult() => {
            Err("a confirmação de administrador do Windows foi recusada".into())
        }
        Err(err) => Err(text(err)),
    }
}

/// Espera o ajudante abrir o canal, e confere que foi ele.
fn connect(pipe: File, helper: &OwnedHandle, deadline: Instant) -> Result<File, String> {
    let (handle, helper) = (HANDLE(pipe.as_raw_handle()), HANDLE(helper.as_raw_handle()));
    loop {
        // Sem espera, o canal com alguém do outro lado responde ERROR_PIPE_CONNECTED.
        let state = unsafe { ConnectNamedPipe(handle, None) };
        if state.is_err_and(|err| err.code() == ERROR_PIPE_CONNECTED.to_hresult()) {
            break;
        }
        let alive = unsafe { WaitForSingleObject(helper, 20) } == WAIT_TIMEOUT;
        if !alive || Instant::now() > deadline {
            return Err("o ajudante de administrador não respondeu".into());
        }
    }
    let mut client = 0;
    let wait = PIPE_WAIT;
    unsafe {
        GetNamedPipeClientProcessId(handle, &raw mut client).map_err(text)?;
        if client != GetProcessId(helper) {
            return Err("outro programa tentou se passar pelo ajudante".into());
        }
        SetNamedPipeHandleState(handle, Some(&raw const wait), None, None).map_err(text)?;
    }
    Ok(pipe)
}

// --- No ajudante ---------------------------------------------------------------------------------

/// O processo de administrador: aplica o que o app manda até o canal fechar.
pub fn help(pipe: &str, app: u32) -> Result<(), String> {
    let mut from_app = open(OpenOptions::new().read(true), &format!("{pipe}-ida"), app)?;
    let mut to_app = open(OpenOptions::new().write(true), &format!("{pipe}-volta"), app)?;
    let header = read_block(&mut from_app).map_err(text)?;
    let (cut_tx, cut_rx) = channel();
    let host = read_header(&header).and_then(|(guest, target, name)| {
        let on_cut = move || {
            let _ = cut_tx.send(());
        };
        Host::start(guest, &name, target, app, on_cut, None)
    });
    let host = match host {
        Ok(host) => host,
        Err(err) => {
            let _ = to_app.write_all(&[&[FAILED], err.as_bytes()].concat());
            return Err(err);
        }
    };
    to_app.write_all(&[OPENED]).map_err(text)?;
    std::thread::spawn(move || {
        if cut_rx.recv().is_ok() {
            let _ = to_app.write_all(&[CUT]);
        }
    });
    while let Ok(bytes) = read_block(&mut from_app) {
        if let Some(message) = Mensagem::de_bytes(&bytes) {
            host.act(message.acao);
        }
    }
    host.finish();
    Ok(())
}

/// O canal do app. Só serve o do próprio Call: outro programa não manda no ajudante.
fn open(options: &OpenOptions, name: &str, app: u32) -> Result<File, String> {
    let pipe = options.open(format!(r"\\.\pipe\{name}")).map_err(text)?;
    let mut server = 0;
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &raw mut server) }
        .map_err(text)?;
    let me = image_of(std::process::id())?;
    if server != app || image_of(server)? != me {
        return Err("quem abriu o ajudante não foi o Call".into());
    }
    Ok(pipe)
}

/// O executável do processo.
fn image_of(process: u32) -> Result<String, String> {
    let mut path = vec![0; 32_768];
    let mut len = u32::try_from(path.len()).unwrap_or(0);
    unsafe {
        let handle =
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).map_err(text)?;
        let found = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut len,
        );
        let _ = CloseHandle(handle);
        found.map_err(text)?;
    }
    Ok(String::from_utf16_lossy(&path[..len as usize]))
}

/// Quem controla, o quê e o nome.
fn read_header(header: &[u8]) -> Result<(ParticipanteId, Target, String), String> {
    let bad = || "o Call mandou um pedido que o ajudante não entende".to_owned();
    let header = std::str::from_utf8(header).map_err(|_| bad())?;
    let mut parts = header.splitn(3, ' ');
    let guest = parts.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let target = parts.next().ok_or_else(bad)?;
    let name = parts.next().ok_or_else(bad)?.to_owned();
    if let Some(window) = target.strip_prefix(WINDOW) {
        let window = window.parse().map_err(|_| bad())?;
        return Ok((ParticipanteId(guest), Target::Window(window), name));
    }
    let mut sides = target.split(',').map(str::parse::<i32>);
    let mut side = || sides.next().and_then(Result::ok).ok_or_else(bad);
    let area = RECT { left: side()?, top: side()?, right: side()?, bottom: side()? };
    let monitor = unsafe { MonitorFromRect(&raw const area, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return Err(MONITOR_OFF.into());
    }
    Ok((ParticipanteId(guest), Target::Monitor(monitor.0 as u64), name))
}

// --- O formato -----------------------------------------------------------------------------------

/// O que vem antes do número de uma janela, no lugar da posição de um monitor.
const WINDOW: &str = "janela:";
const MONITOR_OFF: &str = "o monitor compartilhado não está mais ligado";

/// O que está no ar, para o ajudante. O número da janela vale em todo processo; o do monitor é só
/// deste, e ele vai pela posição.
fn write_target(target: Target) -> Result<String, String> {
    match target {
        Target::Monitor(monitor) => {
            let area = monitor_info(monitor).ok_or(MONITOR_OFF)?.rcMonitor;
            Ok(format!("{},{},{},{}", area.left, area.top, area.right, area.bottom))
        }
        Target::Window(window) => Ok(format!("{WINDOW}{window}")),
    }
}

/// Um bloco: o tamanho em 2 bytes e o conteúdo.
fn write_block(pipe: &mut File, bytes: &[u8]) -> io::Result<()> {
    let len = u16::try_from(bytes.len()).map_err(io::Error::other)?;
    let mut block = Vec::with_capacity(bytes.len().max(TAMANHO_MAXIMO) + 2);
    block.extend(len.to_le_bytes());
    block.extend(bytes);
    pipe.write_all(&block)
}

fn read_block(pipe: &mut File) -> io::Result<Vec<u8>> {
    let mut len = [0; 2];
    pipe.read_exact(&mut len)?;
    let mut bytes = vec![0; usize::from(u16::from_le_bytes(len))];
    pipe.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::{os::windows::io::BorrowedHandle, sync::mpsc::RecvTimeoutError};

    use nexus_cliente::Posicao;
    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint},
        System::Threading::GetCurrentProcess,
    };

    use super::*;

    /// O caminho inteiro entre o app e o ajudante, com o ajudante numa thread em vez de num
    /// processo de administrador: só a confirmação do Windows fica de fora. Abre a faixa de
    /// verdade.
    #[test]
    fn the_app_and_the_helper_talk_until_the_control_ends() {
        let _one = super::super::tests::ONE_STRIP.lock();
        let app = std::process::id();
        let name = format!("call-teste-{app}");
        let pipes = [pipe(&format!("{name}-ida")), pipe(&format!("{name}-volta"))]
            .map(|pipe| pipe.expect("o canal"));
        let helper = std::thread::spawn(move || help(&name, app));
        let me = unsafe { BorrowedHandle::borrow_raw(GetCurrentProcess().0) }
            .try_clone_to_owned()
            .expect("o próprio processo");
        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let grant = Grant {
            guest: ParticipanteId(7),
            name: "Bia da Silva".into(),
            target: Target::Monitor(monitor.0 as u64),
            admin: true,
        };
        let (actions, inbox) = channel();
        let (cut, was_cut) = channel();
        let on_cut = Box::new(move || {
            let _ = cut.send(());
        });
        let end = Shared::new();
        let thread =
            lead(pipes, &me, &grant, inbox, end.clone(), || Ok(()), on_cut).expect("o controle");
        actions.send(Acao::Mover(Posicao { x: 30_000, y: 30_000 })).expect("uma ação");
        assert_eq!(
            was_cut.recv_timeout(Duration::from_millis(500)),
            Err(RecvTimeoutError::Timeout),
            "o ajudante segue vivo depois de uma ação"
        );

        // Como o `Drop` do `Host`: acabou deste lado, sem ser um corte.
        end.cut.store(true, std::sync::atomic::Ordering::SeqCst);
        drop(actions);
        thread.join().expect("a thread das ações");
        assert_eq!(helper.join().expect("o ajudante"), Ok(()));
        assert_eq!(
            was_cut.recv_timeout(Duration::from_secs(1)),
            Err(RecvTimeoutError::Disconnected)
        );
    }
}
