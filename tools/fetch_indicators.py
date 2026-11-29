#!/usr/bin/env python3
"""Descarga series públicas y genera un snapshot inmutable para GovSim.

Fuentes sin credenciales:
  - Banco de España: API JSON de estadísticas (PIB nominal trimestral).
  - Eurostat: gov_10a_main (ingresos/gastos ejecutados de las AAPP).
  - World Bank: indicadores macro agregados (ambos países del seed).

El resultado es un archivo JSON con procedencia explícita (URL, licencia,
fecha de descarga) y un SHA-256 calculado sobre las observaciones. Ese hash
es la huella que verifica el crate `data-pipeline` en sus tests.
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

SNAPSHOT_SCHEMA = "1.0.0"
BDE_SERIES = "D_UNFKA020"  # PIB nominal trimestral, miles de millones de EUR
EUROSTAT_DATASET = "gov_10a_main"
WORLD_BANK_INDICATORS = (
    "NY.GDP.MKTP.CN",  # PIB corriente en unidad monetaria local
    "SL.UEM.TOTL.ZS",  # desempleo (%)
    "SP.POP.TOTL",  # población
    "FP.CPI.TOTL",  # IPC
    "GC.DOD.TOTL.GD.ZS",  # deuda pública (% PIB)
)

SOURCES = {
    "bde": {
        "name": "Banco de España",
        "license": "https://www.bde.es/webbe/es/estadisticas/recursos/condiciones-uso.html",
    },
    "eurostat": {
        "name": "Eurostat",
        "license": "https://ec.europa.eu/eurostat/about/policies/copyright",
    },
    "worldbank": {
        "name": "World Bank Open Data",
        "license": "https://datahelpdesk.worldbank.org/knowledgebase/articles/119890-what-is-the-license",
    },
}


def fetch_json(url: str) -> object:
    request = urllib.request.Request(
        url,
        headers={
            "Accept": "application/json",
            "User-Agent": "govsim-ingest/0.1 (+https://github.com/govsim)",
        },
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        payload = response.read()
        if response.headers.get("Content-Encoding") == "gzip":
            payload = gzip.decompress(payload)
    return json.loads(payload.decode("utf-8"))


def observation(source: str, indicator: str, period: str, value: float, unit: str, description: str) -> dict:
    return {
        "source": source,
        "indicator": indicator,
        "period": period,
        "value": value,
        "unit": unit,
        "description": description,
    }


def fetch_bde(year: int) -> list[dict]:
    query = urllib.parse.urlencode(
        {"idioma": "es", "series": BDE_SERIES, "rango": str(year)}
    )
    url = f"https://app.bde.es/bierest/resources/srdatosapp/listaSeries?{query}"
    payload = fetch_json(url)
    if not isinstance(payload, list) or not payload:
        raise RuntimeError(f"respuesta inesperada del Banco de España: {payload!r}")
    series = payload[0]
    description = series.get("descripcionCorta", "PIB nominal España")
    result = []
    for raw_date, raw_value in zip(series["fechas"], series["valores"]):
        if raw_value is None:
            continue
        dt = datetime.fromisoformat(raw_date.replace("Z", "+00:00"))
        quarter = (dt.month - 1) // 3 + 1
        result.append(
            observation(
                "bde",
                BDE_SERIES,
                f"{dt.year}-Q{quarter}",
                float(raw_value),
                "billion EUR",
                description,
            )
        )
    if len(result) != 4:
        raise RuntimeError(f"se esperaban 4 trimestres de {year}, se obtuvieron {len(result)}")
    return sorted(result, key=lambda item: item["period"])


def fetch_eurostat(geo: str, year: int) -> list[dict]:
    labels = {"TR": "Ingresos totales de las AAPP", "TE": "Gastos totales de las AAPP"}
    result = []
    for item, description in labels.items():
        query = urllib.parse.urlencode(
            {
                "lang": "en",
                "unit": "MIO_EUR",
                "sector": "S13",
                "na_item": item,
                "geo": geo,
                "time": str(year),
            }
        )
        url = f"https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/{EUROSTAT_DATASET}?{query}"
        payload = fetch_json(url)
        values = payload.get("value") or {}
        if not values:
            raise RuntimeError(f"Eurostat sin datos para {item}/{geo}/{year}")
        result.append(
            observation(
                "eurostat",
                f"{EUROSTAT_DATASET}:{item}",
                str(year),
                float(next(iter(values.values()))),
                "million EUR",
                f"{description} ({geo}, {year})",
            )
        )
    return result


def fetch_world_bank(iso3: str, year: int) -> tuple[list[dict], list[dict]]:
    """Toma el valor más reciente no nulo en la ventana [year-5, year].

    Algunos indicadores (p. ej. deuda de Costa Rica) no se publican en el
    Banco Mundial. Se registran como `unavailable` en lugar de inventar un
    valor: el perfil país mantiene su dato anterior y la trazabilidad lo dice.
    El período real de la observación se conserva en `period`; nunca se
    reetiqueta un dato antiguo como si fuera del año solicitado.
    """
    result: list[dict] = []
    unavailable: list[dict] = []
    for indicator in WORLD_BANK_INDICATORS:
        query = urllib.parse.urlencode(
            {"format": "json", "date": f"{year - 5}:{year}", "per_page": 100}
        )
        url = f"https://api.worldbank.org/v2/country/{iso3}/indicator/{indicator}?{query}"
        payload = fetch_json(url)
        if not isinstance(payload, list) or len(payload) < 2 or not payload[1]:
            raise RuntimeError(f"World Bank sin datos para {indicator}/{iso3}/{year}")
        row = next((item for item in payload[1] if item["value"] is not None), None)
        if row is None:
            if indicator == "GC.DOD.TOTL.GD.ZS":
                unavailable.append(
                    {
                        "source": "worldbank",
                        "indicator": indicator,
                        "reason": "sin observaciones en la ventana consultada",
                    }
                )
                continue
            raise RuntimeError(f"World Bank sin valores en {year - 5}..{year} para {indicator}/{iso3}")
        result.append(
            observation(
                "worldbank",
                indicator,
                row["date"],
                float(row["value"]),
                "major currency units" if "GDP" in indicator else row.get("unit") or "",
                row["indicator"]["value"],
            )
        )
    return result, unavailable


def checksum(series: list[dict]) -> str:
    canonical = json.dumps(series, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(canonical.encode("utf-8")).hexdigest()


def build_snapshot(iso3: str, year: int) -> dict:
    series, unavailable = fetch_world_bank(iso3, year)
    used = ["worldbank"]
    if iso3 == "ESP":
        series.extend(fetch_bde(year))
        series.extend(fetch_eurostat("ES", year))
        used.extend(["bde", "eurostat"])
    ordered = sorted(
        series, key=lambda item: (item["source"], item["indicator"], item["period"])
    )
    return {
        "schemaVersion": SNAPSHOT_SCHEMA,
        "country": iso3,
        "year": year,
        "retrievedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "sources": [
            {"id": source_id, **SOURCES[source_id]}
            for source_id in used
        ],
        "unavailable": unavailable,
        "series": ordered,
        "checksum": checksum(ordered),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--country", choices=("ESP", "CRI", "all"), default="all")
    parser.add_argument("--year", type=int, default=2024)
    parser.add_argument("--output", type=Path, default=Path("data/snapshots"))
    parser.add_argument("--check", action="store_true", help="verifica el hash del snapshot existente")
    args = parser.parse_args()

    countries = ("ESP", "CRI") if args.country == "all" else (args.country,)
    for iso3 in countries:
        path = args.output / f"{iso3}-{args.year}.json"
        if args.check:
            snapshot = json.loads(path.read_text(encoding="utf-8"))
            actual = checksum(snapshot["series"])
            if actual != snapshot["checksum"]:
                raise SystemExit(f"{path}: checksum {actual} != {snapshot['checksum']}")
            print(f"OK {path}: {len(snapshot['series'])} observaciones, sha256 {actual[:16]}")
            continue
        snapshot = build_snapshot(iso3, args.year)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(snapshot, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print(f"Escrito {path}: {len(snapshot['series'])} observaciones, sha256 {snapshot['checksum'][:16]}")


if __name__ == "__main__":
    main()
