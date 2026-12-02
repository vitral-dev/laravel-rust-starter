import { Head, useForm } from '@inertiajs/react';
import { VitralClient } from '@vitral-dev/client';
import { type FormEvent, useEffect, useState } from 'react';

interface Message {
    id: string;
    text: string;
    at: number;
}

interface Props {
    /** Engine URL as the browser reaches it (http or https); the live subscription uses its WebSocket. */
    vitralUrl: string;
    maxLength: number;
}

const clients = new Map<string, VitralClient>();

function vitralClient(url: string): VitralClient {
    const socketUrl = url.replace(/^http/, 'ws');
    let client = clients.get(socketUrl);
    if (!client) {
        client = new VitralClient(socketUrl);
        clients.set(socketUrl, client);
    }
    return client;
}

/** A short-lived guest JWT from Laravel (local/dev only). Throwing makes the client retry with backoff. */
async function fetchGuestToken(): Promise<string> {
    const response = await fetch('/vitral/token', {
        headers: { Accept: 'application/json' },
        credentials: 'same-origin',
    });
    const body = (await response.json().catch(() => ({}))) as { token?: string; error?: string };
    if (!response.ok || !body.token) throw new Error(body.error ?? `HTTP ${response.status}`);
    return body.token;
}

function useLiveMessages(vitralUrl: string) {
    const [messages, setMessages] = useState<Message[] | undefined>(undefined);
    const [error, setError] = useState<string | null>(null);
    const [live, setLive] = useState(false);

    useEffect(() => {
        const client = vitralClient(vitralUrl);
        client.setAuth(fetchGuestToken);

        const stopAuth = client.onAuthChange((state) => setLive(state.isAuthenticated));
        const stopAuthErrors = client.onAuthError((message) => setError(message));
        const unsubscribe = client.subscribe(
            'listMessages',
            {},
            (result) => {
                setMessages(result as unknown as Message[]);
                setError(null);
            },
            (message) => setError(message),
        );

        return () => {
            unsubscribe();
            stopAuthErrors();
            stopAuth();
        };
    }, [vitralUrl]);

    return { messages, error, live };
}

const timeFormat = new Intl.DateTimeFormat(undefined, { hour: '2-digit', minute: '2-digit', second: '2-digit' });

export default function Board({ vitralUrl, maxLength }: Props) {
    const { messages, error, live } = useLiveMessages(vitralUrl);
    const { data, setData, post, processing, errors, reset, clearErrors } = useForm({ text: '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        post('/messages', {
            preserveScroll: true,
            onSuccess: () => {
                reset('text');
                clearErrors();
            },
        });
    }

    return (
        <>
            <Head title="Live board" />
            <div className="min-h-screen bg-[#FDFDFC] px-6 py-12 text-[#1b1b18]">
                <main className="mx-auto flex max-w-xl flex-col gap-6">
                    <header className="flex items-baseline justify-between gap-4">
                        <h1 className="text-2xl font-semibold">Live board</h1>
                        <span
                            className={`text-xs font-medium ${live ? 'text-emerald-700' : 'text-[#706f6c]'}`}
                            aria-live="polite"
                        >
                            {live ? '● live' : '○ connecting…'}
                        </span>
                    </header>
                    <p className="text-sm text-[#706f6c]">
                        Posts go through Laravel to a Vitral mutation. Every open page receives the new list over a live
                        query. Showing the latest 50, newest last.
                    </p>

                    {error && (
                        <div
                            role="alert"
                            className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-800"
                        >
                            Live updates are unavailable: {error}
                        </div>
                    )}

                    <section aria-label="Messages" className="rounded-lg border border-[#19140035] bg-white">
                        {messages === undefined ? (
                            <p className="px-4 py-6 text-sm text-[#706f6c]">Loading messages…</p>
                        ) : messages.length === 0 ? (
                            <p className="px-4 py-6 text-sm text-[#706f6c]">No messages yet. Be the first to post.</p>
                        ) : (
                            <ul className="divide-y divide-[#19140015]">
                                {messages.map((message) => (
                                    <li key={message.id} className="flex gap-3 px-4 py-3 text-sm">
                                        <time
                                            className="shrink-0 text-[#706f6c] tabular-nums"
                                            dateTime={new Date(message.at).toISOString()}
                                        >
                                            {timeFormat.format(message.at)}
                                        </time>
                                        <span className="break-words whitespace-pre-wrap">{message.text}</span>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>

                    <form onSubmit={submit} className="flex flex-col gap-2">
                        <label htmlFor="text" className="text-sm font-medium">
                            New message
                        </label>
                        <div className="flex gap-2">
                            <input
                                id="text"
                                name="text"
                                value={data.text}
                                maxLength={maxLength}
                                onChange={(event) => setData('text', event.target.value)}
                                placeholder="Say something…"
                                autoComplete="off"
                                className="flex-1 rounded-md border border-[#19140035] px-3 py-2 text-sm focus:border-[#1b1b18] focus:outline-none"
                            />
                            <button
                                type="submit"
                                disabled={processing || data.text.trim() === ''}
                                className="rounded-md bg-[#1b1b18] px-4 py-2 text-sm font-medium text-white disabled:opacity-40"
                            >
                                {processing ? 'Posting…' : 'Post'}
                            </button>
                        </div>
                        {errors.text && (
                            <p role="alert" className="text-sm text-red-700">
                                {errors.text}
                            </p>
                        )}
                    </form>
                </main>
            </div>
        </>
    );
}
