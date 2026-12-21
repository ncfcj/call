//! Voz na barra de canais: o canal e quem está nele. O navegador não entra na voz (a voz é só pelo
//! app desktop, pelo Nexus); a lista vem do servidor, para todos os membros.

use leptos::prelude::*;
use proto::Channel;

use crate::store::Store;

/// Uma pessoa na lista de um canal de voz.
#[derive(Clone, PartialEq)]
struct Row {
    key: String,
    name: String,
    muted: bool,
    deafened: bool,
}

/// Um canal de voz e quem está nele, pelo que o servidor sabe.
#[component]
pub fn VoiceChannel(channel: Channel) -> impl IntoView {
    let store = expect_context::<Store>();
    let id = channel.id;
    let guild = channel.guild_id;

    let rows = move || {
        let mut list: Vec<Row> = store.voice_states.with(|v| {
            v.get(&guild)
                .map(|states| {
                    states
                        .values()
                        .filter(|s| s.channel_id == Some(id))
                        .map(|s| Row {
                            key: s.user_id.to_string(),
                            name: store.display_name(guild, s.user_id),
                            muted: s.muted,
                            deafened: s.deafened,
                        })
                        .collect()
                })
                .unwrap_or_default()
        });
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    };

    view! {
        <div class="channel voice" title="A voz é pelo app desktop">
            "🔊 " {channel.name}
        </div>
        <ul class="voice-members">
            {move || {
                rows()
                    .into_iter()
                    .map(|row| {
                        let icon = if row.deafened {
                            Some(("Sem som e sem microfone", "🎧✕"))
                        } else if row.muted {
                            Some(("Microfone fechado", "🔇"))
                        } else {
                            None
                        };
                        view! {
                            <li class:muted=row.muted data-user=row.key>
                                <span class="voice-dot"></span>
                                {row.name}
                                {icon.map(|(title, text)| view! { <span class="mic-off" title=title>{text}</span> })}
                            </li>
                        }
                    })
                    .collect_view()
            }}
        </ul>
    }
}
