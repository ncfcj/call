//! A chamada: a conexão com o Nexus (que pode ser trocada no meio, quando a rede muda) e o que o
//! áudio e a tela dividem com ela. Não sabe nada de Android, para rodar nos testes.

use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use nexus_cliente::{
    Aviso, Cliente, Espectador, Falante, Opcoes, Participante, ParticipanteId, TipoDePublicacao,
};

use crate::{
    mic_cleaner::FarEnd,
    voz::{Chegada, Fonte, Mistura},
};

/// Quadros da tela esperando o decodificador; mais que isso, ele não está dando conta.
const MAX_QUADROS: usize = 30;

pub struct QuadroDaTela {
    pub dados: Arc<[u8]>,
    /// Em microssegundos.
    pub tempo: u64,
}

#[derive(Default)]
struct Quadros {
    fila: VecDeque<QuadroDaTela>,
    /// Jogando fora até vir um quadro-chave.
    espera_chave: bool,
}

pub fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// O que se mede.
#[derive(Default)]
pub struct Numeros {
    /// Milissegundos de som que o microfone entregou e que a saída pediu: os dois andam com o relógio.
    pub microfone_ms: AtomicU64,
    pub saida_ms: AtomicU64,
    pub enviados: AtomicU64,
    pub recebidos: AtomicU64,
    pub faltaram: AtomicU64,
    pub recuperados: AtomicU64,
    pub quadros: AtomicU64,
    pub bytes_da_tela: AtomicU64,
    pub quadros_jogados: AtomicU64,
    pub falhas_do_audio: AtomicU64,
    pub reaberturas_do_audio: AtomicU64,
    /// O nível do microfone, em milésimos (RMS).
    pub nivel: AtomicU64,
}

#[derive(Default)]
struct Situacao {
    /// `conectando`, `na sala`, `caiu` ou `removido`.
    estado: &'static str,
    motivo: String,
    pessoas: Vec<Participante>,
    assistindo: Option<ParticipanteId>,
    quer_tela: bool,
}

pub struct Dividido {
    pub mistura: Mutex<Mistura>,
    pub longe: FarEnd,
    pub mudo: AtomicBool,
    pub numeros: Numeros,
    falante: Mutex<Option<Falante>>,
    espectador: Mutex<Option<Espectador>>,
    situacao: Mutex<Situacao>,
    quadros: Mutex<Quadros>,
    chegou: Condvar,
    /// Qual conexão vale: a antiga que ainda fala depois da troca é ignorada.
    geracao: AtomicU64,
    ultima_voz: Mutex<Option<Instant>>,
}

impl Dividido {
    /// Manda um pacote de voz de 20 ms, se a sala já aceita.
    pub fn falar(&self, pacote: Vec<u8>) {
        if let Some(f) = trava(&self.falante).as_ref() {
            f.falar(pacote);
            self.numeros.enviados.fetch_add(1, Relaxed);
        }
    }
}

pub struct Chamada {
    pub dividido: Arc<Dividido>,
    cliente: tokio::sync::Mutex<Option<Arc<Cliente>>>,
}

impl Default for Chamada {
    fn default() -> Self {
        Self::nova()
    }
}

impl Chamada {
    pub fn nova() -> Self {
        Self {
            dividido: Arc::new(Dividido {
                mistura: Mutex::default(),
                longe: FarEnd::default(),
                mudo: AtomicBool::new(false),
                numeros: Numeros::default(),
                falante: Mutex::default(),
                espectador: Mutex::default(),
                situacao: Mutex::new(Situacao { estado: "conectando", ..Situacao::default() }),
                quadros: Mutex::default(),
                chegou: Condvar::new(),
                geracao: AtomicU64::new(0),
                ultima_voz: Mutex::default(),
            }),
            cliente: tokio::sync::Mutex::new(None),
        }
    }

    /// Entra na sala, ou entra de novo por uma rede nova: a conexão antiga só é largada depois que
    /// a nova entrou.
    ///
    /// # Errors
    /// O motivo de não ter entrado.
    pub async fn entrar(&self, url: String, token: String) -> Result<(), String> {
        let opcoes = Opcoes {
            url,
            token,
            publicar: true,
            recebe_tela: true,
            recebe_camera: false,
            escolhe_telas: true,
        };
        let mut lugar = self.cliente.lock().await;
        let d = self.dividido.clone();
        // A partir daqui, os avisos da conexão antiga não contam: o servidor a remove assim que a
        // nova entra, e isso não é "alguém tirou você da chamada".
        let geracao = d.geracao.fetch_add(1, Relaxed) + 1;
        let entrou = tokio::time::timeout(Duration::from_secs(10), Cliente::entrar(opcoes)).await;
        let (cliente, mut avisos) = match entrou {
            Ok(Ok(tudo)) => tudo,
            Ok(Err(e)) => return Err(d.nao_entrou(e.to_string())),
            Err(_) => return Err(d.nao_entrou("o servidor de voz não respondeu".to_owned())),
        };
        *trava(&d.falante) = None;
        *trava(&d.ultima_voz) = None;
        *trava(&d.espectador) = Some(cliente.espectador());
        {
            let mut s = trava(&d.situacao);
            s.estado = "conectando";
            s.motivo.clear();
            s.assistindo = None;
        }
        let cliente = Arc::new(cliente);
        // Fraca: largar a chamada fecha a conexão, mesmo com esta tarefa viva.
        let fraca = Arc::downgrade(&cliente);
        *lugar = Some(cliente);
        drop(lugar);
        tokio::spawn(async move {
            let mut vozes: HashMap<ParticipanteId, Chegada> = HashMap::new();
            let mut sons: HashMap<ParticipanteId, Chegada> = HashMap::new();
            while let Some(aviso) = avisos.recv().await {
                if d.geracao.load(Relaxed) != geracao {
                    return;
                }
                let Some(cliente) = fraca.upgrade() else { return };
                d.tratar(aviso, &cliente, &mut vozes, &mut sons);
            }
        });
        Ok(())
    }

