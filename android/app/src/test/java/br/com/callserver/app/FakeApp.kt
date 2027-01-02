package br.com.callserver.app

import java.io.File
import javax.crypto.spec.SecretKeySpec
import uniffi.call_mobile.AccountPage
import uniffi.call_mobile.AppException
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.Card
import uniffi.call_mobile.Chat
import uniffi.call_mobile.ChatImage
import uniffi.call_mobile.ChatLink
import uniffi.call_mobile.ChatMessage
import uniffi.call_mobile.Chosen
import uniffi.call_mobile.CodeRequest
import uniffi.call_mobile.Connection
import uniffi.call_mobile.Conversation
import uniffi.call_mobile.Delivery
import uniffi.call_mobile.Film
import uniffi.call_mobile.Friendship
import uniffi.call_mobile.GuildItem
import uniffi.call_mobile.GuildMember
import uniffi.call_mobile.GuildPage
import uniffi.call_mobile.Home
import uniffi.call_mobile.Kind
import uniffi.call_mobile.OpenSession
import uniffi.call_mobile.Person
import uniffi.call_mobile.PictureKind
import uniffi.call_mobile.Profile
import uniffi.call_mobile.ProfileTexts
import uniffi.call_mobile.Stage
import uniffi.call_mobile.Status
import uniffi.call_mobile.TextChannel
import uniffi.call_mobile.Video
import uniffi.call_mobile.VideoKind
import uniffi.call_mobile.VoiceChannel

fun person(name: String, online: Boolean = false) = Person(
    name.lowercase(), name, name.lowercase(), name.take(2).uppercase(), null, online,
    Status.AVAILABLE,
)

fun message(
    n: Int,
    text: String = "mensagem $n",
    mine: Boolean = false,
    delivery: Delivery = Delivery.SENT,
    images: List<ChatImage> = emptyList(),
    links: List<ChatLink> = emptyList(),
    edited: Boolean = false,
    canEdit: Boolean = mine && delivery == Delivery.SENT,
    canDelete: Boolean = mine && delivery == Delivery.SENT,
) = ChatMessage(
    "m$n", if (mine) "eu" else "ana", if (mine) "Eu" else "Ana", if (mine) "EU" else "AN", null, text,
    links, images, System.currentTimeMillis() - 1_000L * (1_000 - n), mine, canEdit, canDelete, edited, true, Kind.TEXT, delivery,
)

/** Um miolo de mentira: devolve o que o teste puser e anota o que a tela mandou fazer. */
class FakeApp : CallAppInterface {
    val did = mutableListOf<String>()
    var refuse: String? = null

    var stageNow = Stage.HOME
    var homeNow = Home(
        me = person("Eu", online = true),
        connection = Connection.Online,
        conversations = listOf(
            Conversation(
                "c-ana", person("Ana", online = true), "oi, bora jogar?", false,
                System.currentTimeMillis(), 2u,
            ),
        ),
        friends = listOf(person("Ana", online = true), person("Bruno")),
        incoming = listOf(person("Caio")),
        outgoing = listOf(person("Duda")),
        guilds = listOf(GuildItem("g", "Turma", "TU", true)),
        pending = 3u,
    )
    var guildNow: GuildPage? = GuildPage(
        "g", "Turma", false,
        listOf(TextChannel("c-geral", "geral", true)),
        listOf(VoiceChannel("v", "Sala", listOf("Ana", "Bruno"))),
        listOf(
            GuildMember(person("Eu", online = true), null, Friendship.MYSELF),
            GuildMember(person("Rui"), "Dono", Friendship.STRANGER),
        ),
        true,
    )
    var chatNow: Chat? = Chat(
        "c-ana", null, "Ana", person("Ana", online = true), listOf(message(1), message(2)),
        loaded = true, hasOlder = false, typing = null, blocked = null, draft = "", attached = emptyList(),
        room = 4u,
    )

    var codeNow: CodeRequest? = null
    var accountNow = AccountPage(
        "en***",
        "ni***@ex***.com",
        listOf(
            OpenSession("s1", "Galaxy", "Usado agora", true),
            OpenSession("s2", "PC-SALA", "Usado há 3 dias", false),
            OpenSession("s3", "PC-QUARTO", "Usado há 5 dias", false),
        ),
    )
    var cardNow: Card? = Card(person("Ana", online = true), true, null, Friendship.FRIEND)
    var profileNow = Profile(
        ProfileTexts("Só na paz", listOf("Celeste", "Hades"), "ana_joga"), null, 1_797_000_000_000,
    )
    var profileRefused: String? = null
    var pictureNow = ByteArray(0)
    var thumbNow: (String) -> ByteArray = { ByteArray(0) }
    var imageNow: (String) -> ByteArray = { ByteArray(0) }
    val attached = mutableListOf<Chosen>()
    var sentPicture = ByteArray(0)
    var callNow: Call? = null
    var ringingNow: Person? = null
    var cleaning = false
    var mobileVideo = false

    private fun note(text: String) {
        did += text
        refuse?.let { throw AppException.Refused(it) }
    }

