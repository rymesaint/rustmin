<script setup lang="ts">
import { Head, Link, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue';

import AppLayout from '@/components/AppLayout.vue';
import GlassCard from '@/components/GlassCard.vue';
import SearchableSelect from '@/components/SearchableSelect.vue';
import TerminalConsole from '@/components/TerminalConsole.vue';

interface VsInfo {
    domain: string;
    id: string;
    server_type: string;
    url: string;
    username: string;
    home: string;
    html_dir: string;
    created_on: string;
    ip_address: string;
    features: string[];
    webserver: string;
    native: boolean;
    legacy: boolean;
    php_mode: string;
    php_version: string;
    php_error_log: string;
    access_log: string;
    error_log: string;
    ssl_expiry: string;
    ssl_candidates: string;
    disabled: boolean;
}

interface WebServerStatus {
    id: string;
    label: string;
    unit: string;
    installed: boolean;
    active: boolean;
}

interface FeatureDef {
    code: string;
    description: string;
    enabled: string;
}

interface DnsRecord {
    name: string;
    record_type: string;
    value: string;
}

interface RedirectInfo {
    path: string;
    dest: string;
    raw: string;
}

interface ProxyInfo {
    path: string;
    url: string;
    raw: string;
}

interface InstalledScript {
    script_type: string;
    name: string;
    version: string;
    path: string;
    raw: string;
}

interface AvailableScript {
    script_type: string;
    name: string;
    description: string;
    versions: string[];
}

interface SslInfo {
    cert_file: string;
    key_file: string;
    key_type: string;
    cn: string;
    issuer_cn: string;
    issuer_o: string;
    not_after: string;
    cert_type: string;
    alt_names: string[];
}

interface DiskUsage {
    updated: number;
    home_bytes: number | null;
    public_html_bytes: number | null;
}

interface TerminalData {
    domain: string;
    username: string;
    home: string;
    hostname: string;
    account_exists: boolean;
}

interface Props {
    user: string;
    hostname: string;
    domains: string[];
    domainsAvailable: boolean;
    selected: string;
    info: VsInfo | null;
    features: FeatureDef[];
    watchedPhpIni: string[];
    diskUsage: DiskUsage | null;
    nginxPath: string;
    webservers?: WebServerStatus[];
    activeWebserver?: string | null;
}

const props = defineProps<Props>();
const page = usePage();
const errors = computed(() => (page.props.errors ?? {}) as Record<string, string>);

type VsTab = 'create' | 'manage' | 'migrate' | 'apps' | 'dns' | 'web' | 'ssl' | 'terminal' | 'delete' | 'logs';

const TABS: { id: VsTab; label: string }[] = [
    { id: 'create', label: 'Buat Baru' },
    { id: 'manage', label: 'Kelola' },
    { id: 'migrate', label: 'Migrasi' },
    { id: 'apps', label: 'Web Apps' },
    { id: 'dns', label: 'DNS Settings' },
    { id: 'web', label: 'Web Configuration' },
    { id: 'ssl', label: 'SSL' },
    { id: 'terminal', label: 'Terminal' },
    { id: 'delete', label: 'Hapus VS' },
    { id: 'logs', label: 'Logs & Reports' },
];

const activeTab = ref<VsTab>(
    (() => {
        try {
            const stored = sessionStorage.getItem('vservers-active-tab') as VsTab | null;
            return stored && TABS.some((tab) => tab.id === stored) ? stored : 'manage';
        } catch {
            return 'manage';
        }
    })(),
);

watch(activeTab, (tab) => {
    try {
        sessionStorage.setItem('vservers-active-tab', tab);
    } catch {
        // Tab tetap berfungsi untuk kunjungan ini.
    }
});

const sslInfo = ref<SslInfo | null>(null);
const dnsRecords = ref<DnsRecord[]>([]);
const redirects = ref<RedirectInfo[]>([]);
const proxies = ref<ProxyInfo[]>([]);
const scripts = ref<InstalledScript[]>([]);
const availableScripts = ref<AvailableScript[]>([]);
const phpVersions = ref<string[]>([]);
const phpIni = ref<[string, string][]>([]);
const nginxContent = ref('');
const terminalData = ref<TerminalData | null>(null);

const tabDataLoaded = ref<Record<string, string>>({});

async function fetchJson<T>(url: string): Promise<T> {
    const response = await fetch(url, { headers: { Accept: 'application/json' } });
    return (await response.json()) as T;
}

async function loadTabData(tab: VsTab) {
    const domain = props.selected;
    if (!domain || (tab !== 'ssl' && tab !== 'dns' && tab !== 'apps' && tab !== 'web' && tab !== 'terminal')) {
        return;
    }
    if (tabDataLoaded.value[tab] === domain) {
        return;
    }
    tabDataLoaded.value = { ...tabDataLoaded.value, [tab]: domain };
    try {
        if (tab === 'ssl') {
            const data = await fetchJson<{ ssl_info: SslInfo | null }>(
                `/virtualservers/ssl-data?domain=${encodeURIComponent(domain)}`,
            );
            if (props.selected === domain) {
                sslInfo.value = data.ssl_info ?? null;
            }
        } else if (tab === 'dns') {
            const data = await fetchJson<{ records: DnsRecord[] }>(
                `/virtualservers/dns-data?domain=${encodeURIComponent(domain)}`,
            );
            if (props.selected === domain) {
                dnsRecords.value = data.records ?? [];
            }
        } else if (tab === 'apps') {
            const data = await fetchJson<{ scripts: InstalledScript[]; available_scripts: AvailableScript[] }>(
                `/virtualservers/apps-data?domain=${encodeURIComponent(domain)}`,
            );
            if (props.selected === domain) {
                scripts.value = data.scripts ?? [];
                availableScripts.value = data.available_scripts ?? [];
            }
        } else if (tab === 'terminal') {
            const data = await fetchJson<TerminalData>(
                `/virtualservers/terminal-data?domain=${encodeURIComponent(domain)}`,
            );
            if (props.selected === domain) {
                terminalData.value = data;
            }
        } else {
            const data = await fetchJson<{
                redirects: RedirectInfo[];
                proxies: ProxyInfo[];
                php_ini: [string, string][];
                php_versions: string[];
                nginx_content: string;
            }>(`/virtualservers/web-data?domain=${encodeURIComponent(domain)}`);
            if (props.selected === domain) {
                redirects.value = data.redirects ?? [];
                proxies.value = data.proxies ?? [];
                phpIni.value = data.php_ini ?? [];
                phpVersions.value = data.php_versions ?? [];
                nginxContent.value = data.nginx_content ?? '';
            }
        }
        if (props.selected !== domain) {
            tabDataLoaded.value = { ...tabDataLoaded.value, [tab]: '' };
        }
    } catch {
        tabDataLoaded.value = { ...tabDataLoaded.value, [tab]: '' };
    }
}

function invalidateTabData(tab: VsTab) {
    tabDataLoaded.value = { ...tabDataLoaded.value, [tab]: '' };
    void loadTabData(tab);
}

watch(
    activeTab,
    (tab) => {
        void loadTabData(tab);
    },
    { immediate: true },
);

watch(
    () => props.selected,
    () => {
        void loadTabData(activeTab.value);
    },
);

onMounted(() => {
    router.on('finish', (event: unknown) => {
        const visit = (event as { detail?: { visit?: { method?: string } } }).detail?.visit;
        if (visit?.method && visit.method !== 'get') {
            invalidateTabData(activeTab.value);
        }
    });
});

function selectDomain(domain: string) {
    router.get('/virtualservers', { domain }, { preserveState: true, preserveScroll: true });
}

const domainOptions = computed(() => props.domains.map((domain) => ({ value: domain, label: domain })));

// --- Log langsung untuk operasi background ---

const showLog = ref(false);
const logTitle = ref('');
const logLines = ref<string[]>([]);
const logFinished = ref(false);

const logOutcome = computed<'running' | 'success' | 'warning' | 'failure' | 'done'>(() => {
    if (!logFinished.value) {
        return 'running';
    }
    for (let i = logLines.value.length - 1; i >= 0; i--) {
        const line = logLines.value[i];
        if (line.includes('SELESAI DENGAN PERINGATAN')) {
            return 'warning';
        }
        if (line.includes('BERHASIL')) {
            return 'success';
        }
        if (line.includes('[GAGAL]') || line.includes(' GAGAL:')) {
            return 'failure';
        }
    }
    return 'done';
});

const logOutcomeLabel = computed(() => {
    switch (logOutcome.value) {
        case 'success':
            return 'BERHASIL';
        case 'warning':
            return 'SELESAI DENGAN PERINGATAN';
        case 'failure':
            return 'GAGAL — periksa log';
        case 'done':
            return 'Selesai — periksa log';
        default:
            return 'Berjalan…';
    }
});

const logOutcomeClass = computed(() => {
    switch (logOutcome.value) {
        case 'success':
            return 'border-emerald-400/25 bg-emerald-400/10 text-emerald-300';
        case 'failure':
            return 'border-rose-400/25 bg-rose-400/10 text-rose-300';
        case 'warning':
            return 'border-amber-400/25 bg-amber-400/10 text-amber-300';
        case 'done':
            return 'border-white/15 bg-white/5 text-white/60';
        default:
            return 'border-amber-400/25 bg-amber-400/10 text-amber-300';
    }
});
const logPre = ref<HTMLPreElement | null>(null);
let logSource: EventSource | null = null;

function closeLogSource() {
    if (logSource) {
        logSource.close();
        logSource = null;
    }
}

function connectLog(op: string, title: string) {
    closeLogSource();
    logLines.value = [];
    logFinished.value = false;
    logTitle.value = title;
    showLog.value = true;
    nextTick(() => {
        document.getElementById('vs-live-log')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    });
    logSource = new EventSource(`/virtualservers/op-log?op=${encodeURIComponent(op)}`);
    logSource.addEventListener('update', (event) => {
        const data = (event as MessageEvent).data as string;
        if (data === '</stream>') {
            if (op === 'letsencrypt') {
                invalidateTabData('ssl');
            }
            if (op === 'script') {
                invalidateTabData('apps');
            }
            logFinished.value = true;
            if (logLines.value.length === 0) {
                logLines.value.push(
                    '[panel] Proses selesai tanpa output log — periksa kembali halaman ini beberapa saat lagi.',
                );
            }
            closeLogSource();
            setTimeout(() => router.reload(), 1500);
            return;
        }
        logLines.value.push(data);
        if (logLines.value.length > 1000) {
            logLines.value.splice(0, logLines.value.length - 1000);
        }
        nextTick(() => {
            if (logPre.value) logPre.value.scrollTop = logPre.value.scrollHeight;
        });
    });
    logSource.onerror = () => {
        if (!logFinished.value) {
            logFinished.value = true;
            logLines.value.push('[panel] Koneksi log terputus — periksa kembali halaman ini beberapa saat lagi.');
        }
    };
}

function closeLog() {
    closeLogSource();
    showLog.value = false;
}

onUnmounted(closeLogSource);

function xsrfToken(): string {
    const entry = document.cookie.split('; ').find((cookie) => cookie.startsWith('XSRF-TOKEN='));
    return entry ? decodeURIComponent(entry.slice('XSRF-TOKEN='.length)) : '';
}

async function liveSubmit(url: string, body: URLSearchParams, op: string, title: string): Promise<boolean> {
    try {
        const response = await fetch(url, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/x-www-form-urlencoded',
                'X-XSRF-TOKEN': xsrfToken(),
                Accept: 'application/json',
            },
            body,
        });
        const data = (await response.json()) as { started: boolean; message: string };
        if (!data.started) {
            window.alert(data.message);
            return false;
        }
        connectLog(op, title);
        return true;
    } catch {
        window.alert('Operasi gagal dimulai.');
        return false;
    }
}

// --- Konfirmasi generik ---

