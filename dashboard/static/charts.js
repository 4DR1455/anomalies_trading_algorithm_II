(function () {
    "use strict";
    var el = document.getElementById("chart-payload");
    if (!el || typeof Chart === "undefined") {
        return;
    }

    var labels = JSON.parse(el.getAttribute("data-labels") || "[1]");
    var cumPnl = JSON.parse(el.getAttribute("data-pnl") || "[0]");
    var drawdown = JSON.parse(el.getAttribute("data-dd") || "[0]");
    var benchPnl = JSON.parse(el.getAttribute("data-benchmark-pnl") || "[]");
    var benchPrice = JSON.parse(el.getAttribute("data-benchmark-price") || "[]");
    var symbol = el.getAttribute("data-symbol") || "Asset";
    var startEquity = parseFloat(el.getAttribute("data-start-equity") || "0") || 0;
    var hasBench = Array.isArray(benchPnl) && benchPnl.length === labels.length && benchPnl.length > 0;
    var dense = labels.length > 40;

    var pnlDatasets = [{
        label: "Bot Cumulative P&L ($)",
        data: cumPnl,
        borderColor: "#10b981",
        backgroundColor: "rgba(16, 185, 129, 0.12)",
        borderWidth: 2,
        pointRadius: dense ? 0 : 2.5,
        pointHoverRadius: 4,
        fill: true,
        tension: 0.15
    }];

    if (hasBench) {
        pnlDatasets.push({
            label: symbol + " Buy & Hold ($)",
            data: benchPnl,
            borderColor: "#f59e0b",
            backgroundColor: "transparent",
            borderWidth: 1.8,
            borderDash: [5, 4],
            pointRadius: 0,
            pointHoverRadius: 4,
            fill: false,
            tension: 0.15
        });
    }

    var pnlCanvas = document.getElementById("pnlChart");
    if (pnlCanvas) {
        new Chart(pnlCanvas.getContext("2d"), {
            type: "line",
            data: {
                labels: labels,
                datasets: pnlDatasets
            },
            options: {
                responsive: true,
                maintainAspectRatio: false,
                interaction: { mode: "index", intersect: false },
                scales: {
                    x: {
                        grid: { color: "#1e293b" },
                        ticks: { color: "#94a3b8", maxTicksLimit: 8, maxRotation: 0 }
                    },
                    y: {
                        grid: { color: "#1e293b" },
                        ticks: {
                            color: "#94a3b8",
                            callback: function (v) { return "$" + Number(v).toLocaleString(); }
                        }
                    }
                },
                plugins: {
                    legend: {
                        display: hasBench,
                        labels: { color: "#cbd5e1", boxWidth: 18, padding: 14 }
                    },
                    tooltip: {
                        callbacks: {
                            label: function (ctx) {
                                var v = Number(ctx.parsed.y || 0);
                                var sign = v >= 0 ? "+" : "-";
                                var usd = sign + "$" + Math.abs(v).toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
                                var pctStr = "";
                                if (startEquity > 0) {
                                    var pct = (v / startEquity) * 100.0;
                                    pctStr = " (" + (pct >= 0 ? "+" : "") + pct.toFixed(2) + "%)";
                                }
                                var pxStr = "";
                                if (ctx.datasetIndex === 1 && Array.isArray(benchPrice) && benchPrice[ctx.dataIndex] !== undefined) {
                                    pxStr = " @ $" + Number(benchPrice[ctx.dataIndex]).toFixed(2);
                                }
                                return ctx.dataset.label + ": " + usd + pctStr + pxStr;
                            }
                        }
                    }
                }
            }
        });
    }

    var ddCanvas = document.getElementById("drawdownChart");
    if (ddCanvas) {
        new Chart(ddCanvas.getContext("2d"), {
            type: "line",
            data: {
                labels: labels,
                datasets: [{
                    label: "Drawdown (%)",
                    data: drawdown,
                    borderColor: "#ef4444",
                    backgroundColor: "rgba(239, 68, 68, 0.15)",
                    borderWidth: 2,
                    pointRadius: dense ? 0 : 2.5,
                    pointHoverRadius: 4,
                    fill: true,
                    tension: 0.1
                }]
            },
            options: {
                responsive: true,
                maintainAspectRatio: false,
                interaction: { mode: "index", intersect: false },
                scales: {
                    x: {
                        grid: { color: "#1e293b" },
                        ticks: { color: "#94a3b8", maxTicksLimit: 6, maxRotation: 0 }
                    },
                    y: {
                        grid: { color: "#1e293b" },
                        ticks: {
                            color: "#94a3b8",
                            callback: function (v) { return Number(v).toFixed(1) + "%"; }
                        },
                        reverse: true
                    }
                },
                plugins: { legend: { display: false } }
            }
        });
    }

    // Auto-refresh dashboard every 30s to reflect live cycles
    window.setTimeout(function () {
        window.location.reload();
    }, 30000);
})();