    override fun stage() = stageNow
    override fun home() = homeNow
    override fun guild(guild: String) = guildNow
    override fun chat(channel: String) = chatNow
    override fun front() = note("front")
    override fun back() = note("back")
    override fun networkChanged() = note("rede")
    override fun networkUp() = note("rede nova")
    override fun networkDown() = note("sem rede")
    override fun call() = callNow
    override fun ringing() = ringingNow
    override fun microphone(allowed: Boolean) = note("microfone: $allowed")
    override fun ownCleaning() = cleaning
    override fun setOwnCleaning(own: Boolean) = note("limpar: $own").also { cleaning = own }
    override fun videoOnMobile() = mobileVideo
    override fun setVideoOnMobile(always: Boolean) = note("vídeo: $always").also { mobileVideo = always }
    override fun openVideo(user: String, kind: VideoKind): Video? = null
    override fun film(): Film? = null
    override fun setCamera(on: Boolean) = note("câmera: $on")
    override fun joinVoice(channel: String) = note("entrar em $channel")
    override fun placeCall(channel: String) = note("ligar em $channel")
    override fun acceptCall() = note("atender")
    override fun declineCall() = note("recusar")
    override fun hangUp() = note("desligar")
    override fun toggleMute() = note("mudo")
    override fun toggleDeaf() = note("surdo")
    override fun setMuted(muted: Boolean) = note("mudo: $muted")
    override fun hold(held: Boolean) = note("espera: $held")
    override fun setVolume(user: String, volume: UInt) = note("volume de $user: $volume")
    override fun setScreenVolume(user: String, volume: UInt) = note("volume da tela de $user: $volume")
    override fun showChat(channel: String?) = note("na tela: $channel")
    override fun draft(channel: String, text: String) = note("rascunho: $text")
    override fun send(channel: String, text: String) = note("enviar: $text")
    override fun resend(message: String) = note("reenviar $message")
    override fun discard(message: String) = note("apagar $message")
    override suspend fun attach(channel: String, image: Chosen) {
        note("anexar em $channel")
        attached += image
    }
    override fun detach(channel: String, image: String) = note("tirar $image de $channel")
    override suspend fun thumb(image: String) = thumbNow(image)
    override suspend fun image(image: String) = imageNow(image).also { note("inteira $image") }
    override fun visitGuild(guild: String) = note("membros de $guild")
    override suspend fun editMessage(channel: String, message: String, text: String) =
        note("editar $message: $text")
    override suspend fun deleteMessage(channel: String, message: String) =
        note("apagar $message de $channel")
    override suspend fun loadOlder(channel: String) = note("anteriores")
    override suspend fun openDm(user: String) = "c-$user".also { note("conversa com $user") }
    override suspend fun addFriend(username: String) = note("pedir $username")
    override suspend fun acceptFriend(user: String) = note("aceitar $user")
    override suspend fun dropRequest(user: String) = note("desistir de $user")
    override suspend fun unfriend(user: String) = note("desfazer $user")
    override suspend fun joinGuild(code: String) = "g".also { note("convite $code") }
    override suspend fun leaveGuild(guild: String) = note("sair de $guild")
    override suspend fun logout() = note("sair")
    override suspend fun login(login: String, password: String) =
        codeNow.also { note("entrar $login $password") }
    override suspend fun register(
        login: String,
        username: String,
        email: String,
        password: String,
    ) = codeNow.also { note("cadastrar $login $username $email $password") }
    override suspend fun verify(challenge: String, code: String) = note("código $challenge $code")
    override suspend fun resendCode(challenge: String) = note("outro código $challenge")
    override suspend fun forgotPassword(login: String) =
        CodeRequest("d", null, 8u, 60u).also { note("esqueci $login") }
    override suspend fun resetPassword(challenge: String, code: String, password: String) =
        note("senha esquecida $challenge $code $password")
    override suspend fun account() = accountNow
    override suspend fun changeDisplayName(name: String) = note("trocar nome $name")
    override suspend fun changeUsername(username: String, password: String) =
        note("trocar @ $username $password")
    override suspend fun changeLogin(login: String, password: String) =
        note("trocar login $login $password")
    override suspend fun changeEmail(email: String, password: String) =
        code().also { note("trocar e-mail $email $password") }
    override suspend fun verifyEmail(challenge: String, code: String) =
        note("confirmar e-mail $challenge $code")
    override suspend fun changePassword(password: String, new: String) =
        note("trocar senha $password $new")
    override fun card(user: String, guild: String?) = cardNow.also { did += "cartão $user $guild" }
    override suspend fun profile(user: String) = profileNow.also {
        note("perfil $user")
        profileRefused?.let { why -> throw AppException.Refused(why) }
    }
    override suspend fun saveProfile(texts: ProfileTexts): Profile {
        note("salvar ${texts.about} ${texts.games} ${texts.steam}")
        return Profile(texts, profileNow.banner, profileNow.sinceMs).also { profileNow = it }
    }
    override suspend fun setStatus(status: Status) = note("status $status")
    override suspend fun picture(kind: PictureKind, picture: String) =
        pictureNow.also { note("imagem $kind $picture") }
    override suspend fun setPicture(kind: PictureKind, rgb: ByteArray): String? {
        note("trocar $kind")
        sentPicture = rgb
        return "nova"
    }
    override suspend fun removePicture(kind: PictureKind) = note("tirar $kind")
    override suspend fun endSession(session: String) = note("encerrar $session")
    override suspend fun endOtherSessions() = note("encerrar os outros")
}

/** Um código de 6 números, que só se pede de novo depois de [wait] segundos. */
fun code(wait: UInt = 60u) = CodeRequest("d", "ni***@ex***.com", 6u, wait)

fun testVault(file: File = File.createTempFile("sessao", "")) =
    Vault(file) { SecretKeySpec(ByteArray(32), "AES") }
