let usageChart = null;
let expandedChart = null;
let tokenDistributionChart = null;
let latencyByModelChart = null;
let currentPage = 1;
let totalPages = 1;

// AWS CloudWatch Date Picker State
let dateRangeMode = 'relative'; // 'absolute' or 'relative'
let flPickrInstance = null;
let currentFilters = {
    start: null, 
    end: null
};

async function fetchMetrics(serviceName = '', page = 1) {
    try {
        const isMainOnly = document.getElementById('mainOnlyToggle').checked;

        let url = `/api/metrics?page=${page}`;
        if (serviceName) {
            url += `&service_name=${encodeURIComponent(serviceName)}`;
        }
        if (isMainOnly) {
            url += `&is_main_only=true`;
        }
        if (currentFilters.start) {
            url += `&start_time=${encodeURIComponent(currentFilters.start.toISOString())}`;
        }
        if (currentFilters.end) {
            url += `&end_time=${encodeURIComponent(currentFilters.end.toISOString())}`;
        }

        const response = await fetch(url);
        if (!response.ok) {
            throw new Error('Network response was not ok');
        }

        const data = await response.json();
        currentPage = data.current_page || 1;
        totalPages = data.total_pages || 1;
        updateDashboard(data);
    } catch (error) {
        console.error('Error fetching metrics:', error);
    }
}

function updateDashboard(data) {
    // Update top-level stats
    document.getElementById('totalRequests').textContent = (data.total_requests || 0).toLocaleString();
    document.getElementById('totalTokens').textContent = (data.total_tokens || 0).toLocaleString();
    document.getElementById('avgLatency').textContent = (data.avg_latency_ms || 0).toFixed(2);
    
    const costEl = document.getElementById('totalCost');
    if (costEl) costEl.textContent = `$${(data.total_cost || 0).toFixed(2)}`;

    // Update charts with actual trace timelines
    const tableBody = document.querySelector('#tracesTable tbody');
    tableBody.innerHTML = '';
    
    const services = new Set();

    data.recent_traces.forEach(trace => {
        services.add(trace.service_name);

        const tr = document.createElement('tr');
        tr.addEventListener('click', () => showTraceDetails(trace));
        
        if (trace.is_main_interaction) {
            tr.classList.add('main-interaction');
        }
        
        const tsTd = document.createElement('td');
        const date = new Date(trace.created_timestamp);
        tsTd.textContent = date.toLocaleString();
        
        const serviceTd = document.createElement('td');
        serviceTd.textContent = trace.service_name;

        const modelTd = document.createElement('td');
        modelTd.textContent = trace.model_name;

        const providerTd = document.createElement('td');
        providerTd.textContent = trace.provider;

        const pTokensTd = document.createElement('td');
        const pTokens = trace.prompt_tokens || 0;
        pTokensTd.textContent = pTokens;

        const cTokensTd = document.createElement('td');
        const cTokens = trace.completion_tokens || 0;
        cTokensTd.textContent = cTokens;

        const tTokensTd = document.createElement('td');
        const tTokens = pTokens + cTokens;
        tTokensTd.textContent = tTokens;

        const latencyTd = document.createElement('td');
        latencyTd.textContent = trace.latency_ms ? trace.latency_ms.toFixed(2) : '-';

        const contentTd = document.createElement('td');
        if (trace.prompt_text) {
            contentTd.textContent = trace.prompt_text.length > 50 ? trace.prompt_text.substring(0, 50) + '...' : trace.prompt_text;
            contentTd.title = `Response: ${trace.response_text || 'No response'}`;
            contentTd.style.cursor = 'help';
            contentTd.classList.add('prompt-cell');
        } else {
            contentTd.textContent = '-';
        }

        tr.appendChild(tsTd);
        tr.appendChild(serviceTd);
        tr.appendChild(modelTd);
        tr.appendChild(providerTd);
        tr.appendChild(pTokensTd);
        tr.appendChild(cTokensTd);
        tr.appendChild(tTokensTd);
        tr.appendChild(contentTd);
        tr.appendChild(latencyTd);

        tableBody.appendChild(tr);
    });

    populateServiceFilter(services);
    updatePaginationUI();
    try {
        updateChart(data.recent_traces);
        const modal = document.getElementById('chartModal');
        if (modal && modal.style.display === 'flex') {
            fetchModalMetrics();
        }
    } catch (e) {
        console.warn('Could not update chart:', e);
    }
}