const confirmState = ref<{ title: string; message: string; run: () => void } | null>(null);

function askConfirm(title: string, message: string, run: () => void) {
    confirmState.value = { title, message, run };
}

function confirmRun() {
    const state = confirmState.value;
    confirmState.value = null;
    state?.run();
}

// --- Wizard buat baru ---

type CreateKind = 'top' | 'subserver' | 'subdomain' | 'alias';

const KIND_INFO: Record<CreateKind, { label: string; hint: string }> = {
    top: {
        label: 'Virtual Server',
        hint: 'Server top-level baru dengan user, home directory, dan login panel sendiri.',
    },
    subserver: { label: 'Sub-Server', hint: 'Virtual server baru di bawah user pemilik server induk yang dipilih.' },
    subdomain: { label: 'Subdomain', hint: 'Subdomain di bawah server induk, HTML-nya di public_html/subdomain.' },
    alias: { label: 'Alias Server', hint: 'Nama domain lain yang mengarah ke website server target.' },
};

const createStep = ref(1);
const createKind = ref<CreateKind>('top');
const createDomain = ref('');
const createUser = ref('');
const createPassword = ref('');
const createDesc = ref('');
const createIp = ref('');
const createParent = ref('');
const createTarget = ref('');
const createAliasMode = ref('alias');
const createFeatures = ref<string[]>(['web', 'dns', 'mail', 'mysql']);
const createWebserver = ref(props.activeWebserver ?? props.webservers?.find((ws) => ws.installed)?.id ?? 'nginx');

watch(
    () => props.activeWebserver,
    (value) => {
        if (value) {
            createWebserver.value = value;
        }
    },
);

const webserverLabel = computed(
    () => props.webservers?.find((ws) => ws.id === createWebserver.value)?.label ?? createWebserver.value,
);
const noWebserverInstalled = computed(() => !(props.webservers ?? []).some((ws) => ws.installed));

const featureChoices = computed(() =>
    props.features.filter((f) =>
        [
            'unix',
            'dir',
            'webmin',
            'web',
            'dns',
            'mail',
            'mysql',
            'postgres',
            'logrotate',
            'spam',
            'ftp',
            'ssl',
        ].includes(f.code),
    ),
);

function generatePassword(): string {
    const chars = 'abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!@#%';
    let out = '';
    const arr = new Uint32Array(18);
    crypto.getRandomValues(arr);
    for (const n of arr) {
        out += chars[n % chars.length];
    }
    return out;
}

function toggleFeature(code: string, checked: boolean) {
    if (checked && !createFeatures.value.includes(code)) {
        createFeatures.value.push(code);
    } else if (!checked) {
        createFeatures.value = createFeatures.value.filter((f) => f !== code);
    }
}

const step1Valid = computed(() => {
    if (!createDomain.value.trim()) return false;
    if (createKind.value === 'top') return createUser.value.trim().length >= 2 && createPassword.value.length >= 8;
    if (createKind.value === 'subserver' || createKind.value === 'subdomain') return createParent.value.length > 0;
    return createTarget.value.length > 0;
});

async function submitCreate() {
    const body = new URLSearchParams({
        kind: createKind.value,
        domain: createDomain.value.trim().toLowerCase(),
        user: createUser.value.trim(),
        password: createPassword.value,
        parent: createParent.value,
        target: createTarget.value,
        alias_mode: createAliasMode.value,
        desc: createDesc.value,
        ip: createIp.value.trim(),
    });
    if (createKind.value !== 'alias') {
        body.append('webserver', createWebserver.value);
    }
    for (const feature of createFeatures.value) {
        body.append('features[]', feature);
    }
    await liveSubmit('/virtualservers/create-live', body, 'create', `Pembuatan ${createDomain.value.trim()}`);
    createStep.value = 1;
}

const migrateWebserver = ref(props.activeWebserver ?? props.webservers?.find((ws) => ws.installed)?.id ?? 'nginx');

async function submitMigrate(dryRun: boolean) {
    const body = new URLSearchParams({
        domain: props.selected,
        webserver: migrateWebserver.value,
        dry_run: dryRun ? '1' : '0',
    });
    await liveSubmit(
        '/virtualservers/migrate-live',
        body,
        'migrate',
        `${dryRun ? 'Dry-run migrasi' : 'Migrasi'} ${props.selected}`,
    );
}

// --- Kelola ---

const newDomainName = ref('');
const ipMode = ref('default');
const newIp = ref('');
const cloneNewDomain = ref('');
const cloneNewUser = ref('');
const clonePassword = ref('');
const cloneIp = ref('');
const certText = ref('');
const keyText = ref('');
const chainText = ref('');

type CertSource = 'paste' | 'upload' | 'path' | 'existing';
const certSource = ref<CertSource>('paste');
const keySource = ref<CertSource>('paste');
const chainSource = ref<CertSource>('paste');
const certPath = ref('');
const keyPath = ref('');
const chainPath = ref('');
const certFile = ref<File | null>(null);
const keyFile = ref<File | null>(null);
const chainFile = ref<File | null>(null);

const certUploadForm = useForm({
    domain: props.selected,
    cert_file: null as File | null,
    key_file: null as File | null,
    chain_file: null as File | null,
    use_newkey: false as boolean,
});

function onCertFileChange(event: Event) {
    const input = event.target as HTMLInputElement;
    certFile.value = input.files?.[0] ?? null;
}

function onKeyFileChange(event: Event) {
    const input = event.target as HTMLInputElement;
    keyFile.value = input.files?.[0] ?? null;
}

function onChainFileChange(event: Event) {
    const input = event.target as HTMLInputElement;
    chainFile.value = input.files?.[0] ?? null;
}

function submitCertSmart() {
    if (keySource.value === 'existing') {
        if (certSource.value === 'upload') {
            if (!certFile.value) {
                window.alert('Pilih file sertifikat terlebih dahulu.');
                return;
            }
            certUploadForm.domain = props.selected;
            certUploadForm.cert_file = certFile.value;
            certUploadForm.key_file = null;
            certUploadForm.chain_file = null;
            certUploadForm.use_newkey = true;
            certUploadForm.post('/virtualservers/cert-upload', { forceFormData: true, preserveScroll: true });
            return;
        }
        if (certSource.value === 'path') {
            router.post(
                '/virtualservers/cert-paths',
                { domain: props.selected, cert_path: certPath.value.trim(), use_newkey: true },
                { preserveScroll: true },
            );
            return;
        }
        router.post(
            '/virtualservers/cert',
            { domain: props.selected, cert: certText.value, use_newkey: true },
            { preserveScroll: true },
        );
        return;
    }

    const anyUpload = certSource.value === 'upload' || keySource.value === 'upload' || chainSource.value === 'upload';
    if (anyUpload) {
        if (certSource.value !== 'upload' || keySource.value !== 'upload' || !certFile.value || !keyFile.value) {
            window.alert('Mode unggahan mengharuskan sertifikat dan kunci sama-sama dipilih sebagai file.');
            return;
        }
        certUploadForm.domain = props.selected;
        certUploadForm.cert_file = certFile.value;
        certUploadForm.key_file = keyFile.value;
        certUploadForm.chain_file = chainSource.value === 'upload' ? chainFile.value : null;
        certUploadForm.use_newkey = false;
        certUploadForm.post('/virtualservers/cert-upload', { forceFormData: true, preserveScroll: true });
        return;
    }

    if (certSource.value === 'path' || keySource.value === 'path') {
        if (certSource.value !== 'path' || keySource.value !== 'path') {
            window.alert('Mode path file mengharuskan sertifikat dan kunci sama-sama path di server.');
            return;
        }
        router.post(
            '/virtualservers/cert-paths',
            {
                domain: props.selected,
                cert_path: certPath.value.trim(),
                key_path: keyPath.value.trim(),
                chain_path: chainSource.value === 'path' ? chainPath.value.trim() : '',
            },
            { preserveScroll: true },
        );
        return;
    }

    submitCert();
}

const leCheckFirst = ref(false);

const genMode = ref('self');
const genOrg = ref('');
const genUnit = ref('');
const genCountry = ref('');
const genState = ref('');
const genLocality = ref('');
const genEmail = ref('');
const genCn = ref('');
const genSha2 = ref(false);
const genEc = ref(false);

function submitGenerateCert() {
    router.post(
        '/virtualservers/generate-cert',
        {
            domain: props.selected,
            mode: genMode.value,
            org: genOrg.value.trim(),
            unit: genUnit.value.trim(),
            country: genCountry.value.trim(),
            state: genState.value.trim(),
            locality: genLocality.value.trim(),
            email: genEmail.value.trim(),
            cn: genCn.value.trim(),
            sha2: genSha2.value,
            ec: genEc.value,
        },
        { preserveScroll: true },
    );
}
const deleteConfirmText = ref('');

function submitRename() {
    router.post(
        '/virtualservers/action',
        { action: 'rename', domain: props.selected, new_domain: newDomainName.value.trim().toLowerCase() },
        { preserveScroll: true },
    );
}

function submitSetIp() {
    router.post(
        '/virtualservers/action',
        { action: 'set-ip', domain: props.selected, ip: ipMode.value === 'default' ? 'default' : newIp.value.trim() },
        { preserveScroll: true },
    );
}

function submitServerAction(action: string) {
    router.post('/virtualservers/action', { action, domain: props.selected }, { preserveScroll: true });
}

async function submitClone() {
    const body = new URLSearchParams({
        domain: props.selected,
        new_domain: cloneNewDomain.value.trim().toLowerCase(),
        new_user: cloneNewUser.value.trim(),
        password: clonePassword.value,
        ip: cloneIp.value.trim(),
    });
    await liveSubmit('/virtualservers/clone-live', body, 'clone', `Clone ${props.selected}`);
}

async function submitDelete() {
    const body = new URLSearchParams({ domain: props.selected, confirm_domain: deleteConfirmText.value.trim() });
    await liveSubmit('/virtualservers/delete-live', body, 'delete', `Hapus ${props.selected}`);
}

function submitCert() {
    router.post(
        '/virtualservers/cert',
        { domain: props.selected, cert: certText.value, key: keyText.value, chain: chainText.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                certText.value = '';
                keyText.value = '';
                chainText.value = '';
            },
        },
    );
}

async function submitLetsEncrypt() {
    const body = new URLSearchParams({ domain: props.selected, check_first: leCheckFirst.value ? 'true' : 'false' });
    await liveSubmit('/virtualservers/letsencrypt-live', body, 'letsencrypt', `LetsEncrypt ${props.selected}`);
}

// --- Web apps ---

const appType = ref('');
const appPath = ref('/');
const appDbType = ref('mysql');
const appDbName = ref('');
const appNewDb = ref(false);
const availableOptions = computed(() =>
    availableScripts.value.map((s) => ({
        value: s.script_type,
        label: s.name ? `${s.name} (${s.script_type})` : s.script_type,
    })),
);

async function submitScript() {
    const body = new URLSearchParams({
        domain: props.selected,
        script_type: appType.value,
        path: appPath.value.trim() || '/',
        db_type: appDbName.value.trim() ? appDbType.value : '',
        db_name: appDbName.value.trim(),
        new_db: appNewDb.value ? '1' : '0',
    });
    await liveSubmit('/virtualservers/script-live', body, 'script', `Install ${appType.value}`);
}

// --- DNS ---

const dnsEnabled = computed(() => props.info?.features.includes('dns') ?? false);
const hasSpf = computed(() => dnsRecords.value.some((r) => r.record_type === 'TXT' && r.value.includes('v=spf1')));
const hasDmarc = computed(() => dnsRecords.value.some((r) => r.name.includes('_dmarc')));

const newRecordName = ref('');
const newRecordType = ref('A');
const newRecordValue = ref('');
const newRecordTtl = ref('3600');
const dnsDeleteTarget = ref<DnsRecord | null>(null);

