use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::ast::StmtKind;
use tyrus_core::collections::HashMap;
use tyrus_core::doc_comments::DocComment;
use tyrus_core::span::Span;

#[path = "analyze_document.rs"]
mod analyze_document;
#[path = "imported_symbols.rs"]
mod imported_symbols;
use imported_symbols::imported_symbols_from_program;
#[path = "document_snapshot.rs"]
mod document_snapshot;

const MAX_CACHED_ANALYSES: usize = 256;
const MAX_CACHED_ANALYSIS_WEIGHT: usize = 128 * 1024 * 1024;
const MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT: usize = 64 * 1024 * 1024;
pub(super) const MAX_CACHED_OCCURRENCES_WEIGHT: usize = 32 * 1024 * 1024;
pub(super) const MAX_CACHED_OCCURRENCES_ENTRY_WEIGHT: usize = 64 * 1024;
pub(super) const MAX_CACHED_OCCURRENCES_ENTRIES: usize = 512;
pub(super) const MAX_CACHED_WORKSPACE_ROOTS: usize = 8;
pub(super) const MAX_CACHED_WORKSPACE_DEFINITIONS_WEIGHT: usize = 8 * 1024 * 1024;
pub(super) const MAX_CACHED_WORKSPACE_DEFINITIONS_ENTRIES: usize = 512;
pub(super) const MAX_CACHED_PROJECT_ROOTS: usize = 512;
const WORKSPACE_PROGRESS_MIN_FILES: usize = 256;
pub(super) const MAX_CACHED_WORKSPACE_FILE_PATHS: usize = 100_000;
pub(super) const MAX_CACHED_WORKSPACE_EXPORT_WEIGHT: usize = 64 * 1024 * 1024;
pub(super) const MAX_CACHED_WORKSPACE_EXPORTS_WEIGHT: usize = 128 * 1024 * 1024;
pub(super) const WORKSPACE_INDEX_CONCURRENCY: usize = 2;

pub(super) fn evict_workspace_root_cache_entries<T>(
    cache: &mut std::collections::HashMap<PathBuf, T>,
    replacement_root: &Path,
) {
    while cache.len() >= MAX_CACHED_WORKSPACE_ROOTS && !cache.contains_key(replacement_root) {
        let Some(victim) = cache
            .keys()
            .filter(|root| root.as_path() != replacement_root)
            .min()
            .cloned()
        else {
            break;
        };
        cache.remove(&victim);
    }
}

pub(super) fn estimated_occurrences_weight(
    occurrences: &[(Url, Vec<std::ops::Range<usize>>)],
) -> usize {
    occurrences.iter().fold(0usize, |total, (uri, ranges)| {
        total
            .saturating_add(std::mem::size_of::<(Url, Vec<std::ops::Range<usize>>)>())
            .saturating_add(uri.as_str().len())
            .saturating_add(
                ranges
                    .len()
                    .saturating_mul(std::mem::size_of::<std::ops::Range<usize>>()),
            )
    })
}

pub(super) fn estimated_occurrence_cache_entry_weight(
    key: &(Url, String, bool),
    occurrences: &[(Url, Vec<std::ops::Range<usize>>)],
) -> usize {
    std::mem::size_of::<((Url, String, bool), Vec<(Url, Vec<std::ops::Range<usize>>)>)>()
        .saturating_add(key.0.as_str().len())
        .saturating_add(key.1.len())
        .saturating_add(estimated_occurrences_weight(occurrences))
}

pub(super) fn evict_workspace_occurrence_cache_entries<S: std::hash::BuildHasher>(
    cache: &mut std::collections::HashMap<
        (Url, String, bool),
        Vec<(Url, Vec<std::ops::Range<usize>>)>,
        S,
    >,
    replacement_key: &(Url, String, bool),
    replacement_weight: usize,
) -> usize {
    let existing_weight = cache.get(replacement_key).map_or(0, |occurrences| {
        estimated_occurrence_cache_entry_weight(replacement_key, occurrences)
    });
    let mut cached_weight = cache.iter().fold(0usize, |total, (key, occurrences)| {
        total.saturating_add(estimated_occurrence_cache_entry_weight(key, occurrences))
    });
    cached_weight = cached_weight.saturating_sub(existing_weight);
    let mut projected_count = cache.len() + usize::from(!cache.contains_key(replacement_key));
    let mut evicted = 0;
    while projected_count > MAX_CACHED_OCCURRENCES_ENTRIES
        || cached_weight.saturating_add(replacement_weight) > MAX_CACHED_OCCURRENCES_WEIGHT
    {
        let Some(victim_key) = cache
            .keys()
            .filter(|key| *key != replacement_key)
            .min_by(|left, right| {
                left.0
                    .as_str()
                    .cmp(right.0.as_str())
                    .then_with(|| left.1.cmp(&right.1))
                    .then_with(|| left.2.cmp(&right.2))
            })
            .cloned()
        else {
            break;
        };
        if let Some(occurrences) = cache.remove(&victim_key) {
            cached_weight = cached_weight.saturating_sub(estimated_occurrence_cache_entry_weight(
                &victim_key,
                &occurrences,
            ));
            projected_count = projected_count.saturating_sub(1);
            evicted += 1;
        }
    }
    evicted
}

pub(super) fn estimated_workspace_definition_weight(
    key: &(Url, String),
    location: Option<&Location>,
    dependencies: &std::collections::HashSet<Url>,
) -> usize {
    std::mem::size_of::<WorkspaceDefinitionCacheEntry>()
        .saturating_add(key.0.as_str().len())
        .saturating_add(key.1.len())
        .saturating_add(location.map_or(0, |location| location.uri.as_str().len()))
        .saturating_add(
            dependencies
                .iter()
                .map(|uri| uri.as_str().len())
                .sum::<usize>(),
        )
        .saturating_add(
            dependencies
                .len()
                .saturating_mul(std::mem::size_of::<Url>()),
        )
}

pub(super) fn evict_workspace_definition_cache_entries<S: std::hash::BuildHasher>(
    cache: &mut std::collections::HashMap<(Url, String), WorkspaceDefinitionCacheEntry, S>,
    replacement_key: &(Url, String),
    replacement_weight: usize,
) -> usize {
    let existing_weight = cache.get(replacement_key).map_or(0, |entry| {
        estimated_workspace_definition_weight(
            replacement_key,
            entry.location.as_ref(),
            &entry.dependencies,
        )
    });
    let mut cached_weight = cache.iter().fold(0usize, |total, (key, entry)| {
        total.saturating_add(estimated_workspace_definition_weight(
            key,
            entry.location.as_ref(),
            &entry.dependencies,
        ))
    });
    cached_weight = cached_weight.saturating_sub(existing_weight);
    let mut projected_count = cache.len() + usize::from(!cache.contains_key(replacement_key));
    let mut evicted = 0;
    while projected_count > MAX_CACHED_WORKSPACE_DEFINITIONS_ENTRIES
        || cached_weight.saturating_add(replacement_weight)
            > MAX_CACHED_WORKSPACE_DEFINITIONS_WEIGHT
    {
        let Some(victim_key) = cache
            .keys()
            .filter(|key| *key != replacement_key)
            .min_by(|left, right| {
                left.0
                    .as_str()
                    .cmp(right.0.as_str())
                    .then_with(|| left.1.cmp(&right.1))
            })
            .cloned()
        else {
            break;
        };
        if let Some(entry) = cache.remove(&victim_key) {
            cached_weight = cached_weight.saturating_sub(estimated_workspace_definition_weight(
                &victim_key,
                entry.location.as_ref(),
                &entry.dependencies,
            ));
            projected_count = projected_count.saturating_sub(1);
            evicted += 1;
        }
    }
    evicted
}

pub(super) fn evict_project_root_cache_entries<S: std::hash::BuildHasher>(
    cache: &mut std::collections::HashMap<Url, (u64, PathBuf), S>,
    replacement_uri: &Url,
) {
    while cache.len() >= MAX_CACHED_PROJECT_ROOTS && !cache.contains_key(replacement_uri) {
        let Some(victim) = cache
            .keys()
            .filter(|uri| *uri != replacement_uri)
            .min_by(|left, right| left.as_str().cmp(right.as_str()))
            .cloned()
        else {
            break;
        };
        cache.remove(&victim);
    }
}

fn workspace_occurrence_cache_depends_on_root(
    defining_uri: &Url,
    occurrences: &[(Url, Vec<std::ops::Range<usize>>)],
    root: &Path,
) -> bool {
    defining_uri
        .to_file_path()
        .is_ok_and(|path| path.starts_with(root))
        || occurrences
            .iter()
            .any(|(uri, _)| uri.to_file_path().is_ok_and(|path| path.starts_with(root)))
}

pub(super) fn read_workspace_source(
    path: &Path,
    uri: &Url,
    open_documents: &HashMap<Url, String>,
) -> Option<String> {
    if let Some(source) = open_documents.get(uri) {
        return Some(source.clone());
    }
    let started = std::time::Instant::now();
    let source = fs::read_to_string(path).ok();
    trace_lsp_stage("workspace_source_filesystem_read", started);
    source
}

pub(super) fn estimated_workspace_export_weight(
    exports: &[IndexedExport],
    interfaces: &[ObjectInterfaceCandidate],
    resolved_imports: &std::collections::HashMap<(Url, String), Url>,
    module_fingerprints: &std::collections::HashMap<Url, WorkspaceModuleFingerprint>,
) -> usize {
    let export_weight = exports.iter().fold(0usize, |total, export| {
        total
            .saturating_add(std::mem::size_of::<IndexedExport>())
            .saturating_add(export.name.len())
            .saturating_add(export.ty.len())
            .saturating_add(export.uri.as_str().len())
            .saturating_add(
                export
                    .definition
                    .as_ref()
                    .map_or(0, |location| location.uri.as_str().len()),
            )
            .saturating_add(export.parameters.iter().map(String::len).sum::<usize>())
            .saturating_add(estimated_indexed_export_metadata_weight(
                export.metadata.as_ref(),
            ))
    });
    interfaces
        .iter()
        .fold(export_weight, |total, interface| {
            total
                .saturating_add(std::mem::size_of::<ObjectInterfaceCandidate>())
                .saturating_add(interface.name.len())
                .saturating_add(interface.uri.as_str().len())
                .saturating_add(
                    interface
                        .fields
                        .iter()
                        .map(|field| std::mem::size_of::<Field>() + format!("{field:?}").len())
                        .sum::<usize>(),
                )
        })
        .saturating_add(exports.len().saturating_mul(std::mem::size_of::<usize>()))
        .saturating_add(resolved_imports.iter().fold(
            0usize,
            |total, ((importer, source), target)| {
                total
                    .saturating_add(std::mem::size_of::<((Url, String), Url)>())
                    .saturating_add(importer.as_str().len())
                    .saturating_add(source.len())
                    .saturating_add(target.as_str().len())
            },
        ))
        .saturating_add(
            module_fingerprints
                .iter()
                .fold(0usize, |total, (uri, fingerprint)| {
                    total
                        .saturating_add(std::mem::size_of::<(Url, WorkspaceModuleFingerprint)>())
                        .saturating_add(uri.as_str().len())
                        .saturating_add(fingerprint.canonical_path.to_string_lossy().len())
                }),
        )
}

fn debug_value_weight<T: std::fmt::Debug>(value: &T) -> usize {
    format!("{value:?}").len()
}

fn estimated_indexed_parameter_weight(parameter: &IndexedParameter) -> usize {
    std::mem::size_of::<IndexedParameter>()
        .saturating_add(debug_value_weight(&parameter.pattern))
        .saturating_add(debug_value_weight(&parameter.ty))
        .saturating_add(parameter.optional as usize)
        .saturating_add(parameter.rest as usize)
        .saturating_add(
            parameter
                .validators
                .iter()
                .map(debug_value_weight)
                .sum::<usize>(),
        )
}

fn estimated_behavior_method_weight(method: &IndexedBehaviorMethod) -> usize {
    std::mem::size_of::<IndexedBehaviorMethod>()
        .saturating_add(method.name.len())
        .saturating_add(
            method
                .type_params
                .iter()
                .map(debug_value_weight)
                .sum::<usize>(),
        )
        .saturating_add(
            method
                .parameters
                .iter()
                .map(estimated_indexed_parameter_weight)
                .sum::<usize>(),
        )
        .saturating_add(debug_value_weight(&method.return_type))
        .saturating_add(method.throws.iter().map(debug_value_weight).sum::<usize>())
}