function updatePaginationUI() {
    const pageNumbers = document.getElementById('pageNumbers');
    pageNumbers.innerHTML = '';

    const delta = 2;
    const left = currentPage - delta;
    const right = currentPage + delta + 1;
    const range = [];
    const rangeWithDots = [];
    let l;

    for (let i = 1; i <= totalPages; i++) {
        if (i == 1 || i == totalPages || (i >= left && i < right)) {
            range.push(i);
        }
    }

    for (let i of range) {
        if (l) {
            if (i - l === 2) {
                rangeWithDots.push(l + 1);
            } else if (i - l !== 1) {
                rangeWithDots.push('...');
            }
        }
        rangeWithDots.push(i);
        l = i;
    }

    rangeWithDots.forEach(p => {
        if (p === '...') {
            const span = document.createElement('span');
            span.textContent = '...';
            span.style.padding = '4px 8px';
            pageNumbers.appendChild(span);
        } else {
            const btn = document.createElement('button');
            btn.textContent = p;
            btn.classList.add('page-btn');
            if (p === currentPage) btn.classList.add('active');
            btn.addEventListener('click', () => {
                const service = document.getElementById('serviceFilter').value;
                fetchMetrics(service, p);
            });
            pageNumbers.appendChild(btn);
        }
    });

    document.getElementById('prevPage').disabled = currentPage <= 1;
    document.getElementById('nextPage').disabled = currentPage >= totalPages;
}

function populateServiceFilter(services) {
    const filter = document.getElementById('serviceFilter');
    const modalFilter = document.getElementById('modalServiceFilter');
    const customDropdown = document.getElementById('customServiceDropdown');
    const currentValue = filter.value;
    
    // Maintain "All Services" and add others if not present
    const existingOptions = Array.from(filter.options).map(o => o.value);
    services.forEach(s => {
        if (!existingOptions.includes(s)) {
            const option = document.createElement('option');
            option.value = s;
            option.textContent = s;
            filter.appendChild(option);
            
            if (modalFilter) {
                const optClone = option.cloneNode(true);
                modalFilter.appendChild(optClone);
            }

            if (customDropdown) {
                const optDiv = document.createElement('div');
                optDiv.className = 'svc-option';
                optDiv.dataset.value = s;
                optDiv.textContent = s;
                customDropdown.appendChild(optDiv);
            }
        }
    });

    // Re-bind custom click listeners dynamically
    if (customDropdown) {
        document.querySelectorAll('.svc-option').forEach(opt => {
            opt.onclick = function() {
                document.querySelectorAll('.svc-option').forEach(o => o.classList.remove('active'));
                this.classList.add('active');
                document.getElementById('customServiceLabel').textContent = this.textContent;
                document.getElementById('serviceFilter').value = this.dataset.value;
                document.getElementById('customServiceDropdown').classList.add('hidden');
                
                // Trigger refresh immediately
                fetchMetrics(this.dataset.value, 1);
            };
        });
    }
}