function submitDnsOption(option: string, enabled: boolean) {
    router.post('/virtualservers/dns-option', { domain: props.selected, option, enabled }, { preserveScroll: true });
}

function submitDnsAdd() {
    router.post(
        '/virtualservers/dns-add',
        {
            domain: props.selected,
            name: newRecordName.value.trim(),
            record_type: newRecordType.value,
            value: newRecordValue.value.trim(),
            ttl: Number(newRecordTtl.value) || 3600,
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                newRecordName.value = '';
                newRecordValue.value = '';
            },
        },
    );
}

function submitDnsRemove() {
    if (!dnsDeleteTarget.value) return;
    const record = dnsDeleteTarget.value;
    router.post(
        '/virtualservers/dns-remove',
        { domain: props.selected, name: record.name, record_type: record.record_type, value: record.value },
        {
            preserveScroll: true,
            onSuccess: () => {
                dnsDeleteTarget.value = null;
            },
        },
    );
}

// --- Web configuration ---

const nginxText = ref('');

watch(
    () => [props.selected, nginxContent.value] as const,
    ([, content]) => {
        nginxText.value = content;
    },
);

function submitNginx() {
    router.post('/servers/config', { path: props.nginxPath, content: nginxText.value }, { preserveScroll: true });
}

const wholeProxyUrl = ref('');
const dirProxyPath = ref('');
const dirProxyUrl = ref('');
const dirProxyDeleteTarget = ref<ProxyInfo | null>(null);

function submitWholeProxy() {
    router.post(
        '/virtualservers/web-proxy',
        { domain: props.selected, url: wholeProxyUrl.value.trim() },
        { preserveScroll: true },
    );
}

function submitDirProxy() {
    router.post(
        '/virtualservers/proxy',
        { domain: props.selected, path: dirProxyPath.value.trim(), url: dirProxyUrl.value.trim() },
        {
            preserveScroll: true,
            onSuccess: () => {
                dirProxyPath.value = '';
                dirProxyUrl.value = '';
            },
        },
    );
}

function submitDirProxyDelete() {
    if (!dirProxyDeleteTarget.value) return;
    router.post(
        '/virtualservers/proxy-delete',
        { domain: props.selected, path: dirProxyDeleteTarget.value.path },
        {
            preserveScroll: true,
            onSuccess: () => {
                dirProxyDeleteTarget.value = null;
            },
        },
    );
}

const phpIniValues = reactive<Record<string, string>>({});

watch(
    () => [props.selected, phpIni.value] as const,
    ([, pairs]) => {
        for (const key of props.watchedPhpIni) {
            phpIniValues[key] = pairs.find(([name]) => name === key)?.[1] ?? '';
        }
    },
    { immediate: true },
);

function submitPhpIni(directive: string) {
    router.post(
        '/virtualservers/php-ini',
        { domain: props.selected, directive, value: phpIniValues[directive] ?? '' },
        { preserveScroll: true },
    );
}

const phpVersionPick = ref(props.info?.php_version ?? '');
const phpModePick = ref(props.info?.php_mode ?? 'fpm');
const fpmModePick = ref('dynamic');

watch(
    () => props.info,
    (info) => {
        if (info) {
            phpVersionPick.value = info.php_version;
            phpModePick.value = info.php_mode || 'fpm';
        }
    },
);

function submitPhpVersion() {
    router.post(
        '/virtualservers/php-version',
        { domain: props.selected, version: phpVersionPick.value },
        { preserveScroll: true },
    );
}

function submitPhpMode() {
    router.post(
        '/virtualservers/php-mode',
        { domain: props.selected, mode: phpModePick.value, fpm_mode: fpmModePick.value },
        { preserveScroll: true },
    );
}

const newRedirectPath = ref('');
const newRedirectDest = ref('');
const newRedirectExact = ref(false);
const redirectDeleteTarget = ref<RedirectInfo | null>(null);

function submitRedirect() {
    router.post(
        '/virtualservers/redirect',
        {
            domain: props.selected,
            path: newRedirectPath.value.trim(),
            dest: newRedirectDest.value.trim(),
            exact: newRedirectExact.value,
        },
        {
            preserveScroll: true,
            onSuccess: () => {
                newRedirectPath.value = '';
                newRedirectDest.value = '';
                newRedirectExact.value = false;
            },
        },
    );
}

function submitRedirectDelete() {
    if (!redirectDeleteTarget.value) return;
    router.post(
        '/virtualservers/redirect-delete',
        { domain: props.selected, path: redirectDeleteTarget.value.path },
        {
            preserveScroll: true,
            onSuccess: () => {
                redirectDeleteTarget.value = null;
            },
        },
    );
}

// --- Logs & reports ---

const diskUsage = ref<DiskUsage | null>(props.diskUsage);
let diskPollTimer: ReturnType<typeof setInterval> | null = null;
let diskBaseline = 0;

watch(
    () => props.diskUsage,
    (value) => {
        diskUsage.value = value;
    },
);

function stopDiskPoll() {
    if (diskPollTimer) {
        clearInterval(diskPollTimer);
        diskPollTimer = null;
    }
}

onUnmounted(stopDiskPoll);

function formatBytes(bytes: number | null | undefined): string {
    if (bytes === null || bytes === undefined) return '—';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    if (bytes < 1024 ** 4) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
    return `${(bytes / 1024 ** 4).toFixed(2)} TB`;
}

function submitDiskCalc() {
    diskBaseline = diskUsage.value?.updated ?? 0;
    router.post(
        '/virtualservers/disk-calc',
        { domain: props.selected },
        {
            preserveScroll: true,
            onSuccess: () => {
                stopDiskPoll();
                let tries = 0;
                diskPollTimer = setInterval(async () => {
                    tries += 1;
                    try {
                        const response = await fetch(
                            `/virtualservers/disk-usage?domain=${encodeURIComponent(props.selected)}`,
                            {
                                headers: { Accept: 'application/json' },
                            },
                        );
                        const data = (await response.json()) as DiskUsage;
                        if (data.updated > diskBaseline) {
                            diskUsage.value = data;
                            stopDiskPoll();
                        }
                    } catch {
                        // coba lagi pada interval berikutnya
                    }
                    if (tries > 60) stopDiskPoll();
                }, 5000);
            },
        },
    );
}

const logKind = ref('access');
const logText = ref('');
const logLoading = ref(false);

async function loadLog(kind: string) {
    logKind.value = kind;
    logLoading.value = true;
    try {
        const response = await fetch(
            `/virtualservers/logs?domain=${encodeURIComponent(props.selected)}&kind=${encodeURIComponent(kind)}`,
            {
                headers: { Accept: 'application/json' },
            },
        );
        const data = (await response.json()) as { text: string };
        logText.value = data.text;
    } catch {
        logText.value = 'Log tidak dapat dimuat.';
    } finally {
        logLoading.value = false;
    }
}

const LOG_KINDS = [
    { id: 'access', label: 'Nginx Access Log' },
    { id: 'error', label: 'Nginx Error Log' },
    { id: 'php', label: 'PHP Error Log' },
    { id: 'action', label: 'Action Log' },
];
</script>

