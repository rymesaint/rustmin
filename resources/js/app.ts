import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import { createApp, h, type DefineComponent } from 'vue';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
    resolve: (name) => {
        const pages = import.meta.glob('./pages/**/*.vue', { eager: true }) as Record<
            string,
            { default: DefineComponent }
        >;
        const page = pages[`./pages/${name}.vue`];

        if (!page) {
            throw new Error(`Inertia page not found: ${name}`);
        }

        return page.default;
    },
    setup({ el, App, props, plugin }) {
        createApp({ render: () => h(App, props) })
            .use(plugin)
            .mount(el);
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