fn estimated_indexed_export_metadata_weight(metadata: &IndexedExportMetadata) -> usize {
    match metadata {
        IndexedExportMetadata::Function {
            is_validator,
            type_params,
            parameters,
            return_type,
            throws,
        } => std::mem::size_of::<IndexedExportMetadata>()
            .saturating_add(*is_validator as usize)
            .saturating_add(type_params.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(
                parameters
                    .iter()
                    .map(estimated_indexed_parameter_weight)
                    .sum::<usize>(),
            )
            .saturating_add(debug_value_weight(return_type))
            .saturating_add(throws.iter().map(debug_value_weight).sum::<usize>()),
        IndexedExportMetadata::Interface {
            type_params,
            extends,
            fields,
            db_model,
        } => std::mem::size_of::<IndexedExportMetadata>()
            .saturating_add(type_params.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(extends.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(fields.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(db_model.as_ref().map_or(0, debug_value_weight)),
        IndexedExportMetadata::Behavior {
            type_params,
            targets,
            extends,
            methods,
            bindings,
        } => std::mem::size_of::<IndexedExportMetadata>()
            .saturating_add(type_params.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(targets.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(extends.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(
                methods
                    .iter()
                    .map(estimated_behavior_method_weight)
                    .sum::<usize>(),
            )
            .saturating_add(bindings.iter().map(String::len).sum::<usize>()),
        IndexedExportMetadata::TypeAlias {
            type_params,
            ty,
            merged_fields,
        } => std::mem::size_of::<IndexedExportMetadata>()
            .saturating_add(type_params.iter().map(debug_value_weight).sum::<usize>())
            .saturating_add(debug_value_weight(ty))
            .saturating_add(merged_fields.iter().map(debug_value_weight).sum::<usize>()),
        IndexedExportMetadata::Enum { repr, members } => {
            std::mem::size_of::<IndexedExportMetadata>()
                .saturating_add(debug_value_weight(repr))
                .saturating_add(members.iter().map(debug_value_weight).sum::<usize>())
        }
        IndexedExportMetadata::Value { ty } => std::mem::size_of::<IndexedExportMetadata>()
            .saturating_add(ty.as_ref().map_or(0, debug_value_weight)),
    }
}

pub(super) fn workspace_content_fingerprint(source: &str) -> u64 {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn update_workspace_roots(
    roots: &mut Vec<PathBuf>,
    removed: &std::collections::HashSet<PathBuf>,
    added: impl IntoIterator<Item = PathBuf>,
) {
    roots.retain(|root| !removed.contains(root));
    for root in added {
        if !roots.contains(&root) {
            roots.push(root);
        }
    }
}

pub(super) fn containing_workspace_root(path: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    roots
        .iter()
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.components().count())
        .cloned()
}

pub(super) async fn acquire_cancellable_permit(
    semaphore: Arc<tokio::sync::Semaphore>,
    cancellation: Arc<CancellationSignal>,
) -> Option<tokio::sync::OwnedSemaphorePermit> {
    if cancellation.is_cancelled() {
        return None;
    }
    let permit = tokio::select! {
        biased;
        _ = cancellation.notify.notified() => return None,
        permit = semaphore.acquire_owned() => permit.ok()?,
    };
    (!cancellation.is_cancelled()).then_some(permit)
}

fn normalized_file_uri(path: &Path) -> Option<Url> {
    let normalized = path.canonicalize().unwrap_or_else(|_| {
        path.parent()
            .and_then(|parent| parent.canonicalize().ok())
            .zip(path.file_name())
            .map(|(parent, name)| parent.join(name))
            .unwrap_or_else(|| path.to_path_buf())
    });
    Url::from_file_path(normalized).ok()
}

fn estimated_document_analysis_weight(analysis: &DocumentAnalysis, source_len: usize) -> usize {
    let symbol_weight = analysis.symbols.iter().fold(
        analysis
            .symbols
            .len()
            .saturating_mul(std::mem::size_of::<tyrus_core::analysis::Symbol>()),
        |total, symbol| {
            total
                .saturating_add(symbol.name.len())
                .saturating_add(symbol.ty.len())
                .saturating_add(symbol.import_source.as_ref().map_or(0, String::len))
                .saturating_add(symbol.imported_name.as_ref().map_or(0, String::len))
                .saturating_add(
                    symbol
                        .parameters
                        .len()
                        .saturating_mul(std::mem::size_of::<tyrus_core::ast::Param>()),
                )
        },
    );
    let reference_weight = analysis.references.iter().fold(
        analysis
            .references
            .len()
            .saturating_mul(std::mem::size_of::<tyrus_core::analysis::Reference>()),
        |total, reference| total.saturating_add(reference.name.len()),
    );
    let diagnostic_weight = analysis.diagnostics.iter().fold(
        analysis
            .diagnostics
            .len()
            .saturating_mul(std::mem::size_of::<tyrus_core::analysis::AnalysisDiagnostic>()),
        |total, diagnostic| {
            total
                .saturating_add(diagnostic.code.len())
                .saturating_add(diagnostic.message.len())
                .saturating_add(
                    diagnostic
                        .help
                        .iter()
                        .fold(0usize, |weight, help| weight.saturating_add(help.len())),
                )
                .saturating_add(diagnostic.related.iter().fold(0usize, |weight, related| {
                    weight
                        .saturating_add(std::mem::size_of::<
                            tyrus_core::analysis::AnalysisRelatedInformation,
                        >())
                        .saturating_add(related.message.len())
                }))
        },
    );
    let expression_weight = analysis.expression_types.iter().fold(
        analysis
            .expression_types
            .len()
            .saturating_mul(std::mem::size_of::<tyrus_core::analysis::ExpressionTypeInfo>()),
        |total, expression| total.saturating_add(expression.ty.len()),
    );
    let call_site_weight = analysis.call_sites.iter().fold(
        analysis
            .call_sites
            .len()
            .saturating_mul(std::mem::size_of::<tyrus_core::analysis::CallSite>()),
        |total, call| {
            total
                .saturating_add(call.callee.len())
                .saturating_add(call.receiver.as_ref().map_or(0, String::len))
                .saturating_add(
                    call.arguments
                        .len()
                        .saturating_mul(std::mem::size_of::<std::ops::Range<usize>>()),
                )
        },
    );
    let reference_index_weight = analysis
        .references_by_definition
        .len()
        .saturating_mul(std::mem::size_of::<(
            (usize, usize),
            Vec<std::ops::Range<usize>>,
        )>())
        .saturating_add(analysis.references_by_definition.values().fold(
            0usize,
            |total, ranges| {
                total.saturating_add(
                    ranges
                        .len()
                        .saturating_mul(std::mem::size_of::<std::ops::Range<usize>>()),
                )
            },
        ));
    let indexed_storage_weight = analysis
        .symbol_declaration_index
        .len()
        .saturating_mul(std::mem::size_of::<usize>())
        .saturating_add(
            analysis
                .symbol_name_index
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .import_symbol_index
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .named_export_index
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .wildcard_export_index
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .reference_range_index
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .diagnostic_range_index
                .len()
                .saturating_mul(std::mem::size_of::<(usize, usize, usize)>()),
        )
        .saturating_add(
            analysis
                .diagnostic_range_prefix_max_end
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .expression_type_index
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .expression_type_prefix_max_end
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        )
        .saturating_add(
            analysis
                .call_site_prefix_max_end
                .len()
                .saturating_mul(std::mem::size_of::<usize>()),
        );
    source_len
        .saturating_mul(8)
        .saturating_add(std::mem::size_of::<DocumentAnalysis>())
        .saturating_add(symbol_weight)
        .saturating_add(reference_weight)
        .saturating_add(diagnostic_weight)
        .saturating_add(expression_weight)
        .saturating_add(call_site_weight)
        .saturating_add(reference_index_weight)
        .saturating_add(indexed_storage_weight)
        .saturating_add(
            analysis
                .node_spans
                .len()
                .saturating_mul(std::mem::size_of::<tyrus_core::analysis::NodeSpan>()),
        )
        .saturating_add(
            analysis
                .tokens
                .len()
                .saturating_mul(std::mem::size_of::<tyrus_core::analysis::SpannedToken>()),
        )
        .saturating_add(
            analysis
                .program
                .as_ref()
                .map_or(0, |_| std::mem::size_of::<tyrus_core::ast::Program>()),
        )
        .max(1024)
}

fn estimated_analysis_weight(analysis: &CachedAnalysis, source_len: usize) -> usize {
    let inlay_weight = analysis.inlay_hints.values().fold(0usize, |total, hints| {
        hints.iter().fold(total, |total, hint| {
            let label_weight = match &hint.label {
                InlayHintLabel::String(label) => label.len(),
                InlayHintLabel::LabelParts(parts) => {
                    parts.iter().map(|part| part.value.len()).sum()
                }
            };
            total
                .saturating_add(std::mem::size_of::<InlayHint>())
                .saturating_add(label_weight)
        })
    });
    let semantic_weight = analysis.semantic_tokens.as_ref().map_or(0, |tokens| {
        tokens
            .len()
            .saturating_mul(std::mem::size_of::<SemanticToken>())
    });
    let call_parameter_weight =
        analysis
            .call_parameters
            .iter()
            .fold(0usize, |total, (callee, parameters)| {
                let parameter_weight = parameters
                    .as_ref()
                    .map_or(0, |parameters| parameters.iter().map(String::len).sum());
                total
                    .saturating_add(std::mem::size_of::<(String, Option<Vec<String>>)>())
                    .saturating_add(callee.len())
                    .saturating_add(parameter_weight)
            });
    let import_behavior_weight = analysis.import_behaviors.iter().fold(
        analysis
            .import_behaviors
            .len()
            .saturating_mul(std::mem::size_of::<(
                String,
                tyrus_core::ast::BehaviorInterfaceInfo,
            )>()),
        |total, (name, behavior)| {
            let method_weight = |methods: &[tyrus_core::ast::BehaviorMethod]| {
                methods.iter().fold(0usize, |weight, method| {
                    weight
                        .saturating_add(std::mem::size_of::<tyrus_core::ast::BehaviorMethod>())
                        .saturating_add(method.name.len())
                        .saturating_add(
                            method
                                .params
                                .len()
                                .saturating_mul(std::mem::size_of::<tyrus_core::ast::Param>()),
                        )
                        .saturating_add(
                            method
                                .type_params
                                .len()
                                .saturating_mul(std::mem::size_of::<tyrus_core::ast::TypeParam>()),
                        )
                        .saturating_add(
                            method
                                .throws
                                .len()
                                .saturating_mul(std::mem::size_of::<tyrus_core::ast::Type>()),
                        )
                        .saturating_add(
                            method
                                .body
                                .len()
                                .saturating_mul(std::mem::size_of::<tyrus_core::ast::Stmt>()),
                        )
                })
            };
            total
                .saturating_add(name.len())
                .saturating_add(
                    behavior
                        .targets
                        .len()
                        .saturating_mul(std::mem::size_of::<tyrus_core::ast::Type>()),
                )
                .saturating_add(
                    behavior
                        .extends
                        .len()
                        .saturating_mul(std::mem::size_of::<tyrus_core::ast::Type>()),
                )
                .saturating_add(behavior.bindings.iter().map(String::len).sum::<usize>())
                .saturating_add(method_weight(&behavior.methods))
                .saturating_add(method_weight(&behavior.binding_methods))
        },
    );
    let lint_diagnostic_weight = analysis.lint_diagnostics.as_ref().map_or(0, |diagnostics| {
        diagnostics.iter().fold(
            diagnostics
                .len()
                .saturating_mul(std::mem::size_of::<tyrus_lint::LintDiagnostic>()),
            |total, diagnostic| {
                total
                    .saturating_add(diagnostic.code.len())
                    .saturating_add(diagnostic.message.len())
                    .saturating_add(diagnostic.help.as_ref().map_or(0, String::len))
                    .saturating_add(diagnostic.note.as_ref().map_or(0, String::len))
                    .saturating_add(diagnostic.fix.as_ref().map_or(0, |fix| {
                        std::mem::size_of::<tyrus_lint::LintFix>()
                            .saturating_add(fix.message.len())
                            .saturating_add(fix.replacement.len())
                    }))
            },
        )
    });
    estimated_document_analysis_weight(&analysis.analysis, source_len)
        .saturating_add(std::mem::size_of::<CachedAnalysis>())
        .saturating_add(import_behavior_weight)
        .saturating_add(lint_diagnostic_weight)
        .saturating_add(inlay_weight)
        .saturating_add(semantic_weight)
        .saturating_add(call_parameter_weight)
        .max(1024)
}

pub(crate) fn enforce_analysis_cache_limits(
    documents: &mut std::collections::HashMap<Url, DocumentState>,
) {
    loop {
        let cached_count = documents
            .values()
            .filter(|document| document.analysis.is_some())
            .count();
        let weight = documents.values().fold(0usize, |total, document| {
            total.saturating_add(document.analysis.as_ref().map_or(0, |analysis| {
                estimated_analysis_weight(analysis, document.text.len())
            }))
        });
        if cached_count <= MAX_CACHED_ANALYSES && weight <= MAX_CACHED_ANALYSIS_WEIGHT {
            return;
        }
        let Some(document) = documents
            .values_mut()
            .find(|document| document.analysis.is_some())
        else {
            return;
        };
        document.analysis = None;
    }
}

fn insert_cached_analysis(
    documents: &mut std::collections::HashMap<Url, DocumentState>,
    uri: Url,
    source: &str,
    version: Option<i32>,
    analysis: CachedAnalysis,
) {
    let Some(document) = documents.get_mut(&uri) else {
        return;
    };
    if document.text != source || Some(document.version) != version {
        return;
    }
    if estimated_analysis_weight(&analysis, source.len()) > MAX_CACHED_ANALYSIS_WEIGHT {
        return;
    }
    document.analysis = Some(analysis);
    enforce_analysis_cache_limits(documents);
}

pub(super) fn insert_cached_workspace_analysis(
    cache: &mut std::collections::HashMap<Url, (String, Arc<DocumentAnalysis>)>,
    uri: Url,
    source: &str,
    analysis: Arc<DocumentAnalysis>,
) {
    let entry_weight = estimated_document_analysis_weight(&analysis, source.len());
    if entry_weight > MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT {
        return;
    }
    cache.remove(&uri);
    let mut weight = cache.values().fold(0usize, |total, (source, analysis)| {
        total.saturating_add(estimated_document_analysis_weight(analysis, source.len()))
    });
    while cache.len() >= MAX_CACHED_ANALYSES
        || weight.saturating_add(entry_weight) > MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT
    {
        let Some(victim) = cache.keys().next().cloned() else {
            break;
        };
        if let Some((source, analysis)) = cache.remove(&victim) {
            weight =
                weight.saturating_sub(estimated_document_analysis_weight(&analysis, source.len()));
        }
    }
    cache.insert(uri, (source.to_string(), analysis));
}

pub(super) fn imported_db_model_metadata(
    program: &tyrus_core::ast::Program,
    name: &str,
    backend: Option<&tyrus_core::db::DatabaseBackend>,
) -> Option<tyrus_core::ast::DbModelMetadata> {
    let mut program = program.clone();
    tyrus_core::db::apply_backend_model_defaults(&mut program, backend);
    program.items.into_iter().find_map(|item| match item {
        tyrus_core::ast::Item::InterfaceDecl {
            name: item_name,
            db_model: Some(model),
            ..
        } if item_name == name => Some(model),
        _ => None,
    })
}

pub(super) fn register_implicit_db_error_fields(
    imported_db_models: &HashMap<String, tyrus_core::ast::DbModelMetadata>,
    import_interfaces: &mut HashMap<String, Vec<Field>>,
) {
    if imported_db_models.is_empty() {
        return;
    }
    import_interfaces
        .entry("DbError".to_string())
        .or_insert_with(tyrus_core::db::db_error_fields);
}

pub(super) fn import_source_range(
    source_text: &str,
    declaration: &std::ops::Range<usize>,
    module: &str,
) -> Option<std::ops::Range<usize>> {
    let tokens = tyrus_core::lexer::lex_spanned(source_text).ok()?;
    let declaration_token = tokens
        .iter()
        .position(|(_, range)| range.start <= declaration.start && declaration.start < range.end)?;
    tokens[declaration_token..]
        .iter()
        .take_while(|(token, _)| !matches!(token, tyrus_core::lexer::Token::Semicolon))
        .find_map(|(token, range)| match token {
            tyrus_core::lexer::Token::StringLit(value) if value == module => Some(range.clone()),
            _ => None,
        })
}

pub(super) fn attach_import_alias_related_information(
    diagnostic: &mut Diagnostic,
    uri: &Url,
    source_text: &str,
    analysis_diagnostic: &AnalysisDiagnostic,
) {
    if analysis_diagnostic.code != "E0432" {
        return;
    }
    let Some(specifier) = source_text
        .get(analysis_diagnostic.range.clone())
        .and_then(|value| value.strip_prefix('"'))
        .and_then(|value| value.strip_suffix('"'))
        .filter(|value| value.starts_with('#'))
    else {
        return;
    };
    let Ok(document) = uri.to_file_path() else {
        return;
    };
    let Some(root) = tyrus_core::project::find_project_root(&document) else {
        return;
    };
    let config_path = root.join("tyrus.json");
    let Ok(config_source) = fs::read_to_string(&config_path) else {
        return;
    };
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&config_source) else {
        return;
    };
    let Some(imports) = manifest
        .get("imports")
        .and_then(serde_json::Value::as_object)
    else {
        return;
    };
    let Some(alias) = imports
        .keys()
        .filter(|key| {
            specifier == key.as_str()
                || specifier
                    .strip_prefix(key.as_str())
                    .is_some_and(|subpath| subpath.starts_with('/'))
        })
        .max_by_key(|key| key.len())
    else {
        return;
    };
    let Ok(key) = serde_json::to_string(alias) else {
        return;
    };
    let Some(start) = config_source.find(&key).map(|offset| offset + 1) else {
        return;
    };
    let Ok(config_uri) = Url::from_file_path(config_path) else {
        return;
    };
    diagnostic
        .related_information
        .get_or_insert_with(Vec::new)
        .push(DiagnosticRelatedInformation {
            location: Location {
                uri: config_uri,
                range: byte_range_to_lsp(&config_source, start..start + alias.len()),
            },
            message: format!("import alias `{alias}` is declared here"),
        });
}

pub(super) fn function_throws_from_program(
    program: &tyrus_core::ast::Program,
    name: &str,
) -> Option<Vec<Type>> {
    let tyrus_core::ast::Item::FnDecl { params, throws, .. } = program.items.iter().find(|item| matches!(item, tyrus_core::ast::Item::FnDecl { name: item_name, .. } if item_name == name))? else {
        return None;
    };
    let mut effects = throws.clone();
    if params.iter().any(|param| !param.decorators.is_empty())
        && !effects
            .iter()
            .any(|ty| ty == &Type::Named("ValidationError".to_string()))
    {
        effects.push(Type::Named("ValidationError".to_string()));
    }
    Some(effects)
}

pub(super) fn is_entry_point_uri(uri: &Url) -> bool {
    uri.to_file_path()
        .is_ok_and(|path| tyrus_core::project::is_entry_module(&path))
}

pub(super) struct InitializationOptions {
    pub(super) format_enable: bool,
    pub(super) code_lens_quick_fixes_enable: bool,
    pub(super) diagnostic_debounce_ms: u64,
    pub(super) workspace_max_files: usize,
    pub(super) workspace_max_depth: usize,
    pub(super) workspace_exclude_directories: HashSet<String>,
}

impl InitializationOptions {
    pub(super) fn parse(options: &Option<serde_json::Value>) -> Self {
        let flag = |key: &str| {
            options
                .as_ref()
                .and_then(|options| options.get(key))
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true)
        };
        let bounded_limit = |key: &str, default: usize, maximum: usize| {
            options
                .as_ref()
                .and_then(|options| options.get(key))
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or(default)
                .clamp(1, maximum)
        };
        let mut workspace_exclude_directories = IGNORED_WORKSPACE_DIRECTORIES
            .iter()
            .map(|directory| (*directory).to_string())
            .collect::<HashSet<_>>();
        if let Some(directories) = options
            .as_ref()
            .and_then(|options| options.get("workspaceExcludeDirectories"))
            .and_then(serde_json::Value::as_array)
        {
            workspace_exclude_directories.extend(directories.iter().filter_map(|directory| {
                let directory = directory.as_str()?.trim();
                (!directory.is_empty()
                    && directory.len() <= 128
                    && directory != "."
                    && directory != ".."
                    && !directory.contains('/')
                    && !directory.contains('\\'))
                .then(|| directory.to_string())
            }));
        }
        Self {
            format_enable: flag("formatEnable"),
            code_lens_quick_fixes_enable: flag("codeLensQuickFixesEnable"),
            diagnostic_debounce_ms: options
                .as_ref()
                .and_then(|options| options.get("diagnosticDebounceMs"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(120)
                .min(1_000),
            workspace_max_files: bounded_limit("workspaceMaxFiles", MAX_WORKSPACE_FILES, 100_000),
            workspace_max_depth: bounded_limit("workspaceMaxDepth", MAX_WORKSPACE_SCAN_DEPTH, 256),
            workspace_exclude_directories,
        }
    }
}

pub(super) struct InterfaceInfo {
    pub name: String,
    pub fields: Vec<Field>,
    pub link: String,
    pub documentation: Option<DocComment>,
}

#[derive(Clone)]
pub(super) struct ObjectInterfaceCandidate {
    pub(super) name: String,
    pub(super) fields: Vec<Field>,
    pub(super) exported: bool,
    pub(super) uri: Url,
}

pub(super) struct CallSignature {
    pub(super) parameters: Vec<String>,
    pub(super) detail: Option<String>,
}

impl Backend {
    pub(super) fn new(client: Client) -> Self {
        Self {
            client,
            documents: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_analysis_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            import_dependencies: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_definitions_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_occurrences_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_exports_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_files_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_index_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            workspace_root_generations: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_generation_counter: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            workspace_index_semaphore: Arc::new(tokio::sync::Semaphore::new(
                WORKSPACE_INDEX_CONCURRENCY,
            )),
            workspace_scan_max_files: Arc::new(std::sync::atomic::AtomicUsize::new(
                MAX_WORKSPACE_FILES,
            )),
            workspace_scan_max_depth: Arc::new(std::sync::atomic::AtomicUsize::new(
                MAX_WORKSPACE_SCAN_DEPTH,
            )),
            workspace_scan_excluded_directories: Arc::new(RwLock::new(
                IGNORED_WORKSPACE_DIRECTORIES
                    .iter()
                    .map(|directory| (*directory).to_string())
                    .collect(),
            )),
            analysis_inflight: Arc::new(RwLock::new(std::collections::HashMap::new())),
            analysis_cancellation: Arc::new(RwLock::new(std::collections::HashMap::new())),
            diagnostic_cancellation: Arc::new(RwLock::new(std::collections::HashMap::new())),
            pending_diagnostics: Arc::new(RwLock::new(std::collections::HashMap::new())),
            diagnostic_task_semaphore: Arc::new(tokio::sync::Semaphore::new(
                MAX_PENDING_DIAGNOSTIC_TASKS,
            )),
            context_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            analysis_semaphore: Arc::new(tokio::sync::Semaphore::new(ANALYSIS_WORKER_LIMIT)),
            background_analysis_semaphore: Arc::new(tokio::sync::Semaphore::new(
                BACKGROUND_ANALYSIS_WORKER_LIMIT,
            )),
            diagnostic_debounce_ms: Arc::new(std::sync::atomic::AtomicU64::new(120)),
            formatting_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            quick_fix_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            format_config_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            lint_config_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            import_map_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            project_database_config_cache: Arc::new(std::sync::RwLock::new(
                std::collections::HashMap::new(),
            )),
            schema_file_watchers: Arc::new(tokio::sync::Mutex::new(
                std::collections::HashMap::new(),
            )),
            db_schema_cache: Arc::new(std::sync::Mutex::new(
                tyrus_core::db::DbSchemaCache::default(),
            )),
            db_schema_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            project_io_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            workspace_root: Arc::new(RwLock::new(None)),
            workspace_roots: Arc::new(RwLock::new(Vec::new())),
            workspace_roots_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            project_roots: Arc::new(RwLock::new(std::collections::HashMap::new())),
            watched_files_dynamic_registration: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            env_state: Arc::new(RwLock::new(None)),
            env_config: Arc::new(RwLock::new(None)),
        }
    }

    pub(super) async fn env_schema(&self) -> Option<tyrus_core::env::EnvSchema> {
        let wait_started = std::time::Instant::now();
        let state = self.env_state.read().await;
        trace_lsp_stage("env_state_lock_wait", wait_started);
        let hold_started = std::time::Instant::now();
        let schema = state.as_ref().map(|state| state.schema.clone());
        drop(state);
        trace_lsp_stage("env_state_lock_hold", hold_started);
        schema
    }

    pub(super) async fn is_env_document(&self, uri: &Url) -> bool {
        let wait_started = std::time::Instant::now();
        let config = self.env_config.read().await;
        trace_lsp_stage("env_config_lock_wait", wait_started);
        let hold_started = std::time::Instant::now();
        let is_env = config.as_ref().is_some_and(|config| &config.uri == uri);
        drop(config);
        trace_lsp_stage("env_config_lock_hold", hold_started);
        is_env
    }

    pub(super) async fn reload_env_from_buffer(&self, uri: &Url, source: &str) {
        let config_wait_started = std::time::Instant::now();
        let config_guard = self.env_config.read().await;
        trace_lsp_stage("env_config_lock_wait", config_wait_started);
        let config_hold_started = std::time::Instant::now();
        let config = config_guard.clone();
        drop(config_guard);
        trace_lsp_stage("env_config_lock_hold", config_hold_started);
        let Some(config) = config else {
            return;
        };
        let (vars, mut diagnostics) = tyrus_core::env::parse_env_source(source);
        diagnostics.extend(tyrus_core::env::check_env_schema(&vars));
        let Ok(file_path) = uri.to_file_path() else {
            return;
        };
        let schema = tyrus_core::env::EnvSchema {
            env_file: config.env_file.clone(),
            file_path,
            source: source.to_string(),
            vars,
        };
        if let Err(error) = tyrus_core::env::sync_env_example(&schema) {
            self.client
                .log_message(
                    MessageType::WARNING,
                    format!("could not write the .env.example mirror: {error}"),
                )
                .await;
        }
        let lsp_diagnostics = diagnostics
            .iter()
            .map(|diagnostic| diagnostic_to_lsp(uri, source, diagnostic))
            .collect::<Vec<_>>();
        let state_wait_started = std::time::Instant::now();
        let mut state = self.env_state.write().await;
        trace_lsp_stage("env_state_lock_wait", state_wait_started);
        let state_hold_started = std::time::Instant::now();
        *state = Some(EnvState {
            schema,
            env_uri: uri.clone(),
        });
        drop(state);
        trace_lsp_stage("env_state_lock_hold", state_hold_started);
        self.client
            .publish_diagnostics(uri.clone(), lsp_diagnostics, None)
            .await;
        self.reanalyze_open_documents().await;
    }

    pub(super) async fn reanalyze_open_documents(&self) {
        self.invalidate_analysis_cache().await;
        let mut document_uris = self
            .documents
            .read()
            .await
            .iter()
            .filter(|(uri, _)| is_tyrus_uri(uri))
            .map(|(uri, _)| uri.clone())
            .collect::<Vec<_>>()
            .into_iter();
        let mut tasks = tokio::task::JoinSet::new();
        for _ in 0..BACKGROUND_ANALYSIS_WORKER_LIMIT {
            let Some((uri, source, version)) =
                self.next_open_document_snapshot(&mut document_uris).await
            else {
                break;
            };
            let backend = self.clone();
            tasks.spawn(async move {
                backend.publish_analysis(uri, &source, Some(version)).await;
            });
        }
        while tasks.join_next().await.is_some() {
            let Some((uri, source, version)) =
                self.next_open_document_snapshot(&mut document_uris).await
            else {
                continue;
            };
            let backend = self.clone();
            tasks.spawn(async move {
                backend.publish_analysis(uri, &source, Some(version)).await;
            });
        }
    }

    async fn next_open_document_snapshot(
        &self,
        document_uris: &mut impl Iterator<Item = Url>,
    ) -> Option<(Url, String, i32)> {
        for uri in document_uris {
            let snapshot = {
                let documents = self.documents.read().await;
                documents
                    .get(&uri)
                    .map(|document| (document.text.clone(), document.version))
            };
            if let Some((source, version)) = snapshot {
                return Some((uri, source, version));
            }
        }
        None
    }

    pub(super) async fn reload_env(&self) {
        let state_wait_started = std::time::Instant::now();
        let state = self.env_state.read().await;
        trace_lsp_stage("env_state_lock_wait", state_wait_started);
        let state_hold_started = std::time::Instant::now();
        let previous_uri = state.as_ref().map(|state| state.env_uri.clone());
        drop(state);
        trace_lsp_stage("env_state_lock_hold", state_hold_started);
        let root = self.workspace_root.read().await.clone();

        let mut next: Option<EnvState> = None;
        let mut env_config: Option<EnvConfig> = None;
        let mut env_diagnostics: Vec<Diagnostic> = Vec::new();
        let mut config_diagnostics: Vec<Diagnostic> = Vec::new();
        let config_uri = root
            .as_ref()
            .and_then(|root| Url::from_file_path(root.join("tyrus.json")).ok());
        if let Some(root) = root {
            if let Ok(config) = tyrus_core::project::load_project(&root) {
                if let Some(env_file) = config
                    .security
                    .as_ref()
                    .and_then(|security| security.env_file.as_deref())
                {
                    if let Ok(uri) = Url::from_file_path(root.join(env_file)) {
                        env_config = Some(EnvConfig {
                            env_file: env_file.to_string(),
                            uri,
                        });
                    }
                }
                match tyrus_core::env::load_env_schema(&root, &config) {
                    Ok(Some((schema, diagnostics))) => {
                        if let Err(error) = tyrus_core::env::sync_env_example(&schema) {
                            self.client
                                .log_message(
                                    MessageType::WARNING,
                                    format!("could not write the .env.example mirror: {error}"),
                                )
                                .await;
                        }
                        if let Ok(env_uri) = Url::from_file_path(&schema.file_path) {
                            env_diagnostics = diagnostics
                                .iter()
                                .map(|diagnostic| {
                                    diagnostic_to_lsp(&env_uri, &schema.source, diagnostic)
                                })
                                .collect();
                            next = Some(EnvState { schema, env_uri });
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        if let Some(diagnostic) = env_file_missing_diagnostic(&root, &error) {
                            config_diagnostics.push(diagnostic);
                        }
                    }
                }
            }
        }

        let next_uri = next.as_ref().map(|state| state.env_uri.clone());
        let state_wait_started = std::time::Instant::now();
        let mut state = self.env_state.write().await;
        trace_lsp_stage("env_state_lock_wait", state_wait_started);
        let state_hold_started = std::time::Instant::now();
        *state = next;
        drop(state);
        trace_lsp_stage("env_state_lock_hold", state_hold_started);
        let config_wait_started = std::time::Instant::now();
        let mut config = self.env_config.write().await;
        trace_lsp_stage("env_config_lock_wait", config_wait_started);
        let config_hold_started = std::time::Instant::now();
        *config = env_config;
        drop(config);
        trace_lsp_stage("env_config_lock_hold", config_hold_started);
        if let Some(previous) = previous_uri.filter(|previous| Some(previous) != next_uri.as_ref())
        {
            self.client
                .publish_diagnostics(previous, Vec::new(), None)
                .await;
        }
        if let Some(env_uri) = next_uri {
            self.client
                .publish_diagnostics(env_uri, env_diagnostics, None)
                .await;
        }
        if let Some(config_uri) = config_uri {
            self.client
                .publish_diagnostics(config_uri, config_diagnostics, None)
                .await;
        }
    }

    pub(super) async fn source(&self, uri: &Url) -> Option<String> {
        if let Some(document) = self.documents.read().await.get(uri) {
            return Some(document.text.clone());
        }
        let path = uri.to_file_path().ok()?;
        let started = std::time::Instant::now();
        let source = fs::read_to_string(path).ok();
        trace_lsp_stage("document_source_filesystem_read", started);
        source
    }

    pub(super) async fn invalidate_analysis_cache(&self) {
        self.context_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        let mut cancellation = self.analysis_cancellation.write().await;
        for token in cancellation.values() {
            token.cancel();
        }
        cancellation.clear();
        drop(cancellation);
        let mut cancellation = self.diagnostic_cancellation.write().await;
        for token in cancellation.values() {
            token.cancel();
        }
        cancellation.clear();
        drop(cancellation);
        for document in self.documents.write().await.values_mut() {
            document.analysis = None;
        }
    }

    pub(super) async fn invalidate_analysis_cache_for(&self, uris: &HashSet<Url>) {
        let generation = self
            .context_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1;
        let mut cancellation = self.analysis_cancellation.write().await;
        cancellation.retain(|uri, token| {
            if uris.contains(uri) {
                token.cancel();
                false
            } else {
                true
            }
        });
        drop(cancellation);
        let mut cancellation = self.diagnostic_cancellation.write().await;
        cancellation.retain(|uri, token| {
            if uris.contains(uri) {
                token.cancel();
                false
            } else {
                true
            }
        });
        drop(cancellation);
        for (uri, document) in self.documents.write().await.iter_mut() {
            if uris.contains(uri) {
                document.analysis = None;
            } else if let Some(analysis) = document.analysis.as_mut() {
                analysis.context_generation = generation;
            }
        }
        self.analysis_inflight
            .write()
            .await
            .retain(|(uri, _, _, _), _| !uris.contains(uri));
    }

    pub(super) async fn cancel_document_analysis(&self, uri: &Url) {
        if let Some(token) = self.analysis_cancellation.write().await.remove(uri) {
            token.cancel();
        }
        if let Some(token) = self.diagnostic_cancellation.write().await.remove(uri) {
            token.cancel();
        }
    }

    pub(super) async fn invalidate_workspace_index(&self) {
        self.workspace_index_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        self.workspace_root_generations.write().await.clear();
        self.workspace_exports_cache.write().await.clear();
        self.workspace_definitions_cache.write().await.clear();
        self.workspace_files_cache.write().await.clear();
        self.workspace_occurrences_cache.write().await.clear();
    }

    pub(super) async fn invalidate_project_roots(&self) {
        self.workspace_roots_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        self.project_roots.write().await.clear();
    }

    pub(super) async fn detach_workspace_roots(&self, removed_roots: &HashSet<PathBuf>) {
        let contains_path = |path: &Path| removed_roots.iter().any(|root| path.starts_with(root));
        let mut evicted = 0usize;
        let mut generations = self.workspace_root_generations.write().await;
        let previous = generations.len();
        generations.retain(|root, _| !contains_path(root));
        evicted += previous - generations.len();
        drop(generations);
        let mut exports = self.workspace_exports_cache.write().await;
        let previous = exports.len();
        exports.retain(|root, _| !contains_path(root));
        evicted += previous - exports.len();
        drop(exports);
        let mut files = self.workspace_files_cache.write().await;
        let previous = files.len();
        files.retain(|root, _| !contains_path(root));
        evicted += previous - files.len();
        drop(files);
        let mut definitions = self.workspace_definitions_cache.write().await;
        let previous = definitions.len();
        definitions.retain(|(uri, _), entry| {
            !uri.to_file_path().is_ok_and(|path| contains_path(&path))
                && !entry.dependencies.iter().any(|dependency| {
                    dependency
                        .to_file_path()
                        .is_ok_and(|path| contains_path(&path))
                })
        });
        evicted += previous - definitions.len();
        drop(definitions);
        let mut occurrences = self.workspace_occurrences_cache.write().await;
        let previous = occurrences.len();
        occurrences.retain(|(uri, _, _), occurrences| {
            !removed_roots
                .iter()
                .any(|root| workspace_occurrence_cache_depends_on_root(uri, occurrences, root))
        });
        evicted += previous - occurrences.len();
        trace_lsp_count("workspace_detached_cache_entries", evicted);
    }

    pub(super) async fn invalidate_workspace_content_index(
        &self,
        changed_root: &Path,
        inventory_changed: bool,
    ) {
        let evicted_root = {
            let mut root_generations = self.workspace_root_generations.write().await;
            let evicted_root = if root_generations.len() >= MAX_CACHED_WORKSPACE_ROOTS
                && !root_generations.contains_key(changed_root)
            {
                let victim = root_generations.keys().min().cloned();
                if let Some(victim) = &victim {
                    root_generations.remove(victim);
                }
                victim
            } else {
                None
            };
            let root_generation = self
                .workspace_generation_counter
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
                + 1;
            root_generations.insert(changed_root.to_path_buf(), root_generation);
            evicted_root
        };
        if let Some(evicted_root) = evicted_root {
            self.workspace_exports_cache
                .write()
                .await
                .retain(|root, _| root != &evicted_root);
            self.workspace_files_cache
                .write()
                .await
                .retain(|root, _| root != &evicted_root);
            self.workspace_definitions_cache
                .write()
                .await
                .retain(|(uri, _), entry| {
                    !uri.to_file_path()
                        .is_ok_and(|path| path.starts_with(&evicted_root))
                        && !entry.dependencies.iter().any(|dependency| {
                            dependency
                                .to_file_path()
                                .is_ok_and(|path| path.starts_with(&evicted_root))
                        })
                });
            self.workspace_occurrences_cache
                .write()
                .await
                .retain(|(uri, _, _), occurrences| {
                    !workspace_occurrence_cache_depends_on_root(uri, occurrences, &evicted_root)
                });
        }
        self.workspace_exports_cache
            .write()
            .await
            .retain(|root, _| root != changed_root);
        self.workspace_definitions_cache
            .write()
            .await
            .retain(|(uri, _), entry| {
                !uri.to_file_path()
                    .is_ok_and(|path| path.starts_with(changed_root))
                    && !entry.dependencies.iter().any(|dependency| {
                        dependency
                            .to_file_path()
                            .is_ok_and(|path| path.starts_with(changed_root))
                    })
            });
        self.workspace_occurrences_cache
            .write()
            .await
            .retain(|(uri, _, _), occurrences| {
                !workspace_occurrence_cache_depends_on_root(uri, occurrences, changed_root)
            });
        let generation = self.workspace_index_generation_for(changed_root).await;
        let mut files_cache = self.workspace_files_cache.write().await;
        update_workspace_files_cache_for_root(
            &mut files_cache,
            changed_root,
            generation,
            inventory_changed,
        );
    }

    pub(super) async fn workspace_index_generation_for(&self, root: &Path) -> WorkspaceGeneration {
        let global = self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let root = self
            .workspace_root_generations
            .read()
            .await
            .get(root)
            .copied()
            .unwrap_or_default();
        WorkspaceGeneration { global, root }
    }

    pub(super) async fn begin_workspace_index_progress(
        &self,
        token: Option<ProgressToken>,
        file_count: usize,
    ) -> Option<ProgressToken> {
        let token = token.filter(|_| file_count >= WORKSPACE_PROGRESS_MIN_FILES)?;
        self.client
            .send_notification::<notification::Progress>(ProgressParams {
                token: token.clone(),
                value: ProgressParamsValue::WorkDone(WorkDoneProgress::Begin(
                    WorkDoneProgressBegin {
                        title: "Indexing Tyrus workspace".to_string(),
                        cancellable: Some(false),
                        message: Some(format!("Analyzing {file_count} files")),
                        percentage: None,
                    },
                )),
            })
            .await;
        Some(token)
    }

    pub(super) async fn end_workspace_index_progress(&self, token: Option<ProgressToken>) {
        let Some(token) = token else { return };
        self.client
            .send_notification::<notification::Progress>(ProgressParams {
                token,
                value: ProgressParamsValue::WorkDone(WorkDoneProgress::End(WorkDoneProgressEnd {
                    message: Some("Workspace index ready".to_string()),
                })),
            })
            .await;
    }

    pub(super) async fn workspace_files(
        &self,
        root: &Path,
        generation: WorkspaceGeneration,
    ) -> Vec<PathBuf> {
        let files_started = std::time::Instant::now();
        let cache_wait_started = std::time::Instant::now();
        let cache = self.workspace_files_cache.read().await;
        trace_lsp_stage("workspace_files_cache_lock_wait", cache_wait_started);
        let cache_hold_started = std::time::Instant::now();
        let cached = cache
            .get(root)
            .filter(|entry| entry.generation == generation)
            .map(|entry| entry.files.clone());
        drop(cache);
        trace_lsp_stage("workspace_files_cache_lock_hold", cache_hold_started);
        let (mut files, mut truncated) = if let Some(files) = cached {
            trace_lsp_event("workspace_files_cache_hit");
            (files, false)
        } else {
            let Ok(permit) = Arc::clone(&self.workspace_index_semaphore)
                .acquire_owned()
                .await
            else {
                return Vec::new();
            };
            let root_path = root.to_path_buf();
            let scan_root = root_path.clone();
            let max_files = self
                .workspace_scan_max_files
                .load(std::sync::atomic::Ordering::Acquire);
            let max_depth = self
                .workspace_scan_max_depth
                .load(std::sync::atomic::Ordering::Acquire);
            let excluded_directories = self
                .workspace_scan_excluded_directories
                .read()
                .await
                .clone();
            let (files, truncated) = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let mut files = Vec::new();
                let truncated = collect_tyrus_files_with_options(
                    &scan_root,
                    &mut files,
                    max_files,
                    max_depth,
                    &excluded_directories,
                    0,
                );
                (files, truncated)
            })
            .await
            .unwrap_or_default();
            let current_generation = self.workspace_index_generation_for(&root_path).await;
            let mut cache = self.workspace_files_cache.write().await;
            if current_generation == generation {
                evict_workspace_root_cache_entries(&mut cache, &root_path);
                let cached_paths = cache
                    .iter()
                    .filter(|(cached_root, _)| *cached_root != &root_path)
                    .fold(0usize, |total, (_, entry)| {
                        total.saturating_add(entry.files.len())
                    });
                if cached_paths.saturating_add(files.len()) <= MAX_CACHED_WORKSPACE_FILE_PATHS {
                    cache.insert(
                        root_path.clone(),
                        WorkspaceFilesCacheEntry {
                            generation,
                            files: files.clone(),
                        },
                    );
                }
            }
            trace_lsp_stage("workspace_files_build", files_started);
            (files, truncated)
        };
        let open_paths = self
            .documents
            .read()
            .await
            .keys()
            .filter_map(|uri| uri.to_file_path().ok())
            .collect::<Vec<_>>();
        let mut open_paths = open_paths;
        open_paths.sort();
        let mut seen_paths = files.iter().cloned().collect::<HashSet<_>>();
        let max_files = self
            .workspace_scan_max_files
            .load(std::sync::atomic::Ordering::Acquire);
        for path in open_paths {
            if !seen_paths.insert(path.clone()) {
                continue;
            }
            if files.len() >= max_files {
                truncated = true;
                break;
            }
            files.push(path);
        }
        if truncated {
            self.client
                .log_message(
                    MessageType::WARNING,
                    format!(
                        "Workspace indexing reached its limit of {} Tyr files or depth {}; some workspace-wide results may omit files.",
                        self.workspace_scan_max_files.load(std::sync::atomic::Ordering::Acquire),
                        self.workspace_scan_max_depth.load(std::sync::atomic::Ordering::Acquire)
                    ),
                )
                .await;
        }
        files
    }

    pub(super) async fn document_version(&self, uri: &Url) -> Option<i32> {
        let lock_started = std::time::Instant::now();
        let documents = self.documents.read().await;
        trace_lsp_stage("document_version_lock_wait", lock_started);
        let lock_hold_started = std::time::Instant::now();
        let version = documents.get(uri).map(|document| document.version);
        drop(documents);
        trace_lsp_stage("document_version_lock_hold", lock_hold_started);
        version
    }

    pub(super) async fn remove_import_dependencies(&self, importer: &Url) {
        let mut dependencies = self.import_dependencies.write().await;
        dependencies.retain(|_, dependents| {
            dependents.remove(importer);
            !dependents.is_empty()
        });
    }

    pub(super) async fn replace_import_dependency_graph(
        &self,
        updates: HashMap<Url, HashSet<Url>>,
    ) {
        let mut dependencies = self.import_dependencies.write().await;
        let importers = updates.keys().cloned().collect::<HashSet<_>>();
        dependencies.retain(|_, dependents| {
            dependents.retain(|importer| !importers.contains(importer));
            !dependents.is_empty()
        });
        for (importer, targets) in updates {
            for target in targets {
                dependencies
                    .entry(target)
                    .or_default()
                    .insert(importer.clone());
            }
        }
    }

    pub(super) async fn import_dependents(&self, changed: &[Url]) -> HashSet<Url> {
        let dependencies = self.import_dependencies.read().await;
        let mut pending = changed
            .iter()
            .filter_map(|uri| {
                uri.to_file_path()
                    .ok()
                    .and_then(|path| normalized_file_uri(&path))
            })
            .collect::<std::collections::VecDeque<_>>();
        let mut visited = HashSet::new();
        let mut result = HashSet::new();
        while let Some(target) = pending.pop_front() {
            if !visited.insert(target.clone()) {
                continue;
            }
            if let Some(dependents) = dependencies.get(&target) {
                for dependent in dependents {
                    if result.insert(dependent.clone()) {
                        if let Ok(path) = dependent.to_file_path()
                            && let Some(uri) = normalized_file_uri(&path)
                        {
                            pending.push_back(uri);
                        }
                    }
                }
            }
        }
        result
    }

    pub(super) async fn import_dependents_in_roots(
        &self,
        roots: &HashSet<PathBuf>,
    ) -> HashSet<Url> {
        let dependencies = self.import_dependencies.read().await;
        dependencies
            .iter()
            .filter(|(target, _)| {
                target
                    .to_file_path()
                    .ok()
                    .is_some_and(|path| roots.iter().any(|root| path.starts_with(root)))
            })
            .flat_map(|(_, dependents)| dependents.iter().cloned())
            .collect()
    }

    pub(super) async fn analysis_for(&self, uri: &Url, source: &str) -> Arc<DocumentAnalysis> {
        for attempt in 0..3 {
            let analysis = self.analysis_for_snapshot(uri, source).await;
            if !analysis_is_cancelled(&analysis) {
                return analysis;
            }
            let version = self.document_version(uri).await;
            let document_is_current = self.document_matches(uri, source, version).await;
            if !analysis_retry_allowed(&analysis, document_is_current, attempt) {
                return analysis;
            }
            trace_lsp_event("analysis_retry_after_invalidation");
        }
        Arc::new(DocumentAnalysis::default())
    }

    async fn analysis_for_snapshot(&self, uri: &Url, source: &str) -> Arc<DocumentAnalysis> {
        let analysis_started = std::time::Instant::now();
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis_cache_lock_started = std::time::Instant::now();
        let documents = self.documents.read().await;
        trace_lsp_stage("analysis_cache_lock_wait", analysis_cache_lock_started);
        let analysis_cache_lock_hold_started = std::time::Instant::now();
        let cached = documents
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
            .cloned();
        drop(documents);
        trace_lsp_stage("analysis_cache_lock_hold", analysis_cache_lock_hold_started);
        if let Some(cached) = cached
            && self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            trace_lsp_stage("analysis_cache_hit", analysis_started);
            return Arc::clone(&cached.analysis);
        }
        let key = (uri.clone(), version, context_generation, source.to_string());
        let inflight_lock_started = std::time::Instant::now();
        let (inflight, registered) = {
            let mut tasks = self.analysis_inflight.write().await;
            tasks.retain(|_, cell| cell.get().is_none());
            if let Some(cell) = tasks.get(&key) {
                (Arc::clone(cell), true)
            } else {
                let cell = Arc::new(tokio::sync::OnceCell::new());
                let registered = tasks.len() < 256;
                if registered {
                    tasks.insert(key.clone(), Arc::clone(&cell));
                }
                (cell, registered)
            }
        };
        trace_lsp_stage("analysis_inflight_lock_wait", inflight_lock_started);
        let analysis = inflight
            .get_or_init(|| async {
                trace_lsp_event("analysis_computation");
                let cancellation = Arc::new(CancellationSignal::new());
                let mut cancellation_on_drop = CancellationOnDrop::new(Arc::clone(&cancellation));
                if let Some(previous) = self
                    .analysis_cancellation
                    .write()
                    .await
                    .insert(uri.clone(), Arc::clone(&cancellation))
                {
                    previous.cancel();
                }
                let (analysis, import_behaviors) = self
                    .analyze_document(
                        uri,
                        source,
                        version,
                        context_generation,
                        Arc::clone(&cancellation),
                    )
                    .await;
                let mut running = self.analysis_cancellation.write().await;
                if running
                    .get(uri)
                    .is_some_and(|current| Arc::ptr_eq(current, &cancellation))
                {
                    running.remove(uri);
                }
                drop(running);
                if cancellation.is_cancelled() {
                    cancellation_on_drop.disarm();
                    trace_lsp_event("analysis_cancelled_before_cache");
                    return Arc::new(DocumentAnalysis::default());
                }
                trace_lsp_stage("semantic_analysis", analysis_started);
                let analysis = Arc::new(analysis);
                if self.document_matches(uri, source, version).await
                    && self
                        .context_generation
                        .load(std::sync::atomic::Ordering::Acquire)
                        == context_generation
                {
                    let mut cache = self.documents.write().await;
                    if self
                        .context_generation
                        .load(std::sync::atomic::Ordering::Acquire)
                        == context_generation
                    {
                        insert_cached_analysis(
                            &mut cache,
                            uri.clone(),
                            source,
                            version,
                            CachedAnalysis {
                                context_generation,
                                analysis: Arc::clone(&analysis),
                                line_index: Arc::new(LineIndex::new(source)),
                                import_behaviors: Arc::new(import_behaviors),
                                lint_diagnostics: None,
                                semantic_tokens: None,
                                call_parameters: std::collections::HashMap::new(),
                                inlay_hints: std::collections::HashMap::new(),
                            },
                        );
                    }
                }
                cancellation_on_drop.disarm();
                analysis
            })
            .await
            .clone();
        if registered {
            let mut tasks = self.analysis_inflight.write().await;
            if tasks
                .get(&key)
                .is_some_and(|current| Arc::ptr_eq(current, &inflight))
            {
                tasks.remove(&key);
            }
        }
        analysis
    }

    pub(super) async fn line_index_for(&self, uri: &Url, source: &str) -> Arc<LineIndex> {
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cached = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
            .map(|cached| Arc::clone(&cached.line_index));
        if let Some(cached) = cached
            && self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            return cached;
        }
        Arc::new(LineIndex::new(source))
    }

    pub(super) async fn import_behaviors_for(
        &self,
        uri: &Url,
        source: &str,
    ) -> Option<Arc<HashMap<String, tyrus_core::ast::BehaviorInterfaceInfo>>> {
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let behaviors = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
            .map(|cached| Arc::clone(&cached.import_behaviors));
        if self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            behaviors
        } else {
            None
        }
    }

    pub(super) async fn cached_lint_diagnostics(
        &self,
        uri: &Url,
        source: &str,
    ) -> Option<Arc<Vec<tyrus_lint::LintDiagnostic>>> {
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cached = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
            .and_then(|cached| cached.lint_diagnostics.as_ref().map(Arc::clone));
        if self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            cached
        } else {
            None
        }
    }

    pub(super) async fn cached_semantic_tokens(
        &self,
        uri: &Url,
        source: &str,
    ) -> Option<Arc<Vec<SemanticToken>>> {
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let tokens = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
            .and_then(|cached| cached.semantic_tokens.as_ref().map(Arc::clone));
        if self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            tokens
        } else {
            None
        }
    }

    pub(super) async fn store_semantic_tokens(
        &self,
        uri: &Url,
        source: &str,
        tokens: Arc<Vec<SemanticToken>>,
    ) {
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        if !self.document_matches(uri, source, version).await {
            return;
        }
        let mut cache = self.documents.write().await;
        if self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire)
            == context_generation
            && let Some(cached) = cache.get_mut(uri).and_then(|document| {
                document.cached_analysis_mut(source, version, context_generation)
            })
        {
            cached.semantic_tokens = Some(tokens);
        }
    }

    pub(super) async fn lint_diagnostics_for(
        &self,
        uri: &Url,
        source: &str,
    ) -> Vec<tyrus_lint::LintDiagnostic> {
        if let Some(cached) = self.cached_lint_diagnostics(uri, source).await {
            trace_lsp_event("lint_cache_hit");
            return cached.as_ref().clone();
        }
        trace_lsp_event("lint_computation");
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis = self.analysis_for(uri, source).await;
        let config = self.lint_config_for(uri).await;
        let diagnostics = Arc::new(tyrus_lint::lint_rules_source_with_analysis(
            source, &analysis, &config,
        ));
        let version = self.document_version(uri).await;
        if self.document_matches(uri, source, version).await {
            let mut cache = self.documents.write().await;
            if self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
                && let Some(cached) = cache.get_mut(uri).and_then(|document| {
                    document.cached_analysis_mut(source, version, context_generation)
                })
            {
                cached.lint_diagnostics = Some(Arc::clone(&diagnostics));
            }
        }
        diagnostics.as_ref().clone()
    }

    pub(super) async fn document_matches(
        &self,
        uri: &Url,
        source: &str,
        version: Option<i32>,
    ) -> bool {
        document_snapshot::document_matches(self, uri, source, version).await
    }

    pub(super) async fn current_document_matches(&self, uri: &Url, source: &str) -> bool {
        let version = self.document_version(uri).await;
        self.document_matches(uri, source, version).await
    }

    pub(super) async fn db_schema_for_uri(
        &self,
        uri: &Url,
    ) -> std::result::Result<Arc<tyrus_core::db::DbSchemaSnapshot>, String> {
        let schema_started = std::time::Instant::now();
        let root = self
            .project_root_for(uri)
            .await
            .ok_or_else(|| "project root is unavailable".to_string())?;
        let config = self
            .project_database_config_for_root(&root)
            .await?
            .ok_or_else(|| "configure `database` in tyrus.json".to_string())?;
        let Ok(permit) = Arc::clone(&self.db_schema_semaphore).acquire_owned().await else {
            return Err("database schema worker is unavailable".to_string());
        };
        let cache = Arc::clone(&self.db_schema_cache);
        let result = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            cache
                .lock()
                .map_err(|_| "database schema cache is unavailable".to_string())?
                .load_configured(&root, &config)
        })
        .await
        .map_err(|_| "database schema worker failed".to_string())?;
        trace_lsp_stage("database_schema_cache", schema_started);
        result
    }

    pub(super) async fn db_backend_for_uri(
        &self,
        uri: &Url,
    ) -> std::result::Result<tyrus_core::db::DatabaseBackend, String> {
        let root = self
            .project_root_for(uri)
            .await
            .ok_or_else(|| "project root is unavailable".to_string())?;
        self.project_database_config_for_root(&root)
            .await?
            .map(|config| config.backend)
            .ok_or_else(|| "configure `database` in tyrus.json".to_string())
    }

    async fn project_database_config_for_root(
        &self,
        root: &Path,
    ) -> std::result::Result<Option<tyrus_core::db::DatabaseConfig>, String> {
        let config_started = std::time::Instant::now();
        let config_path = root.join("tyrus.json");
        let metadata = tokio::fs::metadata(&config_path).await.ok();
        let modified = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok());
        let len = metadata.as_ref().map_or(0, std::fs::Metadata::len);
        let cached_config = self
            .project_database_config_cache
            .read()
            .ok()
            .as_ref()
            .and_then(|cache| cache.get(root))
            .filter(|entry| entry.modified == modified && entry.len == len)
            .map(|entry| entry.config.clone());
        if let Some(config) = cached_config {
            trace_lsp_stage("project_database_config_cache", config_started);
            self.configure_schema_file_watcher(root, config.as_ref().ok().and_then(Option::as_ref))
                .await;
            return config;
        }
        let config_load_started = std::time::Instant::now();
        let Ok(permit) = Arc::clone(&self.project_io_semaphore).acquire_owned().await else {
            return Err("project configuration worker is unavailable".to_string());
        };
        let root = root.to_path_buf();
        let root_for_load = root.clone();
        let root_for_cache = root.clone();
        let config_cache = Arc::clone(&self.project_database_config_cache);
        let config = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let config =
                tyrus_core::project::load_project(&root_for_load).map(|project| project.database);
            let entry_weight = estimated_config_cache_entry_weight(&root_for_cache, len);
            if config.is_ok() && entry_weight <= MAX_CACHED_CONFIG_ENTRY_WEIGHT {
                if let Ok(mut cache) = config_cache.write() {
                    evict_config_cache_entries(
                        &mut cache,
                        &root_for_cache,
                        entry_weight,
                        |path, entry| estimated_config_cache_entry_weight(path, entry.len),
                    );
                    cache.insert(
                        root_for_cache,
                        ProjectDatabaseConfigCacheEntry {
                            modified,
                            len,
                            config: config.clone(),
                        },
                    );
                }
            }
            config
        })
        .await
        .map_err(|_| "project configuration worker failed".to_string())?;
        trace_lsp_event(if config.is_ok() {
            "project_database_config_valid"
        } else {
            "project_database_config_invalid"
        });
        trace_lsp_stage("project_database_config_load", config_load_started);
        trace_lsp_stage("project_database_config_cache", config_started);
        self.configure_schema_file_watcher(&root, config.as_ref().ok().and_then(Option::as_ref))
            .await;
        config
    }

    async fn configure_schema_file_watcher(
        &self,
        root: &Path,
        config: Option<&tyrus_core::db::DatabaseConfig>,
    ) {
        if !self
            .watched_files_dynamic_registration
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return;
        }
        let root = root.to_path_buf();
        let Some(root_uri) = Url::from_directory_path(&root).ok() else {
            trace_lsp_event("database_schema_watcher_invalid_root");
            return;
        };
        let next_schema = config.map(|config| config.schema.clone());
        trace_lsp_event(if next_schema.is_some() {
            "database_schema_watcher_configured"
        } else {
            "database_schema_watcher_unconfigured"
        });
        let next_path = next_schema.as_ref().map(|schema| root.join(schema));
        let (previous, next) = {
            let mut watchers = self.schema_file_watchers.lock().await;
            let current = watchers.get(&root).cloned();
            if current.as_ref().map(|(path, _)| path) == next_path.as_ref() {
                trace_lsp_event("database_schema_watcher_unchanged");
                return;
            }
            let mut previous = watchers.remove(&root).into_iter().collect::<Vec<_>>();
            let next = next_schema.zip(next_path).map(|(schema, path)| {
                if watchers.len() >= MAX_SCHEMA_FILE_WATCHERS
                    && let Some(evicted_root) = watchers.keys().next().cloned()
                    && let Some(evicted) = watchers.remove(&evicted_root)
                {
                    previous.push(evicted);
                }
                let registration_id = format!(
                    "tyrus.database-schema.{}",
                    NEXT_SCHEMA_WATCHER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                );
                watchers.insert(root.clone(), (path, registration_id.clone()));
                (schema, registration_id)
            });
            (previous, next)
        };
        let client = self.client.clone();
        let watchers = Arc::clone(&self.schema_file_watchers);
        tokio::spawn(async move {
            for (_, registration_id) in previous {
                let _ = client
                    .unregister_capability(vec![Unregistration {
                        id: registration_id,
                        method: "workspace/didChangeWatchedFiles".to_string(),
                    }])
                    .await;
            }
            let Some((schema, registration_id)) = next else {
                return;
            };
            let registration = Registration {
                id: registration_id.clone(),
                method: "workspace/didChangeWatchedFiles".to_string(),
                register_options: serde_json::to_value(DidChangeWatchedFilesRegistrationOptions {
                    watchers: vec![FileSystemWatcher {
                        glob_pattern: GlobPattern::Relative(RelativePattern {
                            base_uri: OneOf::Right(root_uri),
                            pattern: schema.replace('\\', "/"),
                        }),
                        kind: Some(WatchKind::Create | WatchKind::Change | WatchKind::Delete),
                    }],
                })
                .ok(),
            };
            if let Err(error) = client.register_capability(vec![registration]).await {
                trace_lsp_event("database_schema_watcher_registration_failed");
                let mut watchers = watchers.lock().await;
                if watchers
                    .get(&root)
                    .is_some_and(|(_, current_id)| current_id == &registration_id)
                {
                    watchers.remove(&root);
                }
                drop(watchers);
                client
                    .log_message(
                        MessageType::WARNING,
                        format!("Could not register database schema watcher: {error}"),
                    )
                    .await;
            } else {
                trace_lsp_event("database_schema_watcher_registered");
                let is_current = watchers
                    .lock()
                    .await
                    .get(&root)
                    .is_some_and(|(_, current_id)| current_id == &registration_id);
                if !is_current {
                    let _ = client
                        .unregister_capability(vec![Unregistration {
                            id: registration_id,
                            method: "workspace/didChangeWatchedFiles".to_string(),
                        }])
                        .await;
                }
            }
        });
    }

    pub(super) async fn import_map_for_root(
        &self,
        root: &Path,
    ) -> std::result::Result<tyrus_core::project::ImportMap, String> {
        let import_map_started = std::time::Instant::now();
        let config_path = root.join("tyrus.json");
        let metadata = tokio::fs::metadata(&config_path).await.ok();
        let modified = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok());
        let len = metadata.as_ref().map_or(0, std::fs::Metadata::len);
        if let Some(import_map) = self
            .import_map_cache
            .read()
            .ok()
            .as_ref()
            .and_then(|cache| cache.get(root))
            .filter(|entry| entry.modified == modified && entry.len == len)
            .map(|entry| entry.import_map.clone())
        {
            trace_lsp_stage("import_map_cache", import_map_started);
            return import_map;
        }
        let import_map_load_started = std::time::Instant::now();
        let Ok(permit) = Arc::clone(&self.project_io_semaphore).acquire_owned().await else {
            return Err("project import map worker is unavailable".to_string());
        };
        let root = root.to_path_buf();
        let import_map_cache = Arc::clone(&self.import_map_cache);
        let import_map = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let import_map = tyrus_core::project::ImportMap::load(&root);
            let entry_weight = estimated_config_cache_entry_weight(&root, len);
            if import_map.is_ok() && entry_weight <= MAX_CACHED_CONFIG_ENTRY_WEIGHT {
                if let Ok(mut cache) = import_map_cache.write() {
                    evict_config_cache_entries(&mut cache, &root, entry_weight, |path, entry| {
                        estimated_config_cache_entry_weight(path, entry.len)
                    });
                    cache.insert(
                        root,
                        ImportMapCacheEntry {
                            modified,
                            len,
                            import_map: import_map.clone(),
                        },
                    );
                }
            }
            import_map
        })
        .await
        .map_err(|_| "project import map worker failed".to_string())?;
        trace_lsp_stage("import_map_load", import_map_load_started);
        trace_lsp_stage("import_map_cache", import_map_started);
        import_map
    }

    pub(super) async fn publish_analysis(&self, uri: Url, source: &str, version: Option<i32>) {
        let publication_started = std::time::Instant::now();
        let current_version = self.document_version(&uri).await;
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
        {
            return;
        }
        let cancellation = Arc::new(CancellationSignal::new());
        if let Some(previous) = self
            .diagnostic_cancellation
            .write()
            .await
            .insert(uri.clone(), Arc::clone(&cancellation))
        {
            previous.cancel();
        }
        let background_queue_started = std::time::Instant::now();
        let Some(_background_permit) = acquire_cancellable_permit(
            Arc::clone(&self.background_analysis_semaphore),
            Arc::clone(&cancellation),
        )
        .await
        else {
            return;
        };
        trace_lsp_stage("background_analysis_queue", background_queue_started);
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis = self.analysis_for(&uri, source).await;
        let current_version = self.document_version(&uri).await;
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
            || cancellation.is_cancelled()
        {
            return;
        }
        let import_behaviors = self
            .import_behaviors_for(&uri, source)
            .await
            .map(|behaviors| behaviors.as_ref().clone())
            .unwrap_or_default();
        let diagnostic_conversion_started = std::time::Instant::now();
        let mut diagnostics = analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| !is_lint_owned_analysis_diagnostic(diagnostic))
            .map(|diagnostic| {
                let mut lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
                attach_import_alias_related_information(
                    &mut lsp_diagnostic,
                    &uri,
                    source,
                    diagnostic,
                );
                lsp_diagnostic
            })
            .collect::<Vec<_>>();
        trace_lsp_stage(
            "analysis_diagnostics_conversion",
            diagnostic_conversion_started,
        );
        let lint_config = self.lint_config_for(&uri).await;
        let lint_source = source.to_string();
        let lint_analysis = Arc::clone(&analysis);
        let lint_started = std::time::Instant::now();
        let lint_worker_queue_started = std::time::Instant::now();
        if cancellation.is_cancelled()
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
        {
            return;
        }
        let Some(permit) = acquire_cancellable_permit(
            Arc::clone(&self.analysis_semaphore),
            Arc::clone(&cancellation),
        )
        .await
        else {
            return;
        };
        trace_lsp_stage("lint_worker_queue", lint_worker_queue_started);
        let lint_cancellation = Arc::clone(&cancellation.cancelled);
        let lint_diagnostics = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            tyrus_lint::lint_rules_source_with_analysis_cancellable(
                &lint_source,
                &lint_analysis,
                &lint_config,
                lint_cancellation,
            )
        })
        .await
        .unwrap_or(None);
        let Some(lint_diagnostics) = lint_diagnostics else {
            return;
        };
        let lint_diagnostics = Arc::new(lint_diagnostics);
        trace_lsp_stage("lint", lint_started);
        let lint_conversion_started = std::time::Instant::now();
        diagnostics.extend(
            lint_diagnostics
                .iter()
                .map(|diagnostic| lint_diagnostic_to_lsp(source, diagnostic)),
        );
        trace_lsp_stage("lint_diagnostics_conversion", lint_conversion_started);
        let current_version = self.document_version(&uri).await;
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
            || cancellation.is_cancelled()
        {
            return;
        }
        let line_index = self.line_index_for(&uri, source).await;
        let published_diagnostics = diagnostics.clone();
        let diagnostics_lock_wait_started = std::time::Instant::now();
        let mut cache = self.documents.write().await;
        trace_lsp_stage("diagnostics_cache_lock_wait", diagnostics_lock_wait_started);
        let diagnostics_lock_hold_started = std::time::Instant::now();
        if self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire)
            != context_generation
            || cancellation.is_cancelled()
        {
            drop(cache);
            trace_lsp_stage("diagnostics_cache_lock_hold", diagnostics_lock_hold_started);
            return;
        }
        if !cache.get(&uri).is_some_and(|document| {
            document.text == source && Some(document.version) == current_version
        }) {
            drop(cache);
            trace_lsp_stage("diagnostics_cache_lock_hold", diagnostics_lock_hold_started);
            return;
        }
        insert_cached_analysis(
            &mut cache,
            uri.clone(),
            source,
            current_version,
            CachedAnalysis {
                context_generation,
                analysis,
                line_index,
                import_behaviors: Arc::new(import_behaviors),
                lint_diagnostics: Some(lint_diagnostics),
                semantic_tokens: None,
                call_parameters: std::collections::HashMap::new(),
                inlay_hints: std::collections::HashMap::new(),
            },
        );
        if let Some(document) = cache.get_mut(&uri)
            && document.text == source
            && Some(document.version) == current_version
        {
            document.published_diagnostics = published_diagnostics;
        }
        drop(cache);
        trace_lsp_stage("diagnostics_cache_lock_hold", diagnostics_lock_hold_started);
        if cancellation.is_cancelled()
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
        {
            return;
        }
        self.client
            .publish_diagnostics(uri, diagnostics, version)
            .await;
        trace_lsp_stage("diagnostics_publication", publication_started);
    }

    pub(super) async fn lint_config_for(&self, uri: &Url) -> tyrus_lint::LintConfig {
        let workspace_root = self.workspace_root.read().await.clone();
        let directory = self
            .project_root_for(uri)
            .await
            .or(workspace_root)
            .or_else(|| {
                uri.to_file_path()
                    .ok()
                    .and_then(|path| path.parent().map(Path::to_path_buf))
            });
        let Some(directory) = directory else {
            return tyrus_lint::LintConfig::default();
        };
        let config_path = directory.join("tyrus-lint.json");
        let metadata = tokio::fs::metadata(&config_path).await.ok();
        let modified = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok());
        let len = metadata.as_ref().map_or(0, std::fs::Metadata::len);
        if let Some(config) = self
            .lint_config_cache
            .read()
            .ok()
            .as_ref()
            .and_then(|cache| cache.get(&config_path))
            .filter(|entry| entry.modified == modified && entry.len == len)
            .map(|entry| entry.config.clone())
        {
            return config;
        }
        let Ok(permit) = Arc::clone(&self.project_io_semaphore).acquire_owned().await else {
            return tyrus_lint::LintConfig::default();
        };
        let directory = directory.to_path_buf();
        let cache = Arc::clone(&self.lint_config_cache);
        let cache_path = config_path.clone();
        let loaded = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let loaded = tyrus_lint::LintConfig::load(&directory);
            if let Ok(config) = &loaded
                && let Ok(mut cache) = cache.write()
                && estimated_config_cache_entry_weight(&cache_path, len)
                    <= MAX_CACHED_CONFIG_ENTRY_WEIGHT
            {
                let entry_weight = estimated_config_cache_entry_weight(&cache_path, len);
                evict_config_cache_entries(&mut cache, &cache_path, entry_weight, |path, entry| {
                    estimated_config_cache_entry_weight(path, entry.len)
                });
                cache.insert(
                    cache_path,
                    LintConfigCacheEntry {
                        modified,
                        len,
                        config: (*config).clone(),
                    },
                );
            }
            loaded
        })
        .await;
        match loaded {
            Ok(Ok(config)) => config,
            Ok(Err(error)) => {
                self.client
                    .log_message(
                        MessageType::WARNING,
                        format!("{error}; using default lint configuration"),
                    )
                    .await;
                tyrus_lint::LintConfig::default()
            }
            Err(error) => {
                self.client
                    .log_message(
                        MessageType::WARNING,
                        format!("Could not load lint configuration: {error}; using default lint configuration"),
                    )
                    .await;
                tyrus_lint::LintConfig::default()
            }
        }
    }

    pub(super) async fn call_parameter_names(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
    ) -> Option<Vec<String>> {
        if let Some(parameters) = self
            .documents
            .read()
            .await
            .get(document_uri)
            .and_then(|document| document.analysis.as_ref())
            .filter(|cached| std::ptr::eq(cached.analysis.as_ref(), analysis))
            .and_then(|cached| cached.call_parameters.get(callee))
        {
            return parameters.clone();
        }
        let parameters = self
            .call_signature(document_uri, analysis, callee)
            .await
            .map(|signature| signature.parameters);
        let mut documents = self.documents.write().await;
        if let Some(cached) = documents
            .get_mut(document_uri)
            .and_then(|document| document.analysis.as_mut())
            .filter(|cached| std::ptr::eq(cached.analysis.as_ref(), analysis))
        {
            cache_call_parameters(
                &mut cached.call_parameters,
                callee.to_string(),
                parameters.clone(),
            );
        }
        parameters
    }

    pub(super) async fn call_signature(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
    ) -> Option<CallSignature> {
        self.call_signature_with_receiver(document_uri, analysis, callee, None)
            .await
    }

    pub(super) async fn call_signature_with_receiver(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
        receiver: Option<&str>,
    ) -> Option<CallSignature> {
        if let Some(signature) = receiver
            .and_then(|receiver| receiver_semantic_type(analysis, receiver))
            .and_then(|ty| tasks_instance_call_signature(&ty, callee))
        {
            return Some(signature);
        }
        if let Some(signature) = receiver
            .and_then(|receiver| receiver_semantic_type(analysis, receiver))
            .and_then(|ty| automatic_data_call_signature(&ty, callee))
        {
            return Some(signature);
        }
        if let Some(signature) = receiver
            .and_then(|receiver| automatic_data_static_call_signature(analysis, receiver, callee))
        {
            return Some(signature);
        }
        if analysis.symbol_named(callee).is_none() {
            if let Some(signature) = global_builtin_call_signature(callee) {
                return Some(signature);
            }
        }
        if let Some(signature) = native_promise_call_signature(callee) {
            return Some(signature);
        }
        if let Some(signature) = native_crypto_call_signature(analysis, callee) {
            return Some(signature);
        }
        let symbol = analysis.symbol_named(callee)?;
        if symbol.kind != SymbolKind::Import {
            return (symbol.kind == SymbolKind::Function).then(|| CallSignature {
                parameters: parameter_names(symbol),
                detail: Some(symbol.ty.clone()),
            });
        }

        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        if let Some(parameters) = symbol
            .import_source
            .as_deref()
            .and_then(|module| native_parameter_names(module, imported))
        {
            return Some(CallSignature {
                parameters,
                detail: symbol
                    .import_source
                    .as_deref()
                    .and_then(|module| native_import_detail(module, imported))
                    .map(str::to_string),
            });
        }
        let location = self.imported_definition(document_uri, symbol).await?;
        let target_source = self.source(&location.uri).await?;
        self.workspace_analysis_for(&location.uri, &target_source)
            .await
            .symbol_named(imported)
            .filter(|target| target.kind == SymbolKind::Function)
            .map(|target| CallSignature {
                parameters: parameter_names(target),
                detail: Some(target.ty.clone()),
            })
    }

    pub(super) async fn acquire_diagnostic_task_permit(
        &self,
    ) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let started = std::time::Instant::now();
        let permit = self
            .diagnostic_task_semaphore
            .clone()
            .acquire_owned()
            .await
            .ok();
        trace_lsp_stage("diagnostic_queue_wait", started);
        permit
    }
}

