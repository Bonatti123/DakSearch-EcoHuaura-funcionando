use leptos::*;

#[component]
pub fn PdfPreview(file_url: ReadSignal<String>, is_open: ReadSignal<bool>) -> impl IntoView {
    view! {
        <Show when=move || is_open.get()>
            <div class="modal-overlay">
                <div class="modal-content">
                    <button on:click=move |_| /* cerrar modal */> "Cerrar" </button>
                    // Usamos un iframe que apunta al servidor Rust
                    <iframe
                        src=move || file_url.get()
                        width="100%"
                        height="600px"
                        style="border: none;">
                    </iframe>
                </div>
            </div>
        </Show>
    }
}