function updateChart(traces) {
    if (typeof Chart === 'undefined') {
        throw new Error('Chart.js library not loaded');
    }
    const ctx = document.getElementById('usageChart').getContext('2d');
    const reversed = [...traces].reverse();

    const labels = reversed.map(t => new Date(t.created_timestamp).toLocaleTimeString());
    const dataPoints = reversed.map(t => (t.prompt_tokens + t.completion_tokens) || 0);

    if (usageChart) {
        usageChart.data.labels = labels;
        usageChart.data.datasets[0].data = dataPoints;
        usageChart.update();
    } else {
        usageChart = new Chart(ctx, {
            type: 'line',
            data: {
                labels: labels,
                datasets: [{
                    label: 'Total Tokens',
                    data: dataPoints,
                    borderColor: '#0969da',
                    backgroundColor: 'rgba(9, 105, 218, 0.1)',
                    borderWidth: 2,
                    fill: true,
                    tension: 0.3,
                    pointRadius: 2
                }]
            },
            options: {
                responsive: true,
                maintainAspectRatio: false,
                scales: {
                    y: { beginAtZero: true }
                },
                plugins: {
                    legend: { display: false }
                }
            }
        });
    }

    // Aggregate data for Multi-Model charts
    const modelTotals = {};
    const modelLatencies = {};
    const modelCounts = {};

    traces.forEach(t => {
        const m = t.model_name || 'unknown';
        if (!modelTotals[m]) {
            modelTotals[m] = 0;
            modelLatencies[m] = 0;
            modelCounts[m] = 0;
        }
        modelTotals[m] += (t.prompt_tokens + t.completion_tokens) || 0;
        if (t.latency_ms > 0) {
            modelLatencies[m] += t.latency_ms;
            modelCounts[m] += 1;
        }
    });

    const modelLabels = Object.keys(modelTotals);
    const tokenData = modelLabels.map(m => modelTotals[m]);
    const latencyData = modelLabels.map(m => modelCounts[m] > 0 ? (modelLatencies[m] / modelCounts[m]) : 0);

    const pieColors = ['#14b8a6', '#0ea5e9', '#f97316', '#10b981', '#8b5cf6', '#ec4899'];

    const ctxDoughnut = document.getElementById('tokenDistributionChart');
    if (ctxDoughnut) {
        const sumTokens = tokenData.reduce((a, b) => a + b, 0);

        const doughnutCenterText = {
            id: 'doughnutCenterText',
            beforeDraw: (chart) => {
                const { width, height, ctx } = chart;
                ctx.restore();
                
                ctx.font = "500 14px Inter, sans-serif";
                ctx.textBaseline = "middle";
                ctx.fillStyle = "#8ba3cb";
                const labelText = "Total Tokens";
                const textX = Math.round((width - ctx.measureText(labelText).width) / 2);
                const textY = height / 2 - 15;
                ctx.fillText(labelText, textX, textY);

                ctx.font = "bold 32px Inter, sans-serif";
                ctx.fillStyle = "#5393ff";
                const valText = sumTokens.toLocaleString();
                const valX = Math.round((width - ctx.measureText(valText).width) / 2);
                const valY = height / 2 + 15;
                ctx.fillText(valText, valX, valY);
                
                ctx.save();
            }
        };

        if (tokenDistributionChart) {
            tokenDistributionChart.data.labels = modelLabels;
            tokenDistributionChart.data.datasets[0].data = tokenData;
            tokenDistributionChart.update();
        } else {
            ctxDoughnut.style.filter = "drop-shadow(0px 10px 14px rgba(0, 0, 0, 0.12))";

            tokenDistributionChart = new Chart(ctxDoughnut.getContext('2d'), {
                type: 'doughnut',
                data: {
                    labels: modelLabels,
                    datasets: [{
                        data: tokenData,
                        backgroundColor: pieColors,
                        borderWidth: 6,
                        borderColor: '#ffffff',
                        borderRadius: 15,
                        hoverOffset: 4
                    }]
                },
                options: {
                    responsive: true,
                    maintainAspectRatio: false,
                    cutout: '75%',
                    plugins: { legend: { display: false } }
                },
                plugins: [doughnutCenterText]
            });
        }
    }

    const ctxBar = document.getElementById('latencyByModelChart');
    if (ctxBar) {
        const barContext = ctxBar.getContext('2d');
        const gradientBar = barContext.createLinearGradient(0, 0, 0, 300);
        gradientBar.addColorStop(0, '#ff4f8b');
        gradientBar.addColorStop(1, '#ffc371');

        if (latencyByModelChart) {
            latencyByModelChart.data.labels = modelLabels;
            latencyByModelChart.data.datasets[0].data = latencyData;
            latencyByModelChart.update();
        } else {
            ctxBar.style.filter = "drop-shadow(0px 8px 12px rgba(255, 79, 139, 0.35))";
            
            latencyByModelChart = new Chart(barContext, {
                type: 'bar',
                data: {
                    labels: modelLabels,
                    datasets: [{
                        label: 'Avg Latency (ms)',
                        data: latencyData,
                        backgroundColor: gradientBar,
                        borderRadius: 20,
                        borderSkipped: false,
                        barThickness: 10
                    }]
                },
                options: {
                    responsive: true,
                    maintainAspectRatio: false,
                    scales: { 
                        x: { 
                            grid: { display: false, drawBorder: false } 
                        },
                        y: { 
                            beginAtZero: true, 
                            border: { display: false },
                            grid: { color: '#f3f4f6', drawBorder: false }
                        }
                    },
                    plugins: { legend: { display: false } }
                }
            });
        }
    }
}