pub(super) fn global_builtin_call_signature(callee: &str) -> Option<CallSignature> {
    match callee {
        "parseDecimal" => Some(CallSignature {
            parameters: vec!["text".to_string()],
            detail: Some("(text: string) => decimal?".to_string()),
        }),
        "isNaN" => Some(CallSignature {
            parameters: vec!["value".to_string()],
            detail: Some("(value: f32 | f64 | f128) => boolean".to_string()),
        }),
        _ => None,
    }
}

pub(super) fn native_crypto_call_signature(
    analysis: &DocumentAnalysis,
    callee: &str,
) -> Option<CallSignature> {
    let (receiver, rest) = callee.split_once('.')?;
    let method = rest.rsplit_once('.').map_or(rest, |(_, method)| method);
    let symbol = analysis.symbol_named(receiver).filter(|symbol| {
        symbol.kind == SymbolKind::Import
            && matches!(
                symbol.import_source.as_deref(),
                Some("tyrus:crypto" | "tyrus:encoding")
            )
    })?;
    let module = symbol.import_source.as_deref()?;
    let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
    let namespace = if module == "tyrus:crypto" && callee.contains(".aes.") {
        "cipher.aes"
    } else {
        imported
    };
    let fields = if module == "tyrus:crypto" && namespace == "cipher.aes" {
        Some(tyrus_core::crypto::cipher_aes_namespace_fields())
    } else {
        tyrus_core::module_loader::native_export_info(module, imported)
            .and_then(|(_, fields, _)| fields)
    }?;
    let names = if module == "tyrus:encoding" {
        match namespace {
            "hex" => match method {
                "encode" => vec!["bytes"],
                "decode" => vec!["text"],
                _ => return None,
            },
            "base64" | "base64Url" | "base32" => match method {
                "encode" => vec!["bytes"],
                "decode" => vec!["text"],
                _ => return None,
            },
            "radix" => match method {
                "format" => vec!["value", "base"],
                "parseI64" | "parseU64" => vec!["text", "base"],
                _ => return None,
            },
            _ => match method {
                "encode" | "encodeLE" | "encodeBE" => vec!["text"],
                "decode" | "decodeLossy" | "decodeLE" | "decodeLELossy" | "decodeBE"
                | "decodeBELossy" => vec!["bytes"],
                _ => return None,
            },
        }
    } else {
        tyrus_core::crypto::crypto_method_parameter_names(namespace, method)?.to_vec()
    };
    let field = fields.into_iter().find(|field| field.name == method)?;
    Some(CallSignature {
        parameters: names.into_iter().map(str::to_string).collect(),
        detail: Some(field.ty.to_string()),
    })
}