<template>
    <Head title="Virtual Servers" />

    <AppLayout :user="props.user" :hostname="props.hostname" title="Virtual Servers" subtitle="Sistem">
        <GlassCard title="Virtual Server">
            <template #actions>
                <span class="text-xs text-white/30"
                    >{{ domains.length }} server · Virtualmin
                    {{ domainsAvailable ? 'terhubung' : 'tidak terhubung' }}</span
                >
            </template>
            <div class="flex flex-wrap items-end gap-2">
                <label class="block min-w-64 flex-1 sm:max-w-sm">
                    <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                        >Virtual server terpilih</span
                    >
                    <SearchableSelect
                        :model-value="selected"
                        :options="domainOptions"
                        placeholder="Pilih virtual server…"
                        @update:model-value="selectDomain"
                    />
                </label>
                <p v-if="info" class="pb-1 font-mono text-[11px] text-white/35">
                    {{ info.server_type }} · {{ info.username }} · {{ info.ip_address }}
                    <span
                        v-if="info.native"
                        class="ml-2 rounded-full border border-emerald-400/25 bg-emerald-400/10 px-2 py-0.5 text-[10px] text-emerald-300"
                        >Native RustMin</span
                    >
                    <span
                        v-else-if="info.legacy"
                        class="ml-2 rounded-full border border-amber-400/25 bg-amber-400/10 px-2 py-0.5 text-[10px] text-amber-200"
                        >Legacy Virtualmin</span
                    >
                </p>
            </div>
        </GlassCard>

        <div
            class="glass-scroll flex gap-1 overflow-x-auto rounded-2xl border border-white/10 bg-white/[0.04] p-1.5 backdrop-blur-2xl"
        >
            <button
                v-for="tab in TABS"
                :key="tab.id"
                type="button"
                class="shrink-0 rounded-xl px-3.5 py-2 text-xs font-medium transition"
                :class="
                    activeTab === tab.id
                        ? 'bg-gradient-to-r from-white/15 to-white/[0.05] text-white shadow-lg shadow-black/20'
                        : 'text-white/50 hover:bg-white/5 hover:text-white/80'
                "
                @click="activeTab = tab.id"
            >
                {{ tab.label }}
            </button>
        </div>

        <template v-if="activeTab === 'create'">
            <GlassCard title="Buat Virtual Server Baru">
                <div class="mb-5 flex flex-wrap items-center gap-2 text-xs">
                    <span
                        class="rounded-full px-3 py-1.5"
                        :class="createStep === 1 ? 'bg-indigo-400/20 text-white' : 'bg-white/5 text-white/45'"
                        >1 · Jenis &amp; Domain</span
                    >
                    <span class="text-white/25">→</span>
                    <span
                        class="rounded-full px-3 py-1.5"
                        :class="createStep === 2 ? 'bg-indigo-400/20 text-white' : 'bg-white/5 text-white/45'"
                        >2 · Fitur</span
                    >
                    <span class="text-white/25">→</span>
                    <span
                        class="rounded-full px-3 py-1.5"
                        :class="createStep === 3 ? 'bg-indigo-400/20 text-white' : 'bg-white/5 text-white/45'"
                        >3 · Tinjau &amp; Buat</span
                    >
                </div>

                <template v-if="createStep === 1">
                    <div class="grid gap-2 sm:grid-cols-2 xl:grid-cols-4">
                        <button
                            v-for="(meta, kind) in KIND_INFO"
                            :key="kind"
                            type="button"
                            class="rounded-2xl border p-4 text-left transition"
                            :class="
                                createKind === kind
                                    ? 'border-indigo-400/40 bg-indigo-400/10'
                                    : 'border-white/10 bg-white/[0.03] hover:border-white/25'
                            "
                            @click="createKind = kind as CreateKind"
                        >
                            <span class="block text-sm font-medium text-white/85">{{ meta.label }}</span>
                            <span class="mt-1 block text-[11px] leading-relaxed text-white/40">{{ meta.hint }}</span>
                        </button>
                    </div>

                    <div class="mt-5 grid gap-3 sm:grid-cols-2">
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">
                                {{
                                    createKind === 'alias'
                                        ? 'Domain alias baru'
                                        : createKind === 'subdomain'
                                          ? 'Nama subdomain penuh'
                                          : 'Nama domain'
                                }}
                            </span>
                            <input
                                v-model="createDomain"
                                type="text"
                                spellcheck="false"
                                placeholder="app.contoh.com"
                                class="glass-input font-mono text-xs"
                            />
                        </label>

                        <template v-if="createKind === 'top'">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Username administrator</span
                                >
                                <input
                                    v-model="createUser"
                                    type="text"
                                    spellcheck="false"
                                    placeholder="appuser"
                                    class="glass-input font-mono text-xs"
                                />
                            </label>
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Password</span
                                >
                                <div class="flex gap-2">
                                    <input
                                        v-model="createPassword"
                                        type="text"
                                        spellcheck="false"
                                        class="glass-input font-mono text-xs"
                                    />
                                    <button
                                        type="button"
                                        class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="createPassword = generatePassword()"
                                    >
                                        Generate
                                    </button>
                                </div>
                            </label>
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Deskripsi (opsional)</span
                                >
                                <input
                                    v-model="createDesc"
                                    type="text"
                                    spellcheck="false"
                                    class="glass-input text-xs"
                                />
                            </label>
                        </template>

                        <template v-if="createKind === 'subserver' || createKind === 'subdomain'">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Server induk</span
                                >
                                <SearchableSelect
                                    :model-value="createParent"
                                    :options="domainOptions"
                                    placeholder="Pilih server induk…"
                                    @update:model-value="createParent = $event"
                                />
                            </label>
                            <p
                                v-if="createKind === 'subdomain'"
                                class="text-xs leading-relaxed text-white/40 sm:self-end"
                            >
                                Nama domain harus di bawah server induk, mis.
                                <span class="font-mono">blog.contoh.com</span> untuk induk
                                <span class="font-mono">contoh.com</span>.
                            </p>
                        </template>

                        <template v-if="createKind === 'alias'">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Server target</span
                                >
                                <SearchableSelect
                                    :model-value="createTarget"
                                    :options="domainOptions"
                                    placeholder="Pilih server target…"
                                    @update:model-value="createTarget = $event"
                                />
                            </label>
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Jenis alias</span
                                >
                                <select v-model="createAliasMode" class="glass-input text-xs">
                                    <option value="alias">Alias biasa</option>
                                    <option value="mail">Alias dengan mail</option>
                                    <option value="dns">Alias dengan DNS sendiri</option>
                                </select>
                            </label>
                        </template>
                    </div>

                    <div class="mt-5 flex justify-end">
                        <button
                            type="button"
                            :disabled="!step1Valid"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                            @click="createStep = 2"
                        >
                            Lanjut: Fitur →
                        </button>
                    </div>
                </template>

                <template v-else-if="createStep === 2">
                    <template v-if="createKind !== 'alias'">
                        <p class="mb-3 text-xs text-white/40">
                            Fitur yang diaktifkan untuk server baru (default plan Virtualmin):
                        </p>
                        <div class="flex flex-wrap gap-2">
                            <label
                                v-for="feature in featureChoices"
                                :key="feature.code"
                                class="flex cursor-pointer items-center gap-2 rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2 text-xs text-white/70 transition hover:border-white/20"
                            >
                                <input
                                    type="checkbox"
                                    class="glass-check"
                                    :checked="createFeatures.includes(feature.code)"
                                    @change="toggleFeature(feature.code, ($event.target as HTMLInputElement).checked)"
                                />
                                {{ feature.description }}
                                <span class="font-mono text-white/35">({{ feature.code }})</span>
                            </label>
                        </div>
                        <div class="mt-4 max-w-sm">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">
                                Web server
                            </span>
                            <select
                                v-model="createWebserver"
                                :disabled="noWebserverInstalled"
                                class="glass-input text-xs"
                            >
                                <option
                                    v-for="ws in props.webservers ?? []"
                                    :key="ws.id"
                                    :value="ws.id"
                                    :disabled="!ws.installed"
                                >
                                    {{ ws.label }} —
                                    {{
                                        ws.active
                                            ? 'aktif'
                                            : ws.installed
                                              ? 'terpasang (tidak aktif)'
                                              : 'belum terpasang'
                                    }}
                                </option>
                            </select>
                            <p class="mt-1.5 text-xs text-white/40">
                                Default terdeteksi dari web server yang sedang aktif<span v-if="props.activeWebserver">
                                    ({{ props.activeWebserver }})</span
                                >. Konfigurasi ditulis ke server pilihan; server yang tidak aktif tidak dinyalakan
                                otomatis.
                            </p>
                            <p v-if="noWebserverInstalled" class="mt-1.5 text-xs text-rose-300">
                                Tidak ada web server terpasang (Nginx/Caddy/Apache) di server ini.
                            </p>
                        </div>
                        <label class="mt-4 block max-w-sm">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">
                                IP privat (opsional, kosong = shared)
                            </span>
                            <input
                                v-model="createIp"
                                type="text"
                                spellcheck="false"
                                placeholder="kosongkan untuk IP shared"
                                class="glass-input font-mono text-xs"
                            />
                        </label>
                    </template>
                    <p v-else class="text-xs leading-relaxed text-white/40">
                        Alias server tidak memiliki fitur/home sendiri — ia hanya menambah nama domain untuk server
                        target
                        <span class="font-mono text-white/70">{{ createTarget }}</span>.
                    </p>
                    <div class="mt-5 flex justify-between">
                        <button
                            type="button"
                            class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="createStep = 1"
                        >
                            ← Kembali
                        </button>
                        <button
                            type="button"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="createStep = 3"
                        >
                            Lanjut: Tinjau →
                        </button>
                    </div>
                </template>

                <template v-else>
                    <dl class="space-y-2.5 text-sm">
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Jenis</dt>
                            <dd class="text-white/85">{{ KIND_INFO[createKind].label }}</dd>
                        </div>
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Domain</dt>
                            <dd class="font-mono text-white/85">{{ createDomain }}</dd>
                        </div>
                        <div v-if="createKind === 'top'" class="flex justify-between gap-4">
                            <dt class="text-white/45">Username</dt>
                            <dd class="font-mono text-white/85">{{ createUser }}</dd>
                        </div>
                        <div
                            v-if="createKind === 'subserver' || createKind === 'subdomain'"
                            class="flex justify-between gap-4"
                        >
                            <dt class="text-white/45">Induk</dt>
                            <dd class="font-mono text-white/85">{{ createParent }}</dd>
                        </div>
                        <div v-if="createKind === 'alias'" class="flex justify-between gap-4">
                            <dt class="text-white/45">Target</dt>
                            <dd class="font-mono text-white/85">{{ createTarget }} ({{ createAliasMode }})</dd>
                        </div>
                        <div v-if="createKind !== 'alias'" class="flex justify-between gap-4">
                            <dt class="text-white/45">Fitur</dt>
                            <dd class="max-w-md text-right font-mono text-xs text-white/70">
                                {{ createFeatures.join(', ') || '—' }}
                            </dd>
                        </div>
                        <div v-if="createKind !== 'alias'" class="flex justify-between gap-4">
                            <dt class="text-white/45">Web server</dt>
                            <dd class="text-right text-xs text-white/70">
                                {{ webserverLabel }}
                                <span v-if="props.activeWebserver === createWebserver" class="text-emerald-300">
                                    (aktif terdeteksi)
                                </span>
                            </dd>
                        </div>
                        <div v-if="createIp.trim()" class="flex justify-between gap-4">
                            <dt class="text-white/45">IP privat</dt>
                            <dd class="font-mono text-white/85">{{ createIp.trim() }}</dd>
                        </div>
                    </dl>
                    <p class="mt-4 text-xs leading-relaxed text-white/40">
                        Pembuatan berjalan di background dengan log langsung. DNS publik untuk domain baru perlu
                        diarahkan ke IP server ini di registrar/provider DNS kamu.
                    </p>
                    <div class="mt-5 flex justify-between">
                        <button
                            type="button"
                            class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="createStep = 2"
                        >
                            ← Kembali
                        </button>
                        <button
                            type="button"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="
                                askConfirm(
                                    'Buat virtual server?',
                                    `Domain ${createDomain.trim()} akan dibuat sekarang.`,
                                    submitCreate,
                                )
                            "
                        >
                            Buat sekarang
                        </button>
                    </div>
                </template>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'manage'">
            <GlassCard v-if="!info" title="Kelola Virtual Server">
                <p class="py-3 text-center text-xs text-white/35">
                    Pilih virtual server di atas untuk mengelola detailnya, atau buat baru di tab Buat Baru.
                </p>
            </GlassCard>
            <template v-else>
                <GlassCard title="Informasi Virtual Server">
                    <dl class="grid grid-cols-1 gap-x-8 gap-y-2.5 sm:grid-cols-2">
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">Domain</dt>
                            <dd class="font-mono text-xs text-white/85">{{ info.domain }}</dd>
                        </div>
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">Tipe</dt>
                            <dd class="text-right text-xs text-white/75">{{ info.server_type }}</dd>
                        </div>
                        <div
                            v-if="info.webserver"
                            class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2"
                        >
                            <dt class="text-xs text-white/45">Web server</dt>
                            <dd class="text-right font-mono text-xs text-white/75">{{ info.webserver }}</dd>
                        </div>
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">Username</dt>
                            <dd class="font-mono text-xs text-white/85">{{ info.username }}</dd>
                        </div>
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">IP address</dt>
                            <dd class="font-mono text-xs text-white/75">{{ info.ip_address }}</dd>
                        </div>
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">Home directory</dt>
                            <dd class="font-mono text-xs text-white/75">{{ info.home }}</dd>
                        </div>
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">HTML directory</dt>
                            <dd class="font-mono text-xs text-white/75">{{ info.html_dir }}</dd>
                        </div>
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">Dibuat</dt>
                            <dd class="text-right text-xs text-white/70">{{ info.created_on }}</dd>
                        </div>
                        <div class="flex items-baseline justify-between gap-4 border-b border-white/5 pb-2">
                            <dt class="text-xs text-white/45">Status</dt>
                            <dd class="text-xs" :class="info.disabled ? 'text-rose-300' : 'text-emerald-300'">
                                {{ info.disabled ? 'Nonaktif' : 'Aktif' }}
                            </dd>
                        </div>
                    </dl>
                    <div class="mt-4 flex flex-wrap gap-1.5">
                        <span
                            v-for="feature in info.features"
                            :key="feature"
                            class="rounded-full border border-white/10 bg-white/5 px-2 py-0.5 font-mono text-[10px] text-white/55"
                            >{{ feature }}</span
                        >
                    </div>
                    <div class="mt-5 flex flex-wrap gap-2 border-t border-white/10 pt-4">
                        <Link
                            :href="`/files?path=${encodeURIComponent(info.html_dir)}`"
                            class="rounded-xl border border-indigo-400/25 bg-indigo-400/10 px-4 py-2.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                        >
                            File Manager (public_html)
                        </Link>
                        <Link
                            :href="`/files?path=${encodeURIComponent(info.home)}`"
                            class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        >
                            File Manager (home)
                        </Link>
                        <button
                            v-if="!info.disabled"
                            type="button"
                            class="rounded-xl border border-amber-400/25 bg-amber-400/10 px-4 py-2.5 text-xs font-medium text-amber-200 transition hover:bg-amber-400/20"
                            @click="
                                askConfirm(
                                    'Nonaktifkan virtual server?',
                                    `${info.domain} dan websitenya akan nonaktif sementara sampai diaktifkan lagi.`,
                                    () => submitServerAction('disable'),
                                )
                            "
                        >
                            Nonaktifkan…
                        </button>
                        <button
                            v-else
                            type="button"
                            class="rounded-xl border border-emerald-400/25 bg-emerald-400/10 px-4 py-2.5 text-xs font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                            @click="
                                askConfirm(
                                    'Aktifkan virtual server?',
                                    `${info.domain} akan diaktifkan kembali beserta fiturnya.`,
                                    () => submitServerAction('enable'),
                                )
                            "
                        >
                            Aktifkan…
                        </button>
                    </div>
                </GlassCard>

                <div class="grid items-start gap-4 xl:grid-cols-2">
                    <GlassCard title="Change Domain Name">
                        <div class="flex flex-wrap items-end gap-2">
                            <label class="block min-w-48 flex-1">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Nama domain baru</span
                                >
                                <input
                                    v-model="newDomainName"
                                    type="text"
                                    spellcheck="false"
                                    placeholder="baru.contoh.com"
                                    class="glass-input font-mono text-xs"
                                />
                            </label>
                            <button
                                type="button"
                                :disabled="!newDomainName.trim() || newDomainName.trim().toLowerCase() === selected"
                                class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                                @click="
                                    askConfirm(
                                        'Ganti nama domain?',
                                        `${selected} akan diganti menjadi ${newDomainName.trim().toLowerCase()}. Username dan home directory tetap.`,
                                        submitRename,
                                    )
                                "
                            >
                                Ganti nama…
                            </button>
                        </div>
                        <p v-if="errors.new_domain || errors.domain" class="mt-2 text-xs text-rose-300">
                            {{ errors.new_domain || errors.domain }}
                        </p>
                    </GlassCard>

                    <GlassCard title="Change IP Address">
                        <div class="flex flex-wrap items-end gap-2">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Mode</span>
                                <select v-model="ipMode" class="glass-input w-40 font-mono text-xs">
                                    <option value="default">IP shared default</option>
                                    <option value="private">IP privat spesifik</option>
                                </select>
                            </label>
                            <label v-if="ipMode === 'private'" class="block min-w-40 flex-1">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Alamat IP</span
                                >
                                <input
                                    v-model="newIp"
                                    type="text"
                                    spellcheck="false"
                                    placeholder="103.245.39.240"
                                    class="glass-input font-mono text-xs"
                                />
                            </label>
                            <button
                                type="button"
                                :disabled="ipMode === 'private' && !newIp.trim()"
                                class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                                @click="
                                    askConfirm(
                                        'Ubah alamat IP?',
                                        ipMode === 'default'
                                            ? `${selected} kembali ke IP shared default server.`
                                            : `${selected} akan memakai IP privat ${newIp.trim()}.`,
                                        submitSetIp,
                                    )
                                "
                            >
                                Terapkan IP…
                            </button>
                        </div>
                        <p class="mt-2 text-xs text-white/35">
                            Saat ini: <span class="font-mono text-white/60">{{ info.ip_address }}</span>. IP privat
                            harus sudah terpasang di antarmuka server.
                        </p>
                    </GlassCard>

                    <GlassCard title="Clone Virtual Server">
                        <div class="grid gap-3 sm:grid-cols-2">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Domain baru</span
                                >
                                <input
                                    v-model="cloneNewDomain"
                                    type="text"
                                    spellcheck="false"
                                    class="glass-input font-mono text-xs"
                                />
                            </label>
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Username baru</span
                                >
                                <input
                                    v-model="cloneNewUser"
                                    type="text"
                                    spellcheck="false"
                                    class="glass-input font-mono text-xs"
                                />
                            </label>
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Password user baru</span
                                >
                                <div class="flex gap-2">
                                    <input
                                        v-model="clonePassword"
                                        type="text"
                                        spellcheck="false"
                                        class="glass-input font-mono text-xs"
                                    />
                                    <button
                                        type="button"
                                        class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-2.5 py-2 text-xs text-white/70 transition hover:border-white/20 hover:text-white"
                                        @click="clonePassword = generatePassword()"
                                    >
                                        Generate
                                    </button>
                                </div>
                            </label>
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >IP privat (opsional)</span
                                >
                                <input
                                    v-model="cloneIp"
                                    type="text"
                                    spellcheck="false"
                                    class="glass-input font-mono text-xs"
                                />
                            </label>
                        </div>
                        <button
                            type="button"
                            :disabled="!cloneNewDomain.trim() || !cloneNewUser.trim()"
                            class="mt-4 rounded-xl border border-indigo-400/25 bg-indigo-400/10 px-4 py-2.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20 disabled:opacity-60"
                            @click="
                                askConfirm(
                                    'Clone virtual server?',
                                    `Seluruh website, DNS, mailbox, dan database ${selected} akan diduplikasi menjadi ${cloneNewDomain.trim().toLowerCase()}.`,
                                    submitClone,
                                )
                            "
                        >
                            Clone sekarang…
                        </button>
                    </GlassCard>
                </div>
            </template>
        </template>

        <template v-if="activeTab === 'ssl'">
            <GlassCard v-if="!info" title="SSL Virtual Server">
                <p class="py-3 text-center text-xs text-white/35">
                    Pilih virtual server di atas untuk mengelola sertifikat SSL-nya, atau buat baru di tab Buat Baru.
                </p>
            </GlassCard>
            <template v-else>
                <GlassCard title="Setup SSL Certificate">
                    <h3 class="mb-2 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                        Sertifikat Saat Ini
                    </h3>
                    <dl v-if="sslInfo" class="space-y-2 text-xs">
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Common name</dt>
                            <dd class="font-mono text-white/85">{{ sslInfo.cn || '—' }}</dd>
                        </div>
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Issuer</dt>
                            <dd class="text-right text-white/70">
                                {{ sslInfo.issuer_cn }}<span v-if="sslInfo.issuer_o"> ({{ sslInfo.issuer_o }})</span>
                            </dd>
                        </div>
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Kedaluarsa</dt>
                            <dd class="text-white/70">{{ sslInfo.not_after || '—' }}</dd>
                        </div>
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Tipe</dt>
                            <dd class="text-white/70">
                                {{ [sslInfo.cert_type, sslInfo.key_type].filter(Boolean).join(' · ') || '—' }}
                            </dd>
                        </div>
                        <div v-if="sslInfo.alt_names.length" class="flex flex-wrap gap-1.5 pt-1">
                            <span
                                v-for="name in sslInfo.alt_names"
                                :key="name"
                                class="rounded-full border border-white/10 bg-white/5 px-2 py-0.5 font-mono text-[10px] text-white/60"
                                >{{ name }}</span
                            >
                        </div>
                        <p class="break-all pt-1 font-mono text-[10px] text-white/30">
                            cert: {{ sslInfo.cert_file }}<br />key: {{ sslInfo.key_file }}
                        </p>
                    </dl>
                    <div v-else class="space-y-2 text-xs">
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Kedaluarsa sertifikat</dt>
                            <dd class="text-white/70">{{ info.ssl_expiry || '—' }}</dd>
                        </div>
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Hostname kandidat SSL</dt>
                            <dd class="max-w-md text-right font-mono text-white/70">
                                {{ info.ssl_candidates || '—' }}
                            </dd>
                        </div>
                    </div>

                    <h3 class="mb-2 mt-6 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                        Install Certificate
                    </h3>
                    <div class="space-y-3">
                        <div>
                            <label class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Sumber sertifikat</label
                            >
                            <select v-model="certSource" class="glass-input w-56 text-xs">
                                <option value="paste">Paste teks sertifikat</option>
                                <option value="upload">File unggahan</option>
                                <option value="path">File di server</option>
                            </select>
                            <textarea
                                v-if="certSource === 'paste'"
                                v-model="certText"
                                rows="4"
                                spellcheck="false"
                                placeholder="-----BEGIN CERTIFICATE-----"
                                class="glass-editor mt-2 resize-y font-mono text-[11px]"
                            />
                            <input
                                v-else-if="certSource === 'upload'"
                                type="file"
                                class="mt-2 block w-full text-xs text-white/60 file:mr-3 file:rounded-lg file:border-0 file:bg-white/10 file:px-3 file:py-2 file:text-xs file:text-white/80"
                                @change="onCertFileChange"
                            />
                            <input
                                v-else
                                v-model="certPath"
                                type="text"
                                spellcheck="false"
                                placeholder="/home/user/ssl/cert.pem"
                                class="glass-input mt-2 font-mono text-xs"
                            />
                        </div>
                        <div>
                            <label class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Sumber kunci privat</label
                            >
                            <select v-model="keySource" class="glass-input w-56 text-xs">
                                <option value="paste">Paste teks kunci</option>
                                <option value="upload">File unggahan</option>
                                <option value="path">File di server</option>
                                <option value="existing">Gunakan kunci cocok CSR (existing key)</option>
                            </select>
                            <p v-if="keySource === 'existing'" class="mt-2 text-xs leading-relaxed text-white/40">
                                Kunci privat yang digenerate bersama CSR virtual server ini dipakai lagi (install-cert
                                --use-newkey). Pilih sumber sertifikat signed-nya di atas.
                            </p>
                            <textarea
                                v-if="keySource === 'paste'"
                                v-model="keyText"
                                rows="4"
                                spellcheck="false"
                                placeholder="-----BEGIN PRIVATE KEY-----"
                                class="glass-editor mt-2 resize-y font-mono text-[11px]"
                            />
                            <input
                                v-else-if="keySource === 'upload'"
                                type="file"
                                class="mt-2 block w-full text-xs text-white/60 file:mr-3 file:rounded-lg file:border-0 file:bg-white/10 file:px-3 file:py-2 file:text-xs file:text-white/80"
                                @change="onKeyFileChange"
                            />
                            <input
                                v-else-if="keySource === 'path'"
                                v-model="keyPath"
                                type="text"
                                spellcheck="false"
                                placeholder="/home/user/ssl/key.pem"
                                class="glass-input mt-2 font-mono text-xs"
                            />
                        </div>
                        <div>
                            <label class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Rantai CA (opsional)</label
                            >
                            <select v-model="chainSource" class="glass-input w-56 text-xs">
                                <option value="paste">Paste teks rantai</option>
                                <option value="upload">File unggahan</option>
                                <option value="path">File di server</option>
                            </select>
                            <textarea
                                v-if="chainSource === 'paste'"
                                v-model="chainText"
                                rows="3"
                                spellcheck="false"
                                class="glass-editor mt-2 resize-y font-mono text-[11px]"
                            />
                            <input
                                v-else-if="chainSource === 'upload'"
                                type="file"
                                class="mt-2 block w-full text-xs text-white/60 file:mr-3 file:rounded-lg file:border-0 file:bg-white/10 file:px-3 file:py-2 file:text-xs file:text-white/80"
                                @change="onChainFileChange"
                            />
                            <input
                                v-else
                                v-model="chainPath"
                                type="text"
                                spellcheck="false"
                                class="glass-input mt-2 font-mono text-xs"
                            />
                        </div>
                        <button
                            type="button"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="
                                askConfirm(
                                    'Pasang sertifikat SSL?',
                                    `Sertifikat+kunci ini menggantikan sertifikat ${selected} dan memuat ulang web server.`,
                                    submitCertSmart,
                                )
                            "
                        >
                            Install Certificate…
                        </button>
                    </div>

                    <h3 class="mb-2 mt-6 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                        Generate Sertifikat / CSR
                    </h3>
                    <div class="grid gap-3 sm:grid-cols-2">
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Jenis</span>
                            <select v-model="genMode" class="glass-input text-xs">
                                <option value="self">Self-signed certificate</option>
                                <option value="csr">Certificate Signing Request (CSR)</option>
                            </select>
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Common Name (CN)</span
                            >
                            <input
                                v-model="genCn"
                                type="text"
                                :placeholder="selected"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Organization (O)</span
                            >
                            <input v-model="genOrg" type="text" spellcheck="false" class="glass-input text-xs" />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Unit (OU)</span>
                            <input v-model="genUnit" type="text" spellcheck="false" class="glass-input text-xs" />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Country (C, 2 huruf)</span
                            >
                            <input
                                v-model="genCountry"
                                type="text"
                                maxlength="2"
                                placeholder="ID"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >State (ST)</span
                            >
                            <input v-model="genState" type="text" spellcheck="false" class="glass-input text-xs" />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Locality (L)</span
                            >
                            <input v-model="genLocality" type="text" spellcheck="false" class="glass-input text-xs" />
                        </label>
                        <label class="block">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Email</span>
                            <input
                                v-model="genEmail"
                                type="email"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                        </label>
                    </div>
                    <div class="mt-3 flex flex-wrap items-center gap-4">
                        <label class="flex cursor-pointer items-center gap-2 text-xs text-white/65">
                            <input v-model="genSha2" type="checkbox" class="glass-check" /> SHA2
                        </label>
                        <label class="flex cursor-pointer items-center gap-2 text-xs text-white/65">
                            <input v-model="genEc" type="checkbox" class="glass-check" /> Sertifikat EC
                        </label>
                        <button
                            type="button"
                            class="rounded-xl border border-amber-400/25 bg-amber-400/10 px-4 py-2.5 text-xs font-medium text-amber-200 transition hover:bg-amber-400/20"
                            @click="
                                askConfirm(
                                    genMode === 'csr' ? 'Generate CSR?' : 'Generate sertifikat self-signed?',
                                    genMode === 'csr'
                                        ? `CSR dan kunci baru dibuat untuk ${selected}; file CSR ada di direktori home domain untuk dikirim ke CA.`
                                        : 'Sertifikat self-signed baru menggantikan yang lama. Browser akan menampilkan peringatan.',
                                    submitGenerateCert,
                                )
                            "
                        >
                            Generate…
                        </button>
                    </div>

                    <h3 class="mb-2 mt-6 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                        Lets Encrypt
                    </h3>
                    <label class="flex cursor-pointer items-center gap-2 text-xs text-white/65">
                        <input v-model="leCheckFirst" type="checkbox" class="glass-check" />
                        Periksa konektivitas &amp; DNS dulu sebelum meminta (check-first)
                    </label>
                    <div class="mt-3 flex flex-wrap gap-2">
                        <button
                            type="button"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="
                                askConfirm(
                                    'Minta sertifikat Lets Encrypt?',
                                    `Sertifikat Lets Encrypt untuk ${selected} diminta dan dipasang di background. Domain harus sudah mengarah ke server ini.`,
                                    submitLetsEncrypt,
                                )
                            "
                        >
                            Request Lets Encrypt…
                        </button>
                        <button
                            type="button"
                            class="rounded-xl border border-rose-400/25 bg-rose-400/10 px-4 py-2.5 text-xs font-medium text-rose-300 transition hover:bg-rose-400/20"
                            @click="
                                askConfirm(
                                    'Hapus sertifikat SSL?',
                                    `Sertifikat dan kunci ${selected} dihapus permanen. Website SSL tidak akan tersedia sampai sertifikat baru dipasang.`,
                                    () =>
                                        router.post(
                                            '/virtualservers/remove-cert',
                                            { domain: selected },
                                            { preserveScroll: true },
                                        ),
                                )
                            "
                        >
                            Hapus sertifikat…
                        </button>
                    </div>
                </GlassCard>
            </template>
        </template>

        <template v-if="activeTab === 'terminal'">
            <GlassCard v-if="!info" title="Terminal Virtual Server">
                <p class="py-3 text-center text-xs text-white/35">
                    Pilih virtual server di atas untuk membuka terminalnya, atau buat baru di tab Buat Baru.
                </p>
            </GlassCard>
            <GlassCard v-else title="Terminal Virtual Server">
                <p v-if="!terminalData" class="py-3 text-center text-xs text-white/35">
                    Memuat info akun terminal {{ info.username }}…
                </p>
                <div v-else-if="!terminalData.account_exists" class="py-3 text-center text-xs leading-relaxed">
                    <p class="text-amber-200/90">
                        Akun terminal untuk virtual server ini belum dibuat (user sistem
                        <span class="font-mono">{{ terminalData.username || info.username }}</span> tidak ditemukan).
                    </p>
                    <p class="mt-1 text-white/45">
                        Akun terminal adalah user sistem milik virtual server ini, yang dibuat bersamaan saat virtual
                        server dibuat.
                    </p>
                </div>
                <TerminalConsole
                    v-else
                    :key="selected"
                    :username="terminalData.username"
                    :hostname="terminalData.hostname"
                    :initial-cwd="terminalData.home"
                    endpoint="/virtualservers/terminal/run"
                    complete-endpoint="/virtualservers/terminal/complete"
                    :extra-params="{ domain: selected }"
                    :intro-lines="[
                        `Terminal sebagai ${terminalData.username} di ${terminalData.home} — perintah hanya berjalan di dalam home akun ini.`,
                        'Semua perintah tercatat di audit log. Program interaktif (vim, top, htop) tidak didukung;',
                        'gunakan perintah sekali-jalan. Ketik clear untuk membersihkan layar, cd untuk pindah direktori.',
                    ]"
                />
            </GlassCard>
        </template>

        <template v-if="activeTab === 'delete'">
            <GlassCard v-if="!info" title="Hapus Virtual Server">
                <p class="py-3 text-center text-xs text-white/35">
                    Pilih virtual server di atas untuk menghapusnya, atau buat baru di tab Buat Baru.
                </p>
            </GlassCard>
            <template v-else>
                <GlassCard title="Delete Virtual Server">
                    <p class="text-xs leading-relaxed text-amber-200/80">
                        Menghapus virtual server beserta sub-server dan alias di bawahnya, termasuk home directory,
                        website, mailbox, dan database (sesuai perilaku Virtualmin). Ketik nama domain untuk konfirmasi.
                    </p>
                    <div class="mt-3 flex flex-wrap items-end gap-2">
                        <label class="block min-w-52 flex-1">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >Ketik {{ selected }} untuk konfirmasi</span
                            >
                            <input
                                v-model="deleteConfirmText"
                                type="text"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                        </label>
                        <button
                            type="button"
                            :disabled="deleteConfirmText.trim().toLowerCase() !== selected"
                            class="rounded-xl bg-rose-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110 disabled:opacity-60"
                            @click="submitDelete"
                        >
                            Hapus virtual server…
                        </button>
                    </div>
                </GlassCard>
            </template>
        </template>

        <template v-if="activeTab === 'migrate'">
            <GlassCard v-if="!info" title="Migrasi ke RustMin">
                <p class="py-3 text-center text-xs text-white/35">
                    Pilih virtual server legacy di atas untuk melihat rencana migrasinya, atau buat baru di tab Buat
                    Baru.
                </p>
            </GlassCard>
            <GlassCard v-else-if="info.native" title="Migrasi ke RustMin">
                <p class="text-xs leading-relaxed text-white/50">
                    Domain <span class="font-mono text-white/80">{{ selected }}</span> sudah merupakan virtual server
                    native RustMin — tidak ada yang perlu dimigrasi.
                </p>
            </GlassCard>
            <GlassCard v-else title="Migrasi ke RustMin">
                <p class="text-xs leading-relaxed text-white/50">
                    Domain ini masih dikelola Virtualmin (legacy). Migrasi akan mendaftarkannya sebagai virtual server
                    native RustMin tanpa membuat ulang user, konten, database, mailbox, atau zone DNS yang sudah ada.
                    Konfigurasi web server ditulis ulang ke web server pilihan (backup konfigurasi lama disimpan
                    otomatis) dan sertifikat disalin ke
                    <span class="font-mono text-white/70">/etc/ssl/rustmin/</span>.
                </p>
                <div class="mt-3 flex flex-wrap items-end gap-2">
                    <label class="block min-w-52 flex-1">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">
                            Web server tujuan
                        </span>
                        <select v-model="migrateWebserver" class="glass-input text-xs">
                            <option
                                v-for="ws in props.webservers ?? []"
                                :key="ws.id"
                                :value="ws.id"
                                :disabled="!ws.installed"
                            >
                                {{ ws.label }} —
                                {{ ws.active ? 'aktif' : ws.installed ? 'terpasang (tidak aktif)' : 'belum terpasang' }}
                            </option>
                        </select>
                    </label>
                    <button
                        type="button"
                        class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="submitMigrate(true)"
                    >
                        Dry-run (pratinjau)
                    </button>
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="
                            askConfirm(
                                'Migrasi virtual server?',
                                `Domain ${selected} akan didaftarkan sebagai virtual server native RustMin dan konfigurasi web servernya ditulis ulang ke ${migrateWebserver} (backup lama disimpan). User, konten, database, mailbox, dan DNS yang ada tidak diubah.`,
                                () => submitMigrate(false),
                            )
                        "
                    >
                        Migrasi sekarang…
                    </button>
                </div>
                <p class="mt-2 text-xs text-white/40">
                    Default = web server aktif terdeteksi<span v-if="props.activeWebserver">
                        ({{ props.activeWebserver }})</span
                    >. Dry-run tidak menulis apa pun — hanya menampilkan rencana dan live log-nya.
                </p>
            </GlassCard>
        </template>
        <template v-if="activeTab === 'apps'">
            <GlassCard title="Web Apps Terpasang">
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[640px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Aplikasi</th>
                                <th class="px-2 py-2 font-medium">Versi</th>
                                <th class="px-2 py-2 font-medium">Path</th>
                                <th class="px-2 py-2 font-medium">Detail</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr
                                v-for="(script, index) in scripts"
                                :key="index"
                                class="transition hover:bg-white/[0.03]"
                            >
                                <td class="px-2 py-2.5 text-white/80">{{ script.name || script.script_type }}</td>
                                <td class="px-2 py-2.5 text-white/55">{{ script.version || '—' }}</td>
                                <td class="px-2 py-2.5 text-white/60">{{ script.path || '—' }}</td>
                                <td class="max-w-72 truncate px-2 py-2.5 text-white/35" :title="script.raw">
                                    {{ script.raw }}
                                </td>
                            </tr>
                            <tr v-if="scripts.length === 0">
                                <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada web app terpasang pada server ini.
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>

                <form
                    class="mt-5 grid gap-3 border-t border-white/10 pt-4 sm:grid-cols-2"
                    @submit.prevent="
                        askConfirm(
                            'Install web app?',
                            `Aplikasi ${appType} akan diinstall ke ${selected} pada path ${appPath.trim() || '/'}.`,
                            submitScript,
                        )
                    "
                >
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Web app</span>
                        <SearchableSelect
                            :model-value="appType"
                            :options="availableOptions"
                            placeholder="Cari aplikasi…"
                            @update:model-value="appType = $event"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Path instalasi</span
                        >
                        <input
                            v-model="appPath"
                            type="text"
                            placeholder="/"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Tipe database</span>
                        <select v-model="appDbType" class="glass-input text-xs">
                            <option value="mysql">MySQL/MariaDB</option>
                            <option value="postgres">PostgreSQL</option>
                        </select>
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Nama database (opsional)</span
                        >
                        <input
                            v-model="appDbName"
                            type="text"
                            spellcheck="false"
                            placeholder="kosongkan bila tidak perlu"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label
                        v-if="appDbName.trim()"
                        class="flex cursor-pointer items-center gap-2 text-xs text-white/65 sm:col-span-2"
                    >
                        <input v-model="appNewDb" type="checkbox" class="glass-check" />
                        Buat database baru dengan nama itu bila belum ada
                    </label>
                    <div class="sm:col-span-2">
                        <button
                            type="submit"
                            :disabled="!appType || !selected"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        >
                            Install web app…
                        </button>
                    </div>
                </form>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'dns'">
            <GlassCard title="DNS Options">
                <div class="flex flex-wrap gap-2">
                    <span
                        class="rounded-full px-3 py-1.5 text-[11px]"
                        :class="
                            dnsEnabled
                                ? 'border border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                : 'border border-white/10 bg-white/5 text-white/45'
                        "
                    >
                        DNS {{ dnsEnabled ? 'aktif' : 'tidak aktif' }}
                    </span>
                    <button
                        type="button"
                        class="rounded-full border px-3 py-1.5 text-[11px] transition"
                        :class="
                            hasSpf
                                ? 'border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                : 'border-white/10 bg-white/5 text-white/55 hover:border-white/25'
                        "
                        @click="
                            askConfirm(
                                hasSpf ? 'Matikan SPF?' : 'Aktifkan SPF?',
                                `Record SPF untuk ${selected} akan ${hasSpf ? 'dihapus' : 'dibuat'} sesuai template DNS Virtualmin.`,
                                () => submitDnsOption('spf', !hasSpf),
                            )
                        "
                    >
                        SPF {{ hasSpf ? 'aktif — klik matikan' : 'nonaktif — klik aktifkan' }}
                    </button>
                    <button
                        type="button"
                        class="rounded-full border px-3 py-1.5 text-[11px] transition"
                        :class="
                            hasDmarc
                                ? 'border-emerald-400/25 bg-emerald-400/10 text-emerald-300'
                                : 'border-white/10 bg-white/5 text-white/55 hover:border-white/25'
                        "
                        @click="
                            askConfirm(
                                hasDmarc ? 'Matikan DMARC?' : 'Aktifkan DMARC?',
                                `Record DMARC (_dmarc) untuk ${selected} akan ${hasDmarc ? 'dihapus' : 'dibuat (kebijakan none sesuai template)'}.`,
                                () => submitDnsOption('dmarc', !hasDmarc),
                            )
                        "
                    >
                        DMARC {{ hasDmarc ? 'aktif — klik matikan' : 'nonaktif — klik aktifkan' }}
                    </button>
                </div>
            </GlassCard>

            <GlassCard title="DNS Records">
                <template #actions>
                    <span class="text-xs text-white/30">{{ dnsRecords.length }} record</span>
                </template>
                <div class="overflow-x-auto">
                    <table class="w-full min-w-[720px] text-left text-xs">
                        <thead>
                            <tr class="border-b border-white/10 text-white/35">
                                <th class="px-2 py-2 font-medium">Nama</th>
                                <th class="px-2 py-2 font-medium">Tipe</th>
                                <th class="px-2 py-2 font-medium">Nilai</th>
                                <th class="px-2 py-2 text-right font-medium">Aksi</th>
                            </tr>
                        </thead>
                        <tbody class="divide-y divide-white/5 font-mono">
                            <tr
                                v-for="(record, index) in dnsRecords"
                                :key="index"
                                class="transition hover:bg-white/[0.03]"
                            >
                                <td class="max-w-64 truncate px-2 py-2.5 text-white/75" :title="record.name">
                                    {{ record.name }}
                                </td>
                                <td class="px-2 py-2.5 text-cyan-200">{{ record.record_type }}</td>
                                <td class="max-w-80 truncate px-2 py-2.5 text-white/60" :title="record.value">
                                    {{ record.value }}
                                </td>
                                <td class="px-2 py-2.5 text-right">
                                    <button
                                        v-if="record.record_type !== 'SOA'"
                                        type="button"
                                        class="rounded-md border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                        @click="dnsDeleteTarget = record"
                                    >
                                        Hapus
                                    </button>
                                    <span v-else class="text-[11px] text-white/30">sistem</span>
                                </td>
                            </tr>
                            <tr v-if="dnsRecords.length === 0">
                                <td colspan="4" class="px-2 py-6 text-center text-white/30">
                                    Tidak ada record DNS (fitur DNS mungkin nonaktif).
                                </td>
                            </tr>
                        </tbody>
                    </table>
                </div>

                <form
                    class="mt-5 grid gap-3 border-t border-white/10 pt-4 sm:grid-cols-4"
                    @submit.prevent="
                        askConfirm(
                            'Tambah record DNS?',
                            `${newRecordName.trim()} ${newRecordType} → ${newRecordValue.trim()} pada ${selected}.`,
                            submitDnsAdd,
                        )
                    "
                >
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nama</span>
                        <input
                            v-model="newRecordName"
                            type="text"
                            placeholder="@ atau www"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Tipe</span>
                        <select v-model="newRecordType" class="glass-input font-mono text-xs">
                            <option>A</option>
                            <option>AAAA</option>
                            <option>CNAME</option>
                            <option>MX</option>
                            <option>TXT</option>
                            <option>NS</option>
                            <option>PTR</option>
                            <option>SRV</option>
                            <option>CAA</option>
                        </select>
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Nilai</span>
                        <input
                            v-model="newRecordValue"
                            type="text"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">TTL (detik)</span>
                        <input
                            v-model="newRecordTtl"
                            type="text"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <div class="sm:col-span-4">
                        <button
                            type="submit"
                            :disabled="!newRecordName.trim() || !newRecordValue.trim()"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                        >
                            Tambah record…
                        </button>
                    </div>
                </form>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'web'">
            <GlassCard title="Configure Nginx Website">
                <template #actions>
                    <span class="font-mono text-[11px] text-white/30">{{ nginxPath }}</span>
                </template>
                <textarea v-model="nginxText" rows="18" spellcheck="false" class="glass-editor resize-y" />
                <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
                    <p class="text-xs text-white/35">
                        Tersimpan melalui Server Modules: divalidasi `nginx -t` dengan rollback, lalu nginx dimuat
                        ulang.
                    </p>
                    <button
                        type="button"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="
                            askConfirm(
                                'Simpan konfigurasi nginx?',
                                `${nginxPath} akan ditulis, diuji nginx -t, dan nginx dimuat ulang.`,
                                submitNginx,
                            )
                        "
                    >
                        Simpan konfigurasi…
                    </button>
                </div>
            </GlassCard>

            <div class="grid items-start gap-4 xl:grid-cols-2">
                <GlassCard title="Configure SSL Website">
                    <p class="text-xs leading-relaxed text-white/45">
                        Sertifikat untuk <span class="font-mono text-white/75">{{ selected }}</span> kedaluwarsa:
                        <span class="text-white/75">{{ sslInfo?.not_after || info?.ssl_expiry || '—' }}</span>
                    </p>
                    <p class="mt-1 font-mono text-[11px] text-white/35">
                        Hostname kandidat: {{ info?.ssl_candidates || '—' }}
                    </p>
                    <div class="mt-4 flex flex-wrap gap-2">
                        <button
                            type="button"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                            @click="
                                askConfirm(
                                    'Minta sertifikat Lets Encrypt?',
                                    `Sertifikat Lets Encrypt untuk ${selected} diminta dan dipasang di background.`,
                                    submitLetsEncrypt,
                                )
                            "
                        >
                            Request Lets Encrypt…
                        </button>
                        <button
                            type="button"
                            class="rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                            @click="activeTab = 'manage'"
                        >
                            Pasang sertifikat manual di Kelola →
                        </button>
                    </div>
                </GlassCard>

                <GlassCard title="Edit Proxy Website">
                    <p class="text-xs leading-relaxed text-white/40">
                        Proxy seluruh website (semua request diteruskan) atau proxy per-direktori di bawahnya.
                    </p>
                    <form
                        class="mt-3 flex flex-wrap items-end gap-2"
                        @submit.prevent="
                            askConfirm(
                                'Terapkan proxy website?',
                                wholeProxyUrl.trim()
                                    ? `Semua request ke ${selected} akan diproxy ke ${wholeProxyUrl.trim()}.`
                                    : 'Proxy dimatikan; website lokal kembali melayani.',
                                submitWholeProxy,
                            )
                        "
                    >
                        <label class="block min-w-52 flex-1">
                            <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                >URL proxy keseluruhan (kosong = matikan)</span
                            >
                            <input
                                v-model="wholeProxyUrl"
                                type="text"
                                placeholder="http://127.0.0.1:8080/"
                                spellcheck="false"
                                class="glass-input font-mono text-xs"
                            />
                        </label>
                        <button
                            type="submit"
                            class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        >
                            Terapkan…
                        </button>
                    </form>

                    <h3 class="mb-2 mt-5 text-[11px] font-semibold uppercase tracking-[0.18em] text-white/50">
                        Proxy per-direktori
                    </h3>
                    <div class="space-y-1.5 font-mono text-xs">
                        <div
                            v-for="proxy in proxies"
                            :key="proxy.path"
                            class="flex items-center justify-between gap-3 rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2"
                        >
                            <span class="min-w-0 truncate text-white/70"
                                >{{ proxy.path }} → {{ proxy.url }}
                                <span class="text-white/30">{{ proxy.raw }}</span></span
                            >
                            <button
                                type="button"
                                class="shrink-0 rounded-md border border-rose-400/25 bg-rose-400/10 px-2 py-1 text-[10px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                @click="dirProxyDeleteTarget = proxy"
                            >
                                Hapus
                            </button>
                        </div>
                        <p v-if="proxies.length === 0" class="py-2 text-center text-white/30">
                            Tidak ada proxy direktori.
                        </p>
                    </div>
                    <form
                        class="mt-3 flex flex-wrap items-end gap-2"
                        @submit.prevent="
                            askConfirm(
                                'Tambah proxy direktori?',
                                `${dirProxyPath.trim()} diproxy ke ${dirProxyUrl.trim()}.`,
                                submitDirProxy,
                            )
                        "
                    >
                        <input
                            v-model="dirProxyPath"
                            type="text"
                            placeholder="/api"
                            spellcheck="false"
                            class="glass-input w-36 font-mono text-xs"
                        />
                        <input
                            v-model="dirProxyUrl"
                            type="text"
                            placeholder="http://127.0.0.1:3000/"
                            spellcheck="false"
                            class="glass-input min-w-48 flex-1 font-mono text-xs"
                        />
                        <button
                            type="submit"
                            :disabled="!dirProxyPath.trim() || !dirProxyUrl.trim()"
                            class="rounded-lg border border-indigo-400/25 bg-indigo-400/10 px-3 py-2 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20 disabled:opacity-60"
                        >
                            Tambah proxy…
                        </button>
                    </form>
                </GlassCard>
            </div>

            <div class="grid items-start gap-4 xl:grid-cols-2">
                <GlassCard title="PHP Options">
                    <div class="space-y-3">
                        <div
                            v-for="directive in watchedPhpIni"
                            :key="directive"
                            class="flex flex-wrap items-end justify-between gap-3 rounded-2xl border border-white/[0.07] bg-white/[0.03] p-3.5"
                        >
                            <label class="min-w-44 flex-1">
                                <span class="block font-mono text-xs text-white/80">{{ directive }}</span>
                                <input
                                    v-model="phpIniValues[directive]"
                                    type="text"
                                    spellcheck="false"
                                    class="glass-input mt-1.5 font-mono text-xs"
                                />
                            </label>
                            <button
                                type="button"
                                class="shrink-0 rounded-lg border border-white/10 bg-white/5 px-3 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                                @click="
                                    askConfirm(
                                        'Terapkan PHP option?',
                                        `${directive} = ${phpIniValues[directive] || '(dihapus)'} untuk ${selected}.`,
                                        () => submitPhpIni(directive),
                                    )
                                "
                            >
                                Terapkan
                            </button>
                        </div>
                    </div>
                    <p v-if="errors.directive" class="mt-2 text-xs text-rose-300">{{ errors.directive }}</p>
                    <p class="mt-3 text-xs text-white/35">
                        Nilai kosong menghapus direktif. Nilai saat ini dari `list-php-ini` Virtualmin.
                    </p>
                </GlassCard>

                <GlassCard title="PHP-FPM Configuration">
                    <div class="space-y-4">
                        <div class="flex flex-wrap items-end gap-2">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Versi PHP</span
                                >
                                <select v-model="phpVersionPick" class="glass-input w-32 font-mono text-xs">
                                    <option v-for="version in phpVersions" :key="version" :value="version">
                                        {{ version }}
                                    </option>
                                </select>
                            </label>
                            <button
                                type="button"
                                :disabled="!phpVersionPick || phpVersionPick === info?.php_version"
                                class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-3 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                                @click="
                                    askConfirm(
                                        'Ganti versi PHP?',
                                        `PHP ${selected} menjadi versi ${phpVersionPick}.`,
                                        submitPhpVersion,
                                    )
                                "
                            >
                                Terapkan versi…
                            </button>
                            <span class="pb-2 text-[11px] text-white/35">aktif: {{ info?.php_version || '—' }}</span>
                        </div>
                        <div class="flex flex-wrap items-end gap-2">
                            <label class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Mode eksekusi</span
                                >
                                <select v-model="phpModePick" class="glass-input w-36 font-mono text-xs">
                                    <option value="fpm">FPM</option>
                                    <option value="fcgid">Fcgid</option>
                                    <option value="cgi">CGI</option>
                                    <option value="mod_php">mod_php</option>
                                    <option value="none">none</option>
                                </select>
                            </label>
                            <label v-if="phpModePick === 'fpm'" class="block">
                                <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                                    >Mode FPM pool</span
                                >
                                <select v-model="fpmModePick" class="glass-input w-32 font-mono text-xs">
                                    <option>dynamic</option>
                                    <option>static</option>
                                    <option>ondemand</option>
                                </select>
                            </label>
                            <button
                                type="button"
                                class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-3 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                                @click="
                                    askConfirm(
                                        'Ganti mode PHP?',
                                        `Mode eksekusi PHP ${selected} menjadi ${phpModePick}${phpModePick === 'fpm' ? ` (${fpmModePick})` : ''}.`,
                                        submitPhpMode,
                                    )
                                "
                            >
                                Terapkan mode…
                            </button>
                        </div>
                        <div class="flex flex-wrap items-center gap-2 border-t border-white/10 pt-3">
                            <span class="text-xs text-white/50">PHP error logging:</span>
                            <span class="font-mono text-[11px] text-white/45">{{
                                info?.php_error_log || 'nonaktif'
                            }}</span>
                            <button
                                type="button"
                                class="rounded-lg border border-emerald-400/25 bg-emerald-400/10 px-2.5 py-1.5 text-[11px] font-medium text-emerald-300 transition hover:bg-emerald-400/20"
                                @click="
                                    askConfirm(
                                        'Aktifkan PHP error logging?',
                                        'Log error PHP disimpan ke logs/php.log pada virtual server ini.',
                                        () =>
                                            router.post(
                                                '/virtualservers/php-log',
                                                { domain: selected, enabled: true },
                                                { preserveScroll: true },
                                            ),
                                    )
                                "
                            >
                                Aktifkan
                            </button>
                            <button
                                type="button"
                                class="rounded-lg border border-rose-400/25 bg-rose-400/10 px-2.5 py-1 text-[11px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                                @click="
                                    askConfirm(
                                        'Matikan PHP error logging?',
                                        'Pengaturan log error PHP untuk virtual server ini dihapus.',
                                        () =>
                                            router.post(
                                                '/virtualservers/php-log',
                                                { domain: selected, enabled: false },
                                                { preserveScroll: true },
                                            ),
                                    )
                                "
                            >
                                Matikan
                            </button>
                        </div>
                    </div>
                </GlassCard>
            </div>

            <GlassCard title="Website Redirects">
                <div class="space-y-1.5 font-mono text-xs">
                    <div
                        v-for="redirect in redirects"
                        :key="redirect.path"
                        class="flex items-center justify-between gap-3 rounded-lg border border-white/[0.06] bg-white/[0.02] px-3 py-2"
                    >
                        <span class="min-w-0 truncate text-white/70"
                            >{{ redirect.path }} → {{ redirect.dest || redirect.raw }}</span
                        >
                        <button
                            type="button"
                            class="shrink-0 rounded-md border border-rose-400/25 bg-rose-400/10 px-2 py-1 text-[10px] font-medium text-rose-300 transition hover:bg-rose-400/20"
                            @click="redirectDeleteTarget = redirect"
                        >
                            Hapus
                        </button>
                    </div>
                    <p v-if="redirects.length === 0" class="py-3 text-center text-white/30">
                        Tidak ada redirect terkonfigurasi.
                    </p>
                </div>
                <form
                    class="mt-4 flex flex-wrap items-end gap-2 border-t border-white/10 pt-4"
                    @submit.prevent="
                        askConfirm(
                            'Tambah redirect?',
                            `${newRedirectPath.trim()} → ${newRedirectDest.trim()} pada ${selected}.`,
                            submitRedirect,
                        )
                    "
                >
                    <label class="block">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40">Path sumber</span>
                        <input
                            v-model="newRedirectPath"
                            type="text"
                            placeholder="/old-page"
                            spellcheck="false"
                            class="glass-input w-40 font-mono text-xs"
                        />
                    </label>
                    <label class="block min-w-48 flex-1">
                        <span class="mb-1 block text-[11px] uppercase tracking-wider text-white/40"
                            >Tujuan (URL atau path)</span
                        >
                        <input
                            v-model="newRedirectDest"
                            type="text"
                            placeholder="https://contoh.com/baru"
                            spellcheck="false"
                            class="glass-input font-mono text-xs"
                        />
                    </label>
                    <label class="flex cursor-pointer items-center gap-2 pb-2.5 text-xs text-white/60">
                        <input v-model="newRedirectExact" type="checkbox" class="glass-check" />
                        Tepat (exact)
                    </label>
                    <button
                        type="submit"
                        :disabled="!newRedirectPath.trim() || !newRedirectDest.trim()"
                        class="rounded-xl bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-3 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110 disabled:opacity-60"
                    >
                        Tambah redirect…
                    </button>
                </form>
                <p v-if="errors.path" class="mt-2 text-xs text-rose-300">{{ errors.path }}</p>
            </GlassCard>
        </template>

        <template v-if="activeTab === 'logs'">
            <div class="grid items-start gap-4 xl:grid-cols-2">
                <GlassCard title="AWStats Report">
                    <p class="text-xs leading-relaxed text-white/45">
                        Laporan statistik pengunjung per virtual server dari modul AWStats panel.
                    </p>
                    <div class="mt-3 flex flex-wrap gap-2">
                        <Link
                            href="/awstats"
                            class="rounded-xl border border-indigo-400/25 bg-indigo-400/10 px-4 py-2.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                        >
                            Buka AWStats
                        </Link>
                        <a
                            v-if="selected"
                            :href="`/awstats/report/${encodeURIComponent(selected)}`"
                            target="_blank"
                            class="rounded-xl border border-white/10 bg-white/5 px-4 py-2.5 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        >
                            Laporan {{ selected }}
                        </a>
                    </div>
                </GlassCard>

                <GlassCard title="Disk Usage">
                    <template #actions>
                        <button
                            type="button"
                            class="rounded-lg border border-indigo-400/25 bg-indigo-400/10 px-3 py-1.5 text-xs font-medium text-indigo-200 transition hover:bg-indigo-400/20"
                            @click="
                                askConfirm(
                                    'Hitung ulang disk usage?',
                                    `Pemindaian direktori home ${info?.username ?? ''} berjalan di background dan dapat memakan waktu beberapa menit untuk situs besar.`,
                                    submitDiskCalc,
                                )
                            "
                        >
                            Hitung ulang…
                        </button>
                    </template>
                    <dl class="space-y-2.5 text-sm">
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Home directory</dt>
                            <dd class="font-mono text-white/85">{{ formatBytes(diskUsage?.home_bytes) }}</dd>
                        </div>
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">public_html</dt>
                            <dd class="font-mono text-white/85">{{ formatBytes(diskUsage?.public_html_bytes) }}</dd>
                        </div>
                        <div class="flex justify-between gap-4">
                            <dt class="text-white/45">Terakhir dihitung</dt>
                            <dd class="text-white/60">
                                {{
                                    diskUsage?.updated
                                        ? new Date(diskUsage.updated * 1000).toLocaleString('id-ID')
                                        : 'belum pernah'
                                }}
                            </dd>
                        </div>
                    </dl>
                    <p class="mt-3 text-xs text-white/35">
                        Hasil disimpan sebagai cache; halaman ini tidak memindai disk secara langsung demi kecepatan.
                    </p>
                </GlassCard>
            </div>

            <GlassCard title="Log Viewer">
                <div class="flex flex-wrap gap-1.5">
                    <button
                        v-for="kind in LOG_KINDS"
                        :key="kind.id"
                        type="button"
                        class="rounded-lg border px-3 py-2 text-xs transition"
                        :class="
                            logKind === kind.id
                                ? 'border-indigo-400/40 bg-indigo-400/15 text-white'
                                : 'border-white/10 bg-white/5 text-white/60 hover:border-white/20 hover:text-white'
                        "
                        @click="loadLog(kind.id)"
                    >
                        {{ kind.label }}
                    </button>
                </div>
                <p v-if="logLoading" class="mt-3 text-xs text-white/40">Memuat log…</p>
                <pre
                    v-else
                    class="glass-editor mt-3 max-h-[28rem] overflow-y-auto whitespace-pre-wrap font-mono text-[11px] leading-relaxed"
                    >{{ logText || 'Pilih jenis log di atas untuk melihat isinya (maks 300 baris terakhir).' }}</pre>
                <p class="mt-2 font-mono text-[11px] text-white/35">
                    {{
                        logKind === 'access'
                            ? info?.access_log
                            : logKind === 'error'
                              ? info?.error_log
                              : logKind === 'php'
                                ? info?.php_error_log
                                : 'Jurnal aksi panel (server-panel) untuk domain ini'
                    }}
                </p>
            </GlassCard>
        </template>

        <GlassCard v-if="showLog" id="vs-live-log" :title="`Log: ${logTitle}`">
            <template #actions>
                <span
                    class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-semibold"
                    :class="logOutcomeClass"
                >
                    {{ logOutcomeLabel }}
                </span>
                <button type="button" class="text-xs text-white/40 transition hover:text-white" @click="closeLog">
                    Tutup
                </button>
            </template>
            <pre
                ref="logPre"
                class="glass-editor max-h-96 overflow-y-auto whitespace-pre-wrap text-[11px] leading-relaxed"
                >{{ logLines.join('\n') || 'Menunggu output…' }}</pre>
        </GlassCard>

        <div
            v-if="dnsDeleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="dnsDeleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus record DNS?</h2>
                <p class="mt-2 break-all font-mono text-xs text-white/70">
                    {{ dnsDeleteTarget.name }} {{ dnsDeleteTarget.record_type }} {{ dnsDeleteTarget.value }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="dnsDeleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDnsRemove"
                    >
                        Hapus record
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="dirProxyDeleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="dirProxyDeleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus proxy direktori?</h2>
                <p class="mt-2 break-all font-mono text-xs text-white/70">
                    {{ dirProxyDeleteTarget.path }} → {{ dirProxyDeleteTarget.url }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="dirProxyDeleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitDirProxyDelete"
                    >
                        Hapus proxy
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="redirectDeleteTarget"
            class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="redirectDeleteTarget = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">Hapus redirect?</h2>
                <p class="mt-2 break-all font-mono text-xs text-white/70">
                    {{ redirectDeleteTarget.path }} → {{ redirectDeleteTarget.dest }}
                </p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="redirectDeleteTarget = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-rose-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-rose-500/25 transition hover:brightness-110"
                        @click="submitRedirectDelete"
                    >
                        Hapus redirect
                    </button>
                </div>
            </section>
        </div>

        <div
            v-if="confirmState"
            class="fixed inset-0 z-[70] flex items-center justify-center bg-black/60 px-4 backdrop-blur-sm"
            @click.self="confirmState = null"
        >
            <section class="glass-card w-full max-w-md p-6">
                <h2 class="text-lg font-semibold">{{ confirmState.title }}</h2>
                <p class="mt-2 text-sm leading-relaxed text-white/55">{{ confirmState.message }}</p>
                <div class="mt-5 flex justify-end gap-2">
                    <button
                        type="button"
                        class="rounded-lg border border-white/10 bg-white/5 px-4 py-2 text-xs font-medium text-white/70 transition hover:border-white/20 hover:text-white"
                        @click="confirmState = null"
                    >
                        Batal
                    </button>
                    <button
                        type="button"
                        class="rounded-lg bg-gradient-to-r from-indigo-500 via-violet-500 to-fuchsia-500 px-4 py-2 text-xs font-semibold text-white shadow-lg shadow-indigo-500/25 transition hover:brightness-110"
                        @click="confirmRun"
                    >
                        Ya, lanjutkan
                    </button>
                </div>
            </section>
        </div>
    </AppLayout>
</template>