document.addEventListener('DOMContentLoaded', () => {
    console.log('DOM Content Loaded');

    // Initialize AWS CloudWatch Date Picker Math constraints
    const drBtn = document.getElementById('dateRangeBtn');
    const popover = document.getElementById('datePickerDropdown');
    const tabs = document.querySelectorAll('.aws-tab');
    const tabContents = document.querySelectorAll('.aws-tab-content');

    const svcBtn = document.getElementById('customServiceBtn');
    const svcDropdown = document.getElementById('customServiceDropdown');
    
    if (svcBtn && svcDropdown) {
        svcBtn.addEventListener('click', (e) => {
            svcDropdown.classList.toggle('hidden');
            e.stopPropagation();
        });
        document.addEventListener('click', (e) => {
            if (!svcDropdown.contains(e.target) && !svcBtn.contains(e.target)) {
                svcDropdown.classList.add('hidden');
            }
        });
    }

    function initFlatpickr() {
        if (!flPickrInstance && document.getElementById('flatpickrContainer')) {
            flPickrInstance = flatpickr("#flatpickrContainer", {
                mode: "range",
                inline: true,
                showMonths: 2,
                onChange: function(selectedDates, dateStr, instance) {
                    if (selectedDates.length > 0) {
                        document.getElementById('absStartDate').value = instance.formatDate(selectedDates[0], "Y/m/d");
                    }
                    if (selectedDates.length > 1) {
                        document.getElementById('absEndDate').value = instance.formatDate(selectedDates[1], "Y/m/d");
                    }
                }
            });
        }
    }

    if (drBtn && popover) {
        drBtn.addEventListener('click', (e) => {
            popover.classList.toggle('hidden');
            e.stopPropagation();
            
            if (!popover.classList.contains('hidden') && dateRangeMode === 'absolute') {
                initFlatpickr();
                if (flPickrInstance) flPickrInstance.redraw();
            }
        });

        document.addEventListener('click', (e) => {
            if (!popover.contains(e.target) && !drBtn.contains(e.target)) {
                popover.classList.add('hidden');
            }
        });

        document.getElementById('dpCancel').addEventListener('click', () => popover.classList.add('hidden'));

        // Define time syncing logic
        let selectedRelVal = 1;
        let selectedRelUnit = 'hours';

        function updateTimeInputsForRelative() {
            if (dateRangeMode !== 'relative') return;
            const msMap = { 'minutes': 60000, 'hours': 3600000, 'days': 86400000, 'weeks': 604800000, 'months': 2592000000 };
            const now = new Date();
            const start = new Date(now.getTime() - (selectedRelVal * msMap[selectedRelUnit]));
            
            const pad = (n) => n.toString().padStart(2, '0');
            const formatDate = (d) => `${d.getFullYear()}/${pad(d.getMonth()+1)}/${pad(d.getDate())}`;
            const formatTime = (d) => `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
            
            document.getElementById('absEndDate').value = formatDate(now);
            document.getElementById('absEndTime').value = formatTime(now);
            document.getElementById('absStartDate').value = formatDate(start);
            document.getElementById('absStartTime').value = formatTime(start);
        }

        tabs.forEach(tab => {
            tab.addEventListener('click', () => {
                tabs.forEach(t => t.classList.remove('active'));
                tab.classList.add('active');
                dateRangeMode = tab.dataset.tab;
                
                tabContents.forEach(c => c.classList.add('hidden'));
                if (dateRangeMode === 'absolute') {
                    document.getElementById('tabAbsolute').classList.remove('hidden');
                    initFlatpickr();
                    if (flPickrInstance) {
                        flPickrInstance.redraw();
                    }
                } else {
                    document.getElementById('tabRelative').classList.remove('hidden');
                    updateTimeInputsForRelative();
                }
            });
        });

        const relBtns = document.querySelectorAll('.rel-btn');
        relBtns.forEach(btn => {
            btn.addEventListener('click', () => {
                relBtns.forEach(b => b.classList.remove('active'));
                btn.classList.add('active');
                selectedRelVal = parseInt(btn.dataset.val, 10);
                selectedRelUnit = btn.dataset.unit;
                updateTimeInputsForRelative();
            });
        });
        
        // Set default active relative state
        const defaultBtn = document.querySelector('.rel-btn[data-unit="hours"][data-val="1"]');
        if (defaultBtn) {
            defaultBtn.classList.add('active');
            updateTimeInputsForRelative();
        }

        document.getElementById('dpApply').addEventListener('click', () => {
            // Always read the final bounds from the text inputs regardless of Tab
            const sDate = document.getElementById('absStartDate').value;
            const sTime = document.getElementById('absStartTime').value || "00:00:00";
            const eDate = document.getElementById('absEndDate').value;
            const eTime = document.getElementById('absEndTime').value || "23:59:59";
            
            if (!sDate || !eDate) {
                alert("Please select a complete start and end date block.");
                return;
            }
            
            currentFilters.start = new Date(`${sDate.replace(/\//g, '-')}T${sTime}`);
            currentFilters.end = new Date(`${eDate.replace(/\//g, '-')}T${eTime}`);
            
            let labelText = `${sDate} to ${eDate}`;
            if (dateRangeMode === 'relative') {
                labelText = `Last ${selectedRelVal} ${selectedRelUnit}`;
            }
            
            document.getElementById('datePickerLabel').textContent = labelText;
            popover.classList.add('hidden');
            
            const service = document.getElementById('serviceFilter').value;
            fetchMetrics(service, 1);
        });
    }
    
    const sidebarToggle = document.getElementById('sidebarToggle');
    const sidebar = document.querySelector('.sidebar');
    
    if (sidebarToggle && sidebar) {
        sidebarToggle.addEventListener('click', () => {
            console.log('Sidebar toggle clicked');
            sidebar.classList.toggle('collapsed');
            console.log('Sidebar classes now:', sidebar.className);
        });
    } else {
        console.error('Sidebar elements not found:', { sidebarToggle, sidebar });
    }

    fetchMetrics();

    document.getElementById('refreshBtn').addEventListener('click', () => {
        const service = document.getElementById('serviceFilter').value;
        fetchMetrics(service, 1);
    });

    document.getElementById('serviceFilter').addEventListener('change', (e) => {
        fetchMetrics(e.target.value, 1);
    });

    document.getElementById('mainOnlyToggle').addEventListener('change', () => {
        const service = document.getElementById('serviceFilter').value;
        fetchMetrics(service, 1);
    });

    document.getElementById('prevPage').addEventListener('click', () => {
        if (currentPage > 1) {
            const service = document.getElementById('serviceFilter').value;
            fetchMetrics(service, currentPage - 1);
        }
    });

    document.getElementById('nextPage').addEventListener('click', () => {
        if (currentPage < totalPages) {
            const service = document.getElementById('serviceFilter').value;
            fetchMetrics(service, currentPage + 1);
        }
    });

    // Auto-refresh every 30 seconds
    setInterval(() => {
        const service = document.getElementById('serviceFilter').value;
        fetchMetrics(service, currentPage);
    }, 30000);

    const overlay = document.getElementById('panelOverlay');
    const closeBtn = document.getElementById('closePanelBtn');
    if (overlay) overlay.addEventListener('click', closeTraceDetails);
    if (closeBtn) closeBtn.addEventListener('click', closeTraceDetails);

    const expandBtn = document.getElementById('expandChartBtn');
    if (expandBtn) {
        expandBtn.addEventListener('click', () => {
            const modal = document.getElementById('chartModal');
            
            // Teleport filters to Modal precisely mimicking CloudWatch
            const filterBlock = document.getElementById('globalFilterBlock');
            const modalAnchor = document.getElementById('modalFilterAnchor');
            if (filterBlock && modalAnchor) {
                modalAnchor.appendChild(filterBlock);
            }

            modal.style.display = 'flex';
            setTimeout(() => modal.classList.add('show'), 10);
            fetchModalMetrics();
        });
    }
    
    const closeChartModalBtn = document.getElementById('closeChartModalBtn');
    if (closeChartModalBtn) {
        closeChartModalBtn.addEventListener('click', () => {
            const modal = document.getElementById('chartModal');
            modal.classList.remove('show');
            setTimeout(() => {
                modal.style.display = 'none';
                
                // Securely teleport filters directly back to Main Dashboard sequential to fade exit
                const filterBlock = document.getElementById('globalFilterBlock');
                const pageHeader = document.querySelector('.page-header');
                if (filterBlock && pageHeader) {
                    pageHeader.appendChild(filterBlock);
                }
            }, 300);
        });
    }
});

function showTraceDetails(trace) {
    const panel = document.getElementById('traceDetailsPanel');
    const overlay = document.getElementById('panelOverlay');
    const content = document.getElementById('panelContent');
    const rawAttrs = trace.raw_attributes && trace.raw_attributes !== null ? JSON.stringify(trace.raw_attributes, null, 2) : 'None';
    
    content.innerHTML = `
        <div class="detail-item">
            <div class="detail-label">Service</div>
            <div class="detail-value">${trace.service_name}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Model</div>
            <div class="detail-value">${trace.model_name || 'Unknown'}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Provider</div>
            <div class="detail-value">${trace.provider || 'Unknown'}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Timestamp</div>
            <div class="detail-value">${new Date(trace.created_timestamp).toLocaleString()}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Tokens (Prompt/Completion/Total)</div>
            <div class="detail-value">${trace.prompt_tokens || 0} / ${trace.completion_tokens || 0} / ${(trace.prompt_tokens || 0) + (trace.completion_tokens || 0)}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Latency (ms)</div>
            <div class="detail-value">${trace.latency_ms ? trace.latency_ms.toFixed(2) : '-'}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Prompt Content</div>
            <div class="detail-value">${trace.prompt_text ? escapeHtml(trace.prompt_text) : 'Not available'}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Response Content</div>
            <div class="detail-value">${trace.response_text ? escapeHtml(trace.response_text) : 'Not available'}</div>
        </div>
        <div class="detail-item">
            <div class="detail-label">Raw Attributes</div>
            <div class="detail-value">${escapeHtml(rawAttrs)}</div>
        </div>
    `;

    panel.classList.add('open');
    overlay.classList.add('show');
}

function closeTraceDetails() {
    document.getElementById('traceDetailsPanel').classList.remove('open');
    document.getElementById('panelOverlay').classList.remove('show');
}

function escapeHtml(unsafe) {
    if (!unsafe) return "";
    return unsafe
         .toString()
         .replace(/&/g, "&amp;")
         .replace(/</g, "&lt;")
         .replace(/>/g, "&gt;")
         .replace(/"/g, "&quot;")
         .replace(/'/g, "&#039;");
}

async function fetchModalMetrics() {
    try {
        const isMainOnly = document.getElementById('mainOnlyToggle').checked;
        const serviceName = document.getElementById('serviceFilter').value;

        // Fetch up to 1000 items to give a wide trend overview, using global filters
        let url = `/api/metrics?page=1&page_size=1000`;
        if (serviceName) url += `&service_name=${encodeURIComponent(serviceName)}`;
        if (isMainOnly) url += `&is_main_only=true`;
        
        if (currentFilters.start) {
            url += `&start_time=${encodeURIComponent(currentFilters.start.toISOString())}`;
        }
        if (currentFilters.end) {
            url += `&end_time=${encodeURIComponent(currentFilters.end.toISOString())}`;
        }

        const response = await fetch(url);
        if (!response.ok) throw new Error('Network response was not ok');

        const data = await response.json();
        updateExpandedChart(data.recent_traces);
    } catch (error) {
        console.error('Error fetching modal metrics:', error);
    }
}

function updateExpandedChart(traces) {
    const ctx = document.getElementById('expandedUsageChart').getContext('2d');
    const reversed = [...traces].reverse();

    const labels = reversed.map(t => new Date(t.created_timestamp).toLocaleTimeString());
    const dataPoints = reversed.map(t => (t.prompt_tokens + t.completion_tokens) || 0);

    if (expandedChart) {
        expandedChart.data.labels = labels;
        expandedChart.data.datasets[0].data = dataPoints;
        expandedChart.update();
    } else {
        expandedChart = new Chart(ctx, {
            type: 'line',
            data: {
                labels: labels,
                datasets: [{
                    label: 'Total Tokens',
                    data: dataPoints,
                    borderColor: '#0969da',
                    backgroundColor: 'rgba(9, 105, 218, 0.1)',
                    borderWidth: 2,
                    fill: true,
                    tension: 0.3,
                    pointRadius: 2
                }]
            },
            options: {
                responsive: true,
                maintainAspectRatio: false,
                scales: {
                    y: { beginAtZero: true }
                },
                plugins: {
                    legend: { display: false }
                }
            }
        });
    }
}