    /// Assiste à tela de quem estiver transmitindo (ou para).
    pub async fn assistir(&self, quer: bool) {
        trava(&self.dividido.situacao).quer_tela = quer;
        if let Some(c) = self.cliente.lock().await.as_ref() {
            self.dividido.escolher_tela(c);
        }
    }

    pub async fn sair(&self) {
        self.dividido.geracao.fetch_add(1, Relaxed);
        *trava(&self.dividido.falante) = None;
        *trava(&self.dividido.espectador) = None;
        if let Some(c) = self.cliente.lock().await.take()
            && let Ok(c) = Arc::try_unwrap(c)
        {
            c.sair().await;
        }
    }
}

impl Dividido {
    fn tratar(
        &self,
        aviso: Aviso,
        cliente: &Cliente,
        vozes: &mut HashMap<ParticipanteId, Chegada>,
        sons: &mut HashMap<ParticipanteId, Chegada>,
    ) {
        match aviso {
            Aviso::BemVindo { participantes, .. } => {
                trava(&self.situacao).pessoas = participantes;
                self.escolher_tela(cliente);
            }
            Aviso::Entrou(p) => {
                let mut s = trava(&self.situacao);
                s.pessoas.retain(|x| x.id != p.id);
                s.pessoas.push(p);
                drop(s);
                self.escolher_tela(cliente);
            }
            Aviso::Saiu(id) => {
                vozes.remove(&id);
                sons.remove(&id);
                let mut m = trava(&self.mistura);
                m.tirar(Fonte::Voz(id.0));
                m.tirar(Fonte::Tela(id.0));
                drop(m);
                trava(&self.situacao).pessoas.retain(|p| p.id != id);
                self.escolher_tela(cliente);
            }
            Aviso::PodeFalar => {
                *trava(&self.falante) = Some(cliente.falante());
                trava(&self.situacao).estado = "na sala";
            }
            Aviso::Voz { de, tempo, dados } => {
                let r = vozes.entry(de).or_insert_with(|| Chegada::nova(1)).receber(tempo, &dados);
                self.numeros.recebidos.fetch_add(1, Relaxed);
                self.numeros.faltaram.fetch_add(r.faltaram, Relaxed);
                self.numeros.recuperados.fetch_add(r.recuperados, Relaxed);
                *trava(&self.ultima_voz) = Some(Instant::now());
                trava(&self.mistura).por(Fonte::Voz(de.0), &r.amostras);
            }
            Aviso::SomDaTela { de, tempo, dados } => {
                let r = sons.entry(de).or_insert_with(|| Chegada::nova(2)).receber(tempo, &dados);
                trava(&self.mistura).por(Fonte::Tela(de.0), &r.amostras);
            }
            Aviso::Publicou { de, publicacao } => {
                if let Some(p) = trava(&self.situacao).pessoas.iter_mut().find(|p| p.id == de) {
                    p.publicacoes.retain(|x| x.id != publicacao.id);
                    p.publicacoes.push(publicacao);
                }
                self.escolher_tela(cliente);
            }
            Aviso::DeixouDePublicar { de, publicacao } => {
                if let Some(p) = trava(&self.situacao).pessoas.iter_mut().find(|p| p.id == de) {
                    p.publicacoes.retain(|x| x.id != publicacao);
                }
                self.escolher_tela(cliente);
            }
            Aviso::Tela { de, tempo, dados } => self.quadro(de, tempo, dados),
            Aviso::Removido(motivo) => self.acabou("removido", motivo),
            Aviso::Caiu(motivo) => self.acabou("caiu", motivo),
            _ => {}
        }
    }

    fn nao_entrou(&self, motivo: String) -> String {
        *trava(&self.falante) = None;
        let mut s = trava(&self.situacao);
        s.estado = "caiu";
        s.motivo.clone_from(&motivo);
        motivo
    }

    fn acabou(&self, estado: &'static str, motivo: String) {
        *trava(&self.falante) = None;
        let mut s = trava(&self.situacao);
        // O `Caiu` vem logo depois do `Removido`, que é o que conta.
        if s.estado != "removido" {
            s.estado = estado;
            s.motivo = motivo;
        }
    }