fn receiver_semantic_type(analysis: &DocumentAnalysis, receiver: &str) -> Option<Type> {
    analysis
        .symbols
        .iter()
        .find(|symbol| symbol.name == receiver)
        .and_then(|symbol| symbol.semantic_type.clone())
}

pub(super) fn tasks_instance_call_signature(
    receiver: &Type,
    method: &str,
) -> Option<CallSignature> {
    if !is_tasks_native_type(receiver) {
        return None;
    }
    let detail = crate::completion::member_completion_items_for_type(receiver)?
        .into_iter()
        .find(|item| item.label == method)?
        .detail?;
    Some(CallSignature {
        parameters: signature_parameter_names(&detail),
        detail: Some(detail),
    })
}

pub(super) fn automatic_data_call_signature(
    receiver: &Type,
    method: &str,
) -> Option<CallSignature> {
    let Type::Named(name) = receiver else {
        return None;
    };
    let (parameters, detail) = match method {
        "copy" => (Vec::new(), format!("() => {name}")),
        "toString" => (Vec::new(), "() => string".to_string()),
        "toJson" => (
            vec!["options?: { pretty: boolean }".to_string()],
            "(options?: { pretty: boolean }) => string".to_string(),
        ),
        "equals" => (
            vec!["other".to_string()],
            format!("(other: {name}) => boolean"),
        ),
        _ => return None,
    };
    Some(CallSignature {
        parameters,
        detail: Some(detail),
    })
}

