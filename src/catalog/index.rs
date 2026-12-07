use serde::Deserialize;

use super::{Difficulty, ProblemId};

pub const INDEX_JSON: &str = include_str!("../../data/index.json");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub id: ProblemId,
    pub slug: String,
    pub title: String,
    pub difficulty: Difficulty,
    pub premium: bool,
}

impl IndexEntry {
    pub fn url(&self) -> String {
        format!("https://leetcode.com/problems/{}/", self.slug)
    }
}

pub struct Index(Vec<IndexEntry>);

#[derive(Deserialize)]
enum RawDifficulty {
    E,
    M,
    H,
}

type RawRow = (u32, String, String, RawDifficulty, u8);

impl Index {
    pub fn embedded() -> Index {
        Index::parse(INDEX_JSON).unwrap_or_else(|e| panic!("embedded index is invalid: {e}"))
    }

    pub fn parse(json: &str) -> Result<Index, String> {
        let rows: Vec<RawRow> = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let entries: Vec<IndexEntry> = rows
            .into_iter()
            .map(|(id, slug, title, difficulty, premium)| IndexEntry {
                id: ProblemId(id),
                slug,
                title,
                difficulty: match difficulty {
                    RawDifficulty::E => Difficulty::Easy,
                    RawDifficulty::M => Difficulty::Medium,
                    RawDifficulty::H => Difficulty::Hard,
                },
                premium: premium != 0,
            })
            .collect();
        if let Some(pair) = entries.windows(2).find(|w| w[0].id.0 >= w[1].id.0) {
            return Err(format!("index is not sorted by number at {}", pair[1].id.0));
        }
        Ok(Index(entries))
    }

    pub fn get(&self, id: ProblemId) -> Option<&IndexEntry> {
        self.0.binary_search_by_key(&id.0, |e| e.id.0).ok().map(|i| &self.0[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    #[test]
    fn looks_up_problems_by_number() {
        let index = Index::embedded();
        let zigzag = index.get(ProblemId(6)).unwrap();
        assert_eq!((zigzag.slug.as_str(), zigzag.title.as_str()), ("zigzag-conversion", "Zigzag Conversion"));
        assert_eq!(zigzag.difficulty, Difficulty::Medium);
        assert!(!zigzag.premium);
        assert_eq!(zigzag.url(), "https://leetcode.com/problems/zigzag-conversion/");
        assert!(index.get(ProblemId(252)).unwrap().premium);
        assert_eq!(index.get(ProblemId(99999)), None);
        assert_eq!(index.get(ProblemId(0)), None);
    }

    #[test]
    fn covers_all_of_leetcode_and_agrees_with_the_catalog() {
        let index = Index::embedded();
        assert!(index.get(ProblemId(4000)).is_some());
        for p in Catalog::embedded().problems() {
            let entry = index.get(p.id).unwrap_or_else(|| panic!("#{} missing from index", p.id.0));
            assert_eq!(entry.slug, p.slug);
        }
    }

    #[test]
    fn parse_rejects_unsorted_rows() {
        let err = Index::parse(r#"[[2,"b","B","E",0],[1,"a","A","H",1]]"#).err().unwrap();
        assert!(err.contains("sorted"), "{err}");
        assert!(Index::parse(r#"[[1,"a","A","X",0]]"#).is_err());
    }
}