    /// Assiste à primeira tela que houver, se a pessoa quer, e larga a que acabou.
    fn escolher_tela(&self, cliente: &Cliente) {
        let mut s = trava(&self.situacao);
        let nova = s.quer_tela.then(|| {
            let transmite =
                |p: &&Participante| p.publicacoes.iter().any(|x| x.tipo == TipoDePublicacao::Tela);
            s.pessoas.iter().find(transmite).map(|p| p.id)
        });
        let nova = nova.flatten();
        if nova == s.assistindo {
            return;
        }
        if let Some(antes) = s.assistindo {
            cliente.assistir_tela(antes, false);
        }
        if let Some(de) = nova {
            cliente.assistir_tela(de, true);
        }
        s.assistindo = nova;
        *trava(&self.quadros) = Quadros { fila: VecDeque::new(), espera_chave: true };
    }

    fn quadro(&self, de: ParticipanteId, tempo: u64, dados: Arc<[u8]>) {
        self.numeros.quadros.fetch_add(1, Relaxed);
        self.numeros.bytes_da_tela.fetch_add(dados.len() as u64, Relaxed);
        let mut q = trava(&self.quadros);
        if q.fila.len() >= MAX_QUADROS {
            self.numeros.quadros_jogados.fetch_add(q.fila.len() as u64, Relaxed);
            q.fila.clear();
            q.espera_chave = true;
            drop(q);
            self.pedir_quadro_chave_de(de);
            return;
        }
        if q.espera_chave && !e_quadro_chave(&dados) {
            self.numeros.quadros_jogados.fetch_add(1, Relaxed);
            // O servidor junta os pedidos: pedir de novo a cada tanto não pesa.
            if self.numeros.quadros_jogados.load(Relaxed).is_multiple_of(30) {
                self.pedir_quadro_chave_de(de);
            }
            return;
        }
        q.espera_chave = false;
        // 90 kHz para microssegundos.
        q.fila.push_back(QuadroDaTela { dados, tempo: tempo * 100 / 9 });
        self.chegou.notify_one();
    }

    fn pedir_quadro_chave_de(&self, de: ParticipanteId) {
        if let Some(e) = trava(&self.espectador).as_ref() {
            e.pedir_quadro_chave(de);
        }
    }

    /// O decodificador recomeçou ou se perdeu.
    pub fn pedir_quadro_chave(&self) {
        let de = trava(&self.situacao).assistindo;
        if let Some(de) = de {
            let mut q = trava(&self.quadros);
            q.fila.clear();
            q.espera_chave = true;
            drop(q);
            self.pedir_quadro_chave_de(de);
        }
    }

    /// O próximo quadro da tela, esperando até `prazo`.
    pub fn proximo_quadro(&self, prazo: Duration) -> Option<QuadroDaTela> {
        let q = trava(&self.quadros);
        let (mut q, _) = self
            .chegou
            .wait_timeout_while(q, prazo, |q| q.fila.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        q.fila.pop_front()
    }

    /// Uma linha `nome=valor` por número, que o Kotlin mostra e guarda.
    pub fn numeros(&self) -> String {
        use std::fmt::Write as _;
        let s = trava(&self.situacao);
        let nomes: Vec<_> = s.pessoas.iter().map(|p| p.nome.replace(['\n', '='], " ")).collect();
        let voz = trava(&self.ultima_voz).map_or(-1, |t| t.elapsed().as_millis() as i64);
        let n = &self.numeros;
        let mut t = format!(
            "estado={}\nmotivo={}\npessoas={}\ntela={}\nultima_voz_ms={voz}\n",
            s.estado,
            s.motivo.replace('\n', " "),
            nomes.join(", "),
            u8::from(s.assistindo.is_some()),
        );
        for (nome, valor) in [
            ("microfone_ms", &n.microfone_ms),
            ("saida_ms", &n.saida_ms),
            ("enviados", &n.enviados),
            ("recebidos", &n.recebidos),
            ("faltaram", &n.faltaram),
            ("recuperados", &n.recuperados),
            ("quadros", &n.quadros),
            ("bytes_da_tela", &n.bytes_da_tela),
            ("quadros_jogados", &n.quadros_jogados),
            ("falhas_do_audio", &n.falhas_do_audio),
            ("reaberturas_do_audio", &n.reaberturas_do_audio),
            ("nivel", &n.nivel),
        ] {
            let _ = writeln!(t, "{nome}={}", valor.load(Relaxed));
        }
        let _ = writeln!(t, "limpeza_lenta={}", crate::mic_cleaner::slow_frames());
        t
    }
}

/// NAL 5 (IDR) ou 7 (SPS), como o `nexus_video::e_quadro_chave`.
fn e_quadro_chave(dados: &[u8]) -> bool {
    dados.windows(4).any(|j| j[..3] == [0, 0, 1] && matches!(j[3] & 0x1F, 5 | 7))
}