fn automatic_data_static_call_signature(
    analysis: &DocumentAnalysis,
    receiver: &str,
    method: &str,
) -> Option<CallSignature> {
    if method != "fromJson"
        || !analysis.symbols.iter().any(|symbol| {
            symbol.name == receiver
                && symbol.kind == SymbolKind::Interface
                && matches!(symbol.semantic_type, Some(Type::Object(_)))
        })
    {
        return None;
    }
    Some(CallSignature {
        parameters: vec!["text".to_string()],
        detail: Some(format!("(text: string) => Result<{receiver}, JsonError>")),
    })
}

fn is_tasks_native_type(ty: &Type) -> bool {
    match ty {
        Type::Apply { name, args } if args.len() == 1 => matches!(
            name.as_str(),
            "JoinHandle" | "Sender" | "Receiver" | "Mutex" | "RwLock"
        ),
        Type::Named(name) => name == "Semaphore",
        _ => false,
    }
}

pub(super) fn signature_parameter_names(detail: &str) -> Vec<String> {
    let Some(open) = detail.find('(') else {
        return Vec::new();
    };
    let Some(close) = detail[open..].find(')').map(|offset| open + offset) else {
        return Vec::new();
    };
    detail[open + 1..close]
        .split(',')
        .filter_map(|parameter| {
            let name = parameter
                .split(':')
                .next()
                .map(str::trim)
                .unwrap_or_default()
                .trim_end_matches('?');
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect()
}

pub(super) fn native_promise_call_signature(callee: &str) -> Option<CallSignature> {
    let (parameters, detail) = match callee {
        "Promise.resolve" => (vec!["value"], "(value: T) => Promise<T>"),
        "Promise.reject" => (vec!["reason"], "(reason: Error) => Promise<unknown>"),
        "Promise.all" => (vec!["values"], "(values: Promise<T>[]) => Promise<T[]>"),
        "Promise.allSettled" => (
            vec!["values"],
            "(values: Promise<T>[]) => Promise<PromiseSettledResult<T>[]>",
        ),
        "Promise.any" | "Promise.race" => (vec!["values"], "(values: Promise<T>[]) => Promise<T>"),
        "Promise.withResolvers" => (Vec::new(), "() => PromiseWithResolvers<T>"),
        "then" => (
            vec!["onFulfilled"],
            "(onFulfilled: (value: T) => U | Promise<U>) => Promise<U>",
        ),
        "catch" => (
            vec!["onRejected"],
            "(onRejected: (reason: Error) => T | Promise<T>) => Promise<T>",
        ),
        "finally" => (
            vec!["onFinally"],
            "(onFinally: () => void | Promise<void>) => Promise<T>",
        ),
        _ => return None,
    };
    Some(CallSignature {
        parameters: parameters.into_iter().map(str::to_string).collect(),
        detail: Some(detail.to_string()),
    })
}

fn parameter_names(symbol: &Symbol) -> Vec<String> {
    symbol
        .parameters
        .iter()
        .map(|parameter| crate::completion::parameter_pattern_argument(&parameter.pattern))
        .collect()
}

pub(super) fn anonymous_object_binding_fields(
    source: &str,
    diagnostic: &AnalysisDiagnostic,
) -> Option<Vec<Field>> {
    let name = source.get(diagnostic.range.clone())?;
    let tokens = tyrus_core::lexer::lex(source).ok()?;
    let program = Parser::new(tokens).parse_program().ok()?;
    find_object_binding_fields_in_items(&program.items, name)
}

fn find_object_binding_fields_in_items(items: &[Item], name: &str) -> Option<Vec<Field>> {
    for item in items {
        match item {
            Item::Stmt(statement) => {
                if let Some(fields) = find_object_binding_fields_in_stmt(statement, name) {
                    return Some(fields);
                }
            }
            Item::FnDecl { body, .. } => {
                if let Some(fields) = find_object_binding_fields_in_stmts(body, name) {
                    return Some(fields);
                }
            }
            _ => {}
        }
    }
    None
}

fn find_object_binding_fields_in_stmts(statements: &[Stmt], name: &str) -> Option<Vec<Field>> {
    for statement in statements {
        if let Some(fields) = find_object_binding_fields_in_stmt(statement, name) {
            return Some(fields);
        }
    }
    None
}

fn find_object_binding_fields_in_stmt(statement: &Stmt, name: &str) -> Option<Vec<Field>> {
    match statement.kind() {
        StmtKind::VarDecl {
            name: binding,
            ty,
            value:
                Some(Expr {
                    kind: ExprKind::ObjectLit(fields),
                    ..
                }),
            ..
        } if binding == name && matches!(ty, Type::Infer) => infer_object_literal_fields(fields),
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::ForOf { body, .. }
        | StmtKind::ForIn { body, .. }
        | StmtKind::For { body, .. } => find_object_binding_fields_in_stmts(body, name),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => find_object_binding_fields_in_stmts(try_body, name)
            .or_else(|| find_object_binding_fields_in_stmts(catch_body, name))
            .or_else(|| {
                finally_body
                    .as_deref()
                    .and_then(|body| find_object_binding_fields_in_stmts(body, name))
            }),
        StmtKind::Switch { cases, default, .. } => cases
            .iter()
            .find_map(|case| find_object_binding_fields_in_stmts(&case.body, name))
            .or_else(|| {
                default
                    .as_deref()
                    .and_then(|body| find_object_binding_fields_in_stmts(body, name))
            }),
        StmtKind::Match { arms, default, .. } => arms
            .iter()
            .find_map(|arm| find_object_binding_fields_in_stmts(&arm.body, name))
            .or_else(|| {
                default
                    .as_deref()
                    .and_then(|body| find_object_binding_fields_in_stmts(body, name))
            }),
        _ => None,
    }
}

fn infer_object_literal_fields(fields: &[(String, Expr)]) -> Option<Vec<Field>> {
    fields
        .iter()
        .map(|(name, value)| {
            infer_literal_type(value).map(|ty| Field {
                name: name.clone(),
                ty,
                readonly: false,
                optional: false,
                decorators: Vec::new(),
                span: Span::DUMMY,
            })
        })
        .collect()
}

fn infer_literal_type(expr: &Expr) -> Option<Type> {
    match expr.kind() {
        ExprKind::StrLit(_) | ExprKind::TemplateLit(_) => Some(Type::Str),
        ExprKind::RegexLit { .. } => Some(Type::Regex),
        ExprKind::BoolLit(_) => Some(Type::Bool),
        ExprKind::IntLit(value) => {
            if *value < i128::from(i32::MIN) || *value > i128::from(i32::MAX) {
                Some(Type::I64)
            } else {
                Some(Type::I32)
            }
        }
        ExprKind::FloatLit(_) => Some(Type::F64),
        ExprKind::ArrayLit(values) => {
            let mut inferred = values
                .iter()
                .filter_map(|value| match value {
                    Expr {
                        kind: ExprKind::Spread(_),
                        ..
                    } => None,
                    other => infer_literal_type(other),
                })
                .collect::<Vec<_>>();
            if inferred.is_empty() {
                return None;
            }
            let first = inferred.remove(0);
            inferred
                .iter()
                .all(|ty| ty == &first)
                .then(|| Type::Array(Box::new(first)))
        }
        _ => None,
    }
}

pub(super) fn exact_interface_match(expected_fields: &[Field], actual_fields: &[Field]) -> bool {
    expected_fields.len() == actual_fields.len()
        && expected_fields.iter().all(|expected| {
            !expected.optional
                && !expected.readonly
                && actual_fields
                    .iter()
                    .find(|actual| actual.name == expected.name)
                    .is_some_and(|actual| {
                        !actual.optional && !actual.readonly && actual.ty == expected.ty
                    })
        })
        && actual_fields.iter().all(|actual| {
            expected_fields
                .iter()
                .any(|expected| expected.name == actual.name)
        })
}

pub(super) fn object_interface_help(
    matches: &[&ObjectInterfaceCandidate],
    current_path: &Path,
) -> Option<String> {
    let exported = matches
        .iter()
        .copied()
        .filter(|candidate| candidate.exported)
        .collect::<Vec<_>>();
    if exported.len() == 1 {
        let candidate = exported[0];
        let module = import_source_for_export(Some(current_path), &candidate.uri)?;
        return Some(format!(
            "import `{{ {} }}` from `{}` or annotate the binding as `: {}`",
            candidate.name, module, candidate.name
        ));
    }
    if exported.len() > 1 {
        return Some(format!(
            "multiple exported interfaces match this object; add an explicit annotation such as `: {}`",
            exported[0].name
        ));
    }
    if matches.len() == 1 {
        let candidate = matches[0];
        return Some(format!(
            "interface `{}` in `{}` matches this object but is not exported; add `export` before the interface or annotate with a local interface",
            candidate.name,
            candidate.uri.path()
        ));
    }
    (!matches.is_empty()).then(|| {
        "multiple private interfaces match this object; export the intended interface and add an explicit annotation"
            .to_string()
    })
}

pub(super) fn env_file_missing_diagnostic(root: &Path, message: &str) -> Option<Diagnostic> {
    let config_path = root.join("tyrus.json");
    let source = fs::read_to_string(&config_path).ok()?;
    let key = source.find("\"envFile\"")?;
    let colon = source[key..].find(':')? + key;
    let value_start = source[colon + 1..].find('"')? + colon + 2;
    let value_end = source[value_start..].find('"')? + value_start;
    Some(Diagnostic {
        range: byte_range_to_lsp(&source, value_start..value_end),
        severity: Some(tower_lsp::lsp_types::DiagnosticSeverity::ERROR),
        source: Some("tyrus".to_string()),
        code: Some(NumberOrString::String("E3083".to_string())),
        message: message.to_string(),
        related_information: None,
        data: Some(serde_json::json!({
            "help": ["create the env file or update `security.envFile` in tyrus.json"],
        })),
        ..Diagnostic::default()
    })
}

pub(super) fn is_lint_owned_analysis_diagnostic(diagnostic: &AnalysisDiagnostic) -> bool {
    diagnostic.code == tyrus_core::definite_assignment::USE_BEFORE_ASSIGN
        || (diagnostic.code == tyrus_core::definite_assignment::NEVER_ASSIGNED
            && diagnostic
                .message
                .contains("declared but never assigned a value"))
}

fn update_workspace_files_cache_for_root(
    cache: &mut std::collections::HashMap<PathBuf, WorkspaceFilesCacheEntry>,
    changed_root: &Path,
    generation: WorkspaceGeneration,
    inventory_changed: bool,
) {
    if inventory_changed {
        cache.remove(changed_root);
    } else if let Some(entry) = cache.get_mut(changed_root) {
        entry.generation = generation;
    }
}

pub(super) fn exported_interface_fields(
    analysis: &DocumentAnalysis,
    name: &str,
) -> Option<Vec<Field>> {
    analysis
        .symbols
        .iter()
        .find(|symbol| symbol.kind == SymbolKind::Interface && symbol.name == name)
        .and_then(|symbol| match &symbol.semantic_type {
            Some(Type::Object(fields)) => Some(fields.clone()),
            _ => None,
        })
}

pub(super) fn workspace_export_is_visible(export: &IndexedExport, for_file: Option<&Path>) -> bool {
    if !export.is_protected {
        return true;
    }
    let Some(importer) = for_file else {
        return true;
    };
    export.uri.to_file_path().is_ok_and(|declaring_module| {
        tyrus_core::module_loader::protect_scope_allows(importer, &declaring_module)
    })
}

fn analysis_is_cancelled(analysis: &DocumentAnalysis) -> bool {
    analysis.program.is_none()
        && analysis.symbols.is_empty()
        && analysis.references.is_empty()
        && analysis.diagnostics.is_empty()
}

fn analysis_retry_allowed(
    analysis: &DocumentAnalysis,
    document_is_current: bool,
    attempt: usize,
) -> bool {
    analysis_is_cancelled(analysis) && document_is_current && attempt < 2
}

#[cfg(test)]
mod tests {
    use super::{
        ANALYSIS_WORKER_LIMIT, BACKGROUND_ANALYSIS_WORKER_LIMIT, Backend, CachedAnalysis,
        CancellationOnDrop, CancellationSignal, DocumentState, IndexedExport,
        InitializationOptions, LineIndex, MAX_CACHED_ANALYSES, MAX_CACHED_OCCURRENCES_ENTRIES,
        MAX_CACHED_OCCURRENCES_ENTRY_WEIGHT, MAX_CACHED_OCCURRENCES_WEIGHT,
        MAX_CACHED_PROJECT_ROOTS, MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT,
        MAX_CACHED_WORKSPACE_DEFINITIONS_ENTRIES, MAX_CACHED_WORKSPACE_DEFINITIONS_WEIGHT,
        MAX_CACHED_WORKSPACE_ROOTS, WorkspaceFilesCacheEntry, acquire_cancellable_permit,
        analysis_is_cancelled, analysis_retry_allowed, automatic_data_call_signature,
        containing_workspace_root, estimated_document_analysis_weight,
        estimated_occurrence_cache_entry_weight, estimated_occurrences_weight,
        estimated_workspace_definition_weight, evict_project_root_cache_entries,
        evict_workspace_definition_cache_entries, evict_workspace_occurrence_cache_entries,
        evict_workspace_root_cache_entries, insert_cached_analysis,
        insert_cached_workspace_analysis, register_implicit_db_error_fields,
        update_workspace_files_cache_for_root, update_workspace_roots,
        workspace_content_fingerprint, workspace_export_is_visible,
        workspace_occurrence_cache_depends_on_root,
    };
    use crate::WorkspaceGeneration;
    use crate::{
        MAX_CACHED_CONFIG_ENTRY_WEIGHT, MAX_CACHED_CONFIG_WEIGHT,
        estimated_config_cache_entry_weight, evict_config_cache_entries,
    };
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use tower_lsp::lsp_types::Url;
    use tyrus_core::analysis::DocumentAnalysis;
    use tyrus_core::analysis::SymbolKind;
    use tyrus_core::ast::{DbModelMetadata, Type};
    use tyrus_core::collections::HashMap;

    #[test]
    fn cancelled_analysis_sentinel_is_distinguishable_from_completed_analysis() {
        assert!(analysis_is_cancelled(&DocumentAnalysis::default()));
        let completed = tyrus_core::analysis::analyze("const value: i32 = 1;");
        assert!(!analysis_is_cancelled(&completed));
    }

    #[test]
    fn cancelled_analysis_retries_only_for_current_snapshots_within_the_retry_limit() {
        let cancelled = DocumentAnalysis::default();
        let completed = tyrus_core::analysis::analyze("const value: i32 = 1;");
        assert!(analysis_retry_allowed(&cancelled, true, 0));
        assert!(!analysis_retry_allowed(&cancelled, false, 0));
        assert!(!analysis_retry_allowed(&cancelled, true, 2));
        assert!(!analysis_retry_allowed(&completed, true, 0));
    }

    #[test]
    fn export_prefix_filter_preserves_order_and_omits_nonmatches() {
        let exports = ["zebra", "prelude", "prefix", "alpha"]
            .into_iter()
            .map(|name| IndexedExport {
                name: name.to_string(),
                ty: "string".to_string(),
                parameters: Vec::new(),
                kind: SymbolKind::Variable,
                uri: Url::parse("file:///workspace/source.tyr").unwrap(),
                definition: None,
                is_protected: false,
                metadata: Arc::new(crate::IndexedExportMetadata::Value { ty: None }),
            })
            .collect::<Vec<_>>();

        let filtered = Backend::filter_indexed_exports(&exports, Some("pre"));
        assert_eq!(
            filtered
                .iter()
                .map(|export| export.name.as_str())
                .collect::<Vec<_>>(),
            ["prelude", "prefix"]
        );
    }

    #[test]
    fn indexed_export_prefix_filter_matches_linear_results_in_original_order() {
        let exports = ["Alpine", "Beta", "Alpha", "AlphaBeta", "alphabet"]
            .into_iter()
            .map(|name| IndexedExport {
                name: name.to_string(),
                ty: "string".to_string(),
                parameters: Vec::new(),
                kind: SymbolKind::Variable,
                uri: Url::parse("file:///workspace/source.tyr").unwrap(),
                definition: None,
                is_protected: false,
                metadata: Arc::new(crate::IndexedExportMetadata::Value { ty: None }),
            })
            .collect::<Vec<_>>();
        let name_order = Backend::indexed_export_name_order(&exports);

        for prefix in ["Al", "Alpha", "alphabet", "missing"] {
            let indexed = Backend::filter_indexed_exports_with_name_order(
                &exports,
                &name_order,
                Some(prefix),
            );
            let linear = Backend::filter_indexed_exports(&exports, Some(prefix));
            assert_eq!(
                indexed
                    .iter()
                    .map(|export| &export.name)
                    .collect::<Vec<_>>(),
                linear.iter().map(|export| &export.name).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn workspace_scan_initialization_options_are_bounded_and_extend_default_exclusions() {
        let options = InitializationOptions::parse(&Some(serde_json::json!({
            "workspaceMaxFiles": 200_000,
            "workspaceMaxDepth": 0,
            "workspaceExcludeDirectories": ["vendor", "../outside", "", "vendor"],
        })));

        assert_eq!(options.workspace_max_files, 100_000);
        assert_eq!(options.workspace_max_depth, 1);
        assert!(options.workspace_exclude_directories.contains("target"));
        assert!(options.workspace_exclude_directories.contains("vendor"));
        assert!(!options.workspace_exclude_directories.contains("../outside"));
    }

    #[test]
    fn abandoned_analysis_requests_cancel_the_shared_worker_token() {
        let cancellation = Arc::new(CancellationSignal::new());
        {
            let _guard = CancellationOnDrop::new(Arc::clone(&cancellation));
        }
        assert!(cancellation.is_cancelled());

        let completed = Arc::new(CancellationSignal::new());
        {
            let mut guard = CancellationOnDrop::new(Arc::clone(&completed));
            guard.disarm();
        }
        assert!(!completed.is_cancelled());
    }

    #[test]
    fn background_analysis_reserves_capacity_for_interactive_requests() {
        let analysis = tokio::sync::Semaphore::new(ANALYSIS_WORKER_LIMIT);
        let background = tokio::sync::Semaphore::new(BACKGROUND_ANALYSIS_WORKER_LIMIT);
        assert_eq!(analysis.available_permits(), 4);
        assert_eq!(background.available_permits(), 3);
        assert_eq!(
            analysis.available_permits() - background.available_permits(),
            1
        );
    }

    #[test]
    fn occurrence_cache_weight_estimate_counts_urls_and_ranges() {
        let occurrences = vec![(
            Url::parse("file:///workspace/main.tyr").unwrap(),
            vec![0..4, 10..14],
        )];
        let weight = estimated_occurrences_weight(&occurrences);
        assert_eq!(
            weight,
            std::mem::size_of::<(Url, Vec<std::ops::Range<usize>>)>()
                + "file:///workspace/main.tyr".len()
                + 2 * std::mem::size_of::<std::ops::Range<usize>>()
        );
        let key = (
            Url::parse("file:///workspace/module.tyr").unwrap(),
            "exportedName".to_string(),
            false,
        );
        assert!(estimated_occurrence_cache_entry_weight(&key, &occurrences) > weight);
        assert!(
            MAX_CACHED_OCCURRENCES_ENTRY_WEIGHT * MAX_CACHED_OCCURRENCES_ENTRIES
                <= MAX_CACHED_OCCURRENCES_WEIGHT
        );
    }

    #[test]
    fn occurrence_cache_eviction_preserves_unrelated_entries() {
        let mut cache = HashMap::default();
        for index in 0..MAX_CACHED_OCCURRENCES_ENTRIES {
            let key = (
                Url::parse(&format!("file:///workspace/{index:04}.tyr")).unwrap(),
                "exported".to_string(),
                false,
            );
            let value = vec![(key.0.clone(), vec![0..std::mem::size_of::<usize>()])];
            cache.insert(key, value);
        }
        let replacement_key = (
            Url::parse("file:///workspace/zzzz.tyr").unwrap(),
            "exported".to_string(),
            false,
        );
        let replacement = vec![(replacement_key.0.clone(), vec![0..4])];
        let replacement_weight =
            estimated_occurrence_cache_entry_weight(&replacement_key, &replacement);
        assert_eq!(
            evict_workspace_occurrence_cache_entries(
                &mut cache,
                &replacement_key,
                replacement_weight,
            ),
            1
        );
        cache.insert(replacement_key.clone(), replacement);
        assert_eq!(cache.len(), MAX_CACHED_OCCURRENCES_ENTRIES);
        assert!(
            !cache
                .keys()
                .any(|(uri, _, _)| uri.as_str().ends_with("0000.tyr"))
        );
        assert!(
            cache
                .keys()
                .any(|(uri, _, _)| uri.as_str().ends_with("0001.tyr"))
        );
        let weight_replacement_key = (
            Url::parse("file:///workspace/weight-replacement.tyr").unwrap(),
            "largeExport".to_string(),
            true,
        );
        assert!(
            evict_workspace_occurrence_cache_entries(
                &mut cache,
                &weight_replacement_key,
                MAX_CACHED_OCCURRENCES_WEIGHT,
            ) > 0
        );
        assert!(cache.is_empty());
    }

    #[test]
    fn document_analysis_cache_weight_estimate_counts_semantic_records() {
        let source_len = 256;
        let empty = DocumentAnalysis::default();
        let base_weight = estimated_document_analysis_weight(&empty, source_len);
        let mut populated = DocumentAnalysis::default();
        populated.references.push(tyrus_core::analysis::Reference {
            name: "referencedName".to_string(),
            range: 16..30,
            definition: Some(0..8),
        });
        populated
            .expression_types
            .push(tyrus_core::analysis::ExpressionTypeInfo {
                range: 16..30,
                ty: "Map<string, Result<i32, Error>>".to_string(),
            });
        let populated_weight = estimated_document_analysis_weight(&populated, source_len);
        assert!(populated_weight > base_weight);
    }

    #[test]
    fn workspace_definition_cache_weight_estimate_counts_dependency_urls() {
        let key = (
            Url::parse("file:///workspace/module.tyr").unwrap(),
            "exportedName".to_string(),
        );
        let dependencies = std::collections::HashSet::from([
            Url::parse("file:///workspace/module.tyr").unwrap(),
            Url::parse("file:///workspace/reexport.tyr").unwrap(),
        ]);
        let weight = estimated_workspace_definition_weight(&key, None, &dependencies);
        assert!(weight > std::mem::size_of::<crate::WorkspaceDefinitionCacheEntry>());
        assert!(weight <= MAX_CACHED_WORKSPACE_DEFINITIONS_WEIGHT);
        assert!(MAX_CACHED_WORKSPACE_DEFINITIONS_ENTRIES > 0);
    }

    #[test]
    fn workspace_definition_cache_eviction_preserves_unrelated_entries() {
        let mut cache = std::collections::HashMap::new();
        for index in 0..MAX_CACHED_WORKSPACE_DEFINITIONS_ENTRIES {
            let key = (
                Url::parse(&format!("file:///workspace/{index:04}.tyr")).unwrap(),
                "exported".to_string(),
            );
            cache.insert(
                key,
                crate::WorkspaceDefinitionCacheEntry {
                    generation: WorkspaceGeneration { global: 0, root: 0 },
                    location: None,
                    dependencies: std::collections::HashSet::new(),
                },
            );
        }
        let replacement_key = (
            Url::parse("file:///workspace/zzzz.tyr").unwrap(),
            "exported".to_string(),
        );
        let replacement_weight = estimated_workspace_definition_weight(
            &replacement_key,
            None,
            &std::collections::HashSet::new(),
        );
        assert_eq!(
            evict_workspace_definition_cache_entries(
                &mut cache,
                &replacement_key,
                replacement_weight,
            ),
            1
        );
        cache.insert(
            replacement_key.clone(),
            crate::WorkspaceDefinitionCacheEntry {
                generation: WorkspaceGeneration { global: 0, root: 0 },
                location: None,
                dependencies: std::collections::HashSet::new(),
            },
        );
        assert_eq!(cache.len(), MAX_CACHED_WORKSPACE_DEFINITIONS_ENTRIES);
        assert!(
            !cache
                .keys()
                .any(|(uri, _)| uri.as_str().ends_with("0000.tyr"))
        );
        assert!(
            cache
                .keys()
                .any(|(uri, _)| uri.as_str().ends_with("0001.tyr"))
        );
        let overweight_key = (
            Url::parse("file:///workspace/weight-replacement.tyr").unwrap(),
            "largeExport".to_string(),
        );
        assert!(
            evict_workspace_definition_cache_entries(
                &mut cache,
                &overweight_key,
                MAX_CACHED_WORKSPACE_DEFINITIONS_WEIGHT,
            ) > 0
        );
        assert!(cache.is_empty());
    }

    #[test]
    fn workspace_root_cache_eviction_preserves_unrelated_roots() {
        let mut cache = std::collections::HashMap::new();
        for index in 0..MAX_CACHED_WORKSPACE_ROOTS {
            cache.insert(PathBuf::from(format!("/workspace/{index}")), index);
        }
        let replacement_root = Path::new("/workspace/new");
        evict_workspace_root_cache_entries(&mut cache, replacement_root);
        cache.insert(replacement_root.to_path_buf(), MAX_CACHED_WORKSPACE_ROOTS);
        assert_eq!(cache.len(), MAX_CACHED_WORKSPACE_ROOTS);
        assert!(!cache.contains_key(Path::new("/workspace/0")));
        assert!(cache.contains_key(Path::new("/workspace/1")));
        assert!(cache.contains_key(replacement_root));
    }

    #[test]
    fn workspace_content_fingerprint_is_stable_and_tracks_source_changes() {
        let original = "import { value } from './value';\n";
        assert_eq!(
            workspace_content_fingerprint(original),
            workspace_content_fingerprint(original)
        );
        assert_ne!(
            workspace_content_fingerprint(original),
            workspace_content_fingerprint("import { other } from './value';\n")
        );
    }

    #[test]
    fn configuration_cache_limits_weight_and_preserves_replacements() {
        let path = Path::new("/workspace/tyrus.json");
        let weight = estimated_config_cache_entry_weight(path, 128);
        assert!(weight > 128);
        assert!(weight <= MAX_CACHED_CONFIG_ENTRY_WEIGHT);
        let mut cache = std::collections::HashMap::new();
        for index in 0..32 {
            cache.insert(
                PathBuf::from(format!("/workspace/{index:02}/tyrus.json")),
                1usize,
            );
        }
        let replacement = PathBuf::from("/workspace/00/tyrus.json");
        assert_eq!(
            evict_config_cache_entries(&mut cache, &replacement, 100, |_, weight| *weight),
            0
        );
        cache.insert(replacement.clone(), 100);
        let new_path = PathBuf::from("/workspace/99/tyrus.json");
        assert_eq!(
            evict_config_cache_entries(&mut cache, &new_path, 1, |_, weight| *weight),
            1
        );
        cache.insert(new_path, 1);
        assert!(!cache.contains_key(&replacement));
        assert!(cache.contains_key(&PathBuf::from("/workspace/01/tyrus.json")));
        assert_eq!(cache.len(), 32);

        let mut weight_cache = std::collections::HashMap::new();
        for index in 0..8 {
            weight_cache.insert(
                PathBuf::from(format!("/workspace/weight-{index}")),
                512 * 1024,
            );
        }
        let replacement = PathBuf::from("/workspace/weight-new");
        assert_eq!(
            evict_config_cache_entries(&mut weight_cache, &replacement, 512 * 1024, |_, weight| {
                *weight
            },),
            1
        );
        weight_cache.insert(replacement.clone(), 512 * 1024);
        assert_eq!(weight_cache.len(), 8);
        assert!(weight_cache.contains_key(&replacement));
        assert_eq!(
            weight_cache.values().sum::<usize>(),
            MAX_CACHED_CONFIG_WEIGHT
        );
    }

    #[test]
    fn project_root_cache_evicts_only_one_deterministic_uri_at_capacity() {
        let mut cache = std::collections::HashMap::new();
        for index in 0..MAX_CACHED_PROJECT_ROOTS {
            let uri = Url::parse(&format!("file:///workspace/{index:04}.tyr")).unwrap();
            cache.insert(uri, (0, PathBuf::from("/workspace")));
        }
        let replacement = Url::parse("file:///workspace/zzzz.tyr").unwrap();
        evict_project_root_cache_entries(&mut cache, &replacement);
        cache.insert(replacement.clone(), (0, PathBuf::from("/workspace")));
        assert_eq!(cache.len(), MAX_CACHED_PROJECT_ROOTS);
        assert!(!cache.contains_key(&Url::parse("file:///workspace/0000.tyr").unwrap()));
        assert!(cache.contains_key(&Url::parse("file:///workspace/0001.tyr").unwrap()));
        assert!(cache.contains_key(&replacement));
    }

    #[test]
    fn occurrence_cache_invalidation_tracks_importers_in_the_changed_root() {
        let defining_uri = Url::parse("file:///workspace/shared/module.tyr").unwrap();
        let occurrence_uri = Url::parse("file:///workspace/app/src/main.tyr").unwrap();
        let occurrences = vec![(occurrence_uri, vec![4..10])];
        assert!(workspace_occurrence_cache_depends_on_root(
            &defining_uri,
            &occurrences,
            Path::new("/workspace/app")
        ));
        assert!(!workspace_occurrence_cache_depends_on_root(
            &defining_uri,
            &occurrences,
            Path::new("/workspace/other")
        ));
    }

    #[tokio::test]
    async fn cancelled_worker_wait_does_not_hold_a_semaphore_queue_slot() {
        let semaphore = Arc::new(tokio::sync::Semaphore::new(0));
        let cancellation = Arc::new(CancellationSignal::new());
        let waiting = tokio::spawn(acquire_cancellable_permit(
            Arc::clone(&semaphore),
            Arc::clone(&cancellation),
        ));
        tokio::task::yield_now().await;
        cancellation.cancel();
        assert!(waiting.await.unwrap().is_none());

        semaphore.add_permits(1);
        let permit = semaphore
            .acquire_owned()
            .await
            .expect("the cancelled waiter must leave the permit available");
        drop(permit);
    }

    #[test]
    fn content_invalidation_preserves_the_workspace_file_inventory() {
        let root = Path::new("/tmp/tyrus-lsp-workspace");
        let file = root.join("src/main.tyr");
        let second_root = Path::new("/tmp/tyrus-lsp-workspace-two");
        let mut cache = std::collections::HashMap::from([
            (
                root.to_path_buf(),
                WorkspaceFilesCacheEntry {
                    generation: WorkspaceGeneration { global: 0, root: 4 },
                    files: vec![file.clone()],
                },
            ),
            (
                second_root.to_path_buf(),
                WorkspaceFilesCacheEntry {
                    generation: WorkspaceGeneration { global: 0, root: 4 },
                    files: vec![second_root.join("main.tyr")],
                },
            ),
        ]);

        update_workspace_files_cache_for_root(
            &mut cache,
            root,
            WorkspaceGeneration { global: 0, root: 5 },
            false,
        );

        let entry = cache
            .get(root)
            .expect("content invalidation must retain the file inventory");
        assert_eq!(entry.generation, WorkspaceGeneration { global: 0, root: 5 });
        assert_eq!(entry.files, vec![file]);
        assert_eq!(
            cache.get(second_root).unwrap().generation,
            WorkspaceGeneration { global: 0, root: 4 }
        );

        update_workspace_files_cache_for_root(
            &mut cache,
            root,
            WorkspaceGeneration { global: 0, root: 6 },
            true,
        );
        assert!(!cache.contains_key(root));
        assert!(cache.contains_key(second_root));
    }

    #[test]
    fn workspace_folder_changes_remove_roots_and_add_only_new_roots() {
        let first = Path::new("/workspace/first").to_path_buf();
        let removed = Path::new("/workspace/removed").to_path_buf();
        let added = Path::new("/workspace/added").to_path_buf();
        let mut roots = vec![first.clone(), removed.clone()];
        update_workspace_roots(
            &mut roots,
            &std::collections::HashSet::from([removed]),
            [added.clone(), first.clone()],
        );
        assert_eq!(roots, [first, added]);
    }

    #[test]
    fn nested_workspace_roots_choose_the_most_specific_containing_folder() {
        let roots = [
            Path::new("/workspace").to_path_buf(),
            Path::new("/workspace/packages/app").to_path_buf(),
        ];
        assert_eq!(
            containing_workspace_root(Path::new("/workspace/packages/app/src/main.tyr"), &roots),
            Some(Path::new("/workspace/packages/app").to_path_buf())
        );
        assert_eq!(
            containing_workspace_root(Path::new("/other/main.tyr"), &roots),
            None
        );
    }

    #[test]
    fn analysis_snapshot_cache_respects_its_document_limit() {
        let mut cache = std::collections::HashMap::new();
        for index in 0..=MAX_CACHED_ANALYSES {
            let uri = Url::from_file_path(format!("/tmp/tyrus-lsp-cache-{index}.tyr")).unwrap();
            let source = format!("const value{index}: i32 = {index};");
            cache.insert(
                uri.clone(),
                DocumentState {
                    text: source.clone(),
                    version: 1,
                    analysis: None,
                    published_diagnostics: vec![tower_lsp::lsp_types::Diagnostic {
                        message: format!("diagnostic-{index}"),
                        ..Default::default()
                    }],
                },
            );
            insert_cached_analysis(
                &mut cache,
                uri.clone(),
                &source,
                Some(1),
                CachedAnalysis {
                    context_generation: 1,
                    analysis: Arc::new(DocumentAnalysis::default()),
                    line_index: Arc::new(LineIndex::new("")),
                    import_behaviors: Arc::new(HashMap::default()),
                    lint_diagnostics: None,
                    semantic_tokens: None,
                    call_parameters: std::collections::HashMap::new(),
                    inlay_hints: std::collections::HashMap::new(),
                },
            );
            drop(uri);
        }
        assert_eq!(
            cache
                .values()
                .filter(|document| document.analysis.is_some())
                .count(),
            MAX_CACHED_ANALYSES
        );
        assert_eq!(cache.len(), MAX_CACHED_ANALYSES + 1);
        assert!(
            cache
                .values()
                .all(|document| { !document.text.is_empty() && document.version == 1 })
        );
        assert!(cache.values().all(|document| {
            document.published_diagnostics.len() == 1
                && document.published_diagnostics[0]
                    .message
                    .starts_with("diagnostic-")
        }));
    }

    #[test]
    fn workspace_analysis_cache_respects_count_and_weight_limits() {
        let mut cache = std::collections::HashMap::new();
        let analysis = Arc::new(DocumentAnalysis::default());
        for index in 0..=MAX_CACHED_ANALYSES {
            let uri =
                Url::from_file_path(format!("/tmp/tyrus-workspace-cache-{index}.tyr")).unwrap();
            insert_cached_workspace_analysis(&mut cache, uri, "x", Arc::clone(&analysis));
        }
        assert_eq!(cache.len(), MAX_CACHED_ANALYSES);

        let oversized_uri =
            Url::from_file_path("/tmp/tyrus-workspace-cache-oversized.tyr").unwrap();
        let oversized_source = "x".repeat(MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT / 8 + 1);
        insert_cached_workspace_analysis(
            &mut cache,
            oversized_uri.clone(),
            &oversized_source,
            analysis,
        );
        assert_eq!(cache.len(), MAX_CACHED_ANALYSES);
        assert!(!cache.contains_key(&oversized_uri));
    }

    #[test]
    fn protected_workspace_exports_stay_within_their_declaring_folder() {
        let export = IndexedExport {
            name: "internalValue".to_string(),
            ty: "number".to_string(),
            parameters: Vec::new(),
            kind: tyrus_core::analysis::SymbolKind::Variable,
            uri: Url::from_file_path("/tmp/workspace/src/private/module.tyr").unwrap(),
            definition: None,
            is_protected: true,
            metadata: Arc::new(crate::IndexedExportMetadata::Value { ty: None }),
        };
        assert!(workspace_export_is_visible(
            &export,
            Some(Path::new("/tmp/workspace/src/private/consumer.tyr"))
        ));
        assert!(!workspace_export_is_visible(
            &export,
            Some(Path::new("/tmp/workspace/src/public/main.tyr"))
        ));
        assert!(workspace_export_is_visible(&export, None));
    }

    #[test]
    fn imported_orm_models_make_inferred_db_error_fields_available() {
        let model = DbModelMetadata {
            table: "users".to_string(),
            span: tyrus_core::span::Span::new(0, 0),
            timestamps: true,
            snake_case: false,
            fields: Vec::new(),
            relations: Vec::new(),
        };
        let mut imported_models = HashMap::default();
        imported_models.insert("User".to_string(), model);
        let mut interfaces = HashMap::default();

        register_implicit_db_error_fields(&imported_models, &mut interfaces);

        let fields = interfaces
            .get("DbError")
            .expect("ORM imports should expose inferred DbError fields");
        assert!(fields.iter().any(|field| field.name == "code"));
        assert!(fields.iter().any(|field| field.name == "message"));
    }

    #[test]
    fn files_without_orm_imports_do_not_receive_implicit_db_error_fields() {
        let mut interfaces = HashMap::default();

        register_implicit_db_error_fields(&HashMap::default(), &mut interfaces);

        assert!(!interfaces.contains_key("DbError"));
    }

    #[test]
    fn automatic_data_signatures_use_the_concrete_receiver_type() {
        let receiver = Type::Named("User".to_string());
        assert_eq!(
            automatic_data_call_signature(&receiver, "copy").and_then(|signature| signature.detail),
            Some("() => User".to_string())
        );
        assert_eq!(
            automatic_data_call_signature(&receiver, "equals")
                .and_then(|signature| signature.detail),
            Some("(other: User) => boolean".to_string())
        );
        assert_eq!(
            automatic_data_call_signature(&receiver, "toJson")
                .and_then(|signature| signature.detail),
            Some("(options?: { pretty: boolean }) => string".to_string())
        );
    }
}
