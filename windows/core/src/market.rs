//! Prices for the panel. The same list and the same source as on the Mac.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub symbol: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    pub name: String,
    pub price: f64,
    /// In percent, since the last close.
    pub change: f64,
}

/// Turkey's gram of gold has no symbol of its own: an ounce in dollars, times the dollar.
pub const GRAM: &str = "GRAM-GOLD-TRY";
const OUNCE: f64 = 31.103_476_8;

pub fn first(turkish: bool) -> Vec<Asset> {
    let all = if turkish {
        [("Dolar", "USDTRY=X"), ("Euro", "EURTRY=X"), ("Gram altın", GRAM), ("BIST 100", "XU100.IS")]
    } else {
        [("EUR/USD", "EURUSD=X"), ("Gold", "GC=F"), ("S&P 500", "^GSPC"), ("Bitcoin", "BTC-USD")]
    };
    all.map(|(name, symbol)| Asset { name: name.into(), symbol: symbol.into() }).to_vec()
}

pub fn symbols(assets: &[Asset]) -> Vec<String> {
    let mut all: Vec<String> = assets.iter().flat_map(|asset| if asset.symbol == GRAM { vec!["GC=F".into(), "USDTRY=X".into()] } else { vec![asset.symbol.clone()] }).collect();
    all.sort();
    all.dedup();
    all
}

pub fn path(symbol: &str) -> String {
    let name: String = symbol.bytes().map(|letter| if letter.is_ascii_alphanumeric() { char::from(letter).to_string() } else { format!("%{letter:02X}") }).collect();
    format!("/v8/finance/chart/{name}?range=1d&interval=1d")
}

/// The price now and at the last close.
pub fn read(data: &[u8]) -> Option<(f64, f64)> {
    let root: Value = serde_json::from_slice(data).ok()?;
    let meta = &root["chart"]["result"][0]["meta"];
    let price = meta["regularMarketPrice"].as_f64().filter(|price| *price > 0.0)?;
    let before = meta["chartPreviousClose"].as_f64().or(meta["previousClose"].as_f64()).filter(|before| *before > 0.0).unwrap_or(price);
    Some((price, before))
}

pub fn quotes(assets: &[Asset], found: &HashMap<String, (f64, f64)>) -> Vec<Quote> {
    let value = |asset: &Asset| {
        if asset.symbol == GRAM {
            let (gold, dollar) = (found.get("GC=F")?, found.get("USDTRY=X")?);
            return Some((gold.0 * dollar.0 / OUNCE, gold.1 * dollar.1 / OUNCE));
        }
        found.get(&asset.symbol).copied()
    };
    assets.iter().filter_map(|asset| value(asset).map(|(price, before)| Quote { name: asset.name.clone(), price, change: (price / before - 1.0) * 100.0 })).collect()
}

/// 1.234,56 in Turkish and 1,234.56 in English
pub fn number(value: f64, digits: usize, turkish: bool) -> String {
    let text = format!("{:.digits$}", value.abs());
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let (thousand, point) = if turkish { ('.', ',') } else { (',', '.') };
    let mut out = String::new();
    for (at, letter) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at) % 3 == 0 {
            out.push(thousand);
        }
        out.push(letter);
    }
    if !rest.is_empty() {
        out.push(point);
        out.push_str(rest);
    }
    if value < 0.0 && text.bytes().any(|letter| (b'1'..=b'9').contains(&letter)) { format!("-{out}") } else { out }
}

pub fn price(value: f64, turkish: bool) -> String {
    number(value, if value >= 1000.0 { 0 } else if value >= 5.0 { 2 } else { 4 }, turkish)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        let data = br#"{"chart":{"result":[{"meta":{"regularMarketPrice":42.5,"chartPreviousClose":40}}]}}"#;
        assert_eq!(read(data), Some((42.5, 40.0)));
        assert_eq!(read(b"{}"), None);
        let assets = first(true);
        assert_eq!(symbols(&assets), ["EURTRY=X", "GC=F", "USDTRY=X", "XU100.IS"]);
        assert_eq!(path("^GSPC"), "/v8/finance/chart/%5EGSPC?range=1d&interval=1d");
        let found = HashMap::from([("GC=F".to_string(), (OUNCE * 100.0, OUNCE * 100.0)), ("USDTRY=X".to_string(), (44.0, 40.0))]);
        let all = quotes(&assets, &found);
        assert_eq!(all.len(), 2);
        assert!((all[1].price - 4400.0).abs() < 0.01 && (all[1].change - 10.0).abs() < 0.01);
    }

    #[test]
    fn numbers() {
        assert_eq!(price(1234567.4, true), "1.234.567");
        assert_eq!(price(42.567, true), "42,57");
        assert_eq!(price(1.08123, false), "1.0812");
        assert_eq!(number(-0.42, 2, false), "-0.42");
        assert_eq!(number(-0.001, 2, false), "0.00");
        assert_eq!(number(123.0, 0, false), "123");
    }
}
