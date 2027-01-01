// The UI language (docs/architecture.md §7.7): English by default, chosen
// by the user and remembered in their library folder. Messages come from
// the ARB catalog in lib/l10n; errors from the core are translated from
// their stable code and arguments, with the English text as fallback.

import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../l10n/app_localizations.dart';
import 'design/tokens.dart';
import 'rust/api/engine.dart';
import 'region.dart';

export '../l10n/app_localizations.dart' show L;

/// The languages offered, each named in itself.
const languages = [
  ('en', 'English'),
  ('fr', 'Français'),
  ('es', 'Español'),
  ('it', 'Italiano'),
  ('zh', '中文'),
];

/// The chosen language, remembered in the user's library folder.
class LanguageMemory {
  const LanguageMemory(this.libraryDir);

  final String libraryDir;

  File get _file => File('$libraryDir/language');

  /// The saved language code, English if none (or unreadable).
  String get code {
    try {
      final saved = _file.readAsStringSync().trim();
      return languages.any((l) => l.$1 == saved) ? saved : 'en';
    } on FileSystemException {
      return 'en';
    }
  }

  set code(String code) {
    try {
      _file
        ..createSync(recursive: true)
        ..writeAsStringSync(code);
    } on FileSystemException {
      // Not remembered: the app starts in English next time, nothing worse.
    }
  }
}

/// Whether shortcuts use the macOS keys (⌘ for commands) or Ctrl.
bool get isMac => defaultTargetPlatform == TargetPlatform.macOS;

extension Messages on BuildContext {
  L get l => L.of(this);

  /// A step of the undo history, by its command (or batch) name.
  String stepName(String step) => l.stepName(step.replaceAll('.', '_'));

  /// [text] with the macOS key symbols it is written with (⌘ ⌥ ⇧ ⌫) as
  /// this platform's keys: unchanged on macOS, "Ctrl+Shift+Z" for "⇧⌘Z",
  /// "Alt-click" for "⌥-click" elsewhere (key names in the UI language).
  String keys(String text) {
    if (isMac) return text;
    final l = this.l;
    return text.replaceAll('⌫', l.keyDelete).replaceAllMapped(
      RegExp('([⌘⌥⇧]+)([A-Z0-9]?)'),
      (m) {
        final mods = m[1] ?? '';
        return [
          if (mods.contains('⌘')) l.keyCtrl,
          if (mods.contains('⌥')) l.keyAlt,
          if (mods.contains('⇧')) l.keyShift,
          if (m[2] case final key? when key.isNotEmpty) key,
        ].join('+');
      },
    );
  }

  /// [value] with [digits] decimals, in the UI language's notation.
  String number(num value, [int digits = 0]) =>
      NumberFormat.decimalPatternDigits(
        locale: Localizations.localeOf(this).toString(),
        decimalDigits: digits,
      ).format(value);

  /// [value] for a field the user edits: like [number], without digit
  /// grouping, so it reads back.
  String decimal(num value, int digits) => (NumberFormat.decimalPatternDigits(
    locale: Localizations.localeOf(this).toString(),
    decimalDigits: digits,
  )..turnOffGrouping()).format(value);

  /// An error from the core, in the UI language; a measured fabric's
  /// says which test it is about.
  String error(ApiError e) {
    final field = e.args['field'] ?? '';
    final message = _error(e);
    return field.startsWith('measurements.')
        ? '${measuredTestName(l, field.split('.')[1])}: $message'
        : message;
  }

  String _error(ApiError e) {
    final l = this.l;
    String arg(String name) => e.args[name] ?? '';
    return switch (e.code) {
      'not_found' => l.errNotFound(arg('id')),
      'linked_mirror' => l.errLinkedMirror(arg('panel')),
      'linked_facing' => l.errLinkedFacing(arg('panel')),
      'sewn' => l.errSewn,
      'already_sewn' => l.errAlreadySewn,
      'sewn_along_another' => l.errSewnAlongAnother,
      'nothing_to_undo' => l.errNothingToUndo,
      'nothing_to_redo' => l.errNothingToRedo,
      'nothing_to_simulate' => l.errNothingToSimulate,
      'pin.far' => l.pinsFar(arg('names')),
      'pin.in_body' => l.pinsInBody(arg('names')),
      'pin.apart' => l.pinsApart(arg('names')),
      'simulate.blew_up' => l.blewUp(arg('name')),
      'marker_too_narrow' => l.errMarkerTooNarrow,
      'line_outside' => l.errLineOutside,
      'cancelled' => l.errCancelled,
      'invalid.inverted' => l.errInverted,
      'invalid.offset_too_far' => l.errOffsetTooFar,
      'invalid.not_a_flounce' => l.errNotAFlounce,
      'invalid.edge_too_short' => l.errEdgeTooShort(
        length(double.tryParse(arg('left_mm')) ?? 0),
        length(double.tryParse(arg('needed_mm')) ?? 0),
      ),
      'model.malformed' => l.errModelMalformed(arg('format'), arg('detail')),
      'model.external_buffers' => l.errModelExternalBuffers,
      'model.compressed' => l.errModelCompressed(arg('extension')),
      'model.empty' => l.errModelEmpty,
      'model.too_large' => l.errModelTooLarge(arg('triangles'), arg('limit')),
      'avatar.mesh_unavailable' => l.errBodyUnavailable(arg('file')),
      'avatar.no_mesh' => l.errNoImportedBody,

      'motion.format' => l.errMotionFormat(arg('detail')),
      'motion.skeleton' => l.errMotionSkeleton(arg('bone')),
      'motion.too_short' => l.errMotionTooShort(arg('seconds')),
      'library.name' => l.errLibraryName(arg('name')),
      'library.exists' => l.errLibraryExists(arg('name')),
      'library.missing' => l.errLibraryMissing(arg('name')),
      'library.io' => l.errLibraryIo(arg('detail')),
      'library.none' => l.errLibraryNone,
      'library.pattern_exists' => l.errPatternExists(arg('name')),
      'library.pattern_missing' => l.errPatternMissing(arg('name')),
      'version.missing' => l.errVersionMissing(arg('id')),
      'export.no_skeleton' => l.errNoSkeleton,
      'export.no_body_to_move' => l.errNoBodyToMove,
      'invalid.lods' => l.errLods,
      'invalid.texture_size' => l.errTextureSize,
      'texture.format' => l.errTextureFormat,
      'texture.bad' => l.errTextureBad,
      'texture.too_large' => l.errTextureTooLarge,
      'invalid.range' when arg('field') == 'depth_cm' => l.errNeckDepth(
        cmText(region, double.tryParse(arg('min')) ?? 0, digits: 1),
        cmText(region, double.tryParse(arg('max')) ?? 0, digits: 1),
        region.cmUnit(l),
      ),
      'invalid.range' => l.errRange(arg('min'), arg('max')),
      'invalid.not_positive' => l.errNotPositive,
      'invalid.negative' => l.errNegative,
      'invalid.empty' => l.errEmpty,
      'invalid.not_simple' => l.errNotSimple,
      'invalid.not_across' => l.errNotAcross,
      'invalid.mirrored' => l.errMirrored,
      'invalid.last_garment' => l.errLastGarment,
      'invalid.no_sizes' => l.errNoSizes,
      'invalid.unknown_size' => l.errUnknownSize,
      'invalid.too_few_sizes' => l.errTooFewSizes,
      'invalid.duplicate_name' => l.errDuplicateName,
      'invalid.body_out_of_range' => l.errBodyOutOfRange,
      'invalid.base_offset' => l.errBaseOffset,
      'invalid.object' => l.errObject,
      'derived' => l.errDerived,
      'constraints_unsolvable' => l.errUnsolvable,
      'invalid.symmetric' => l.errSymmetric,
      'invalid.not_straight' => l.errNotStraight,
      'invalid.duplicate' => l.errDuplicate,
      'invalid.graded_by_formula' => l.errGradedByFormula,
      'invalid.graded_by_template' => l.errGradedByTemplate,
      'invalid.body_or_file' => l.errBodyOrFile,
      'invalid.already_graded' => l.errAlreadyGraded,
      'invalid.nothing_placed' => l.errNothingPlaced,
      'invalid.overlaps' => l.errOverlaps,
      'invalid.not_whole_edges' => l.errNotWholeEdges,
      'invalid.apart' => l.errApart,
      'invalid.no_neckline' => l.errNoNeckline,
      'invalid.not_a_strap' => l.errNotAStrap,
      'invalid.one_piece' => l.errOnePiece,
      'invalid.no_pair' => l.errNoPair,
      'invalid.no_tape' => l.errNoTape,
      'invalid.no_bodice' => l.errNoBodice,
      'invalid.no_tiers' => l.errNoTiers,
      'invalid.tiers_too_short' => l.errTiersTooShort,
      'invalid.other_garment' => l.errOtherGarment,
      'invalid.own_layer' => l.errOwnLayer,
      'invalid.too_many_layers' => l.errTooManyLayers,
      'invalid.shared_layer' => l.errSharedLayer,
      'invalid.between_buttons' => l.errBetweenButtons,
      'invalid.has_holes' => l.errHasHoles,
      'invalid.constrained' => l.errConstrained,
      'invalid.outside_piece' => l.errOutsidePiece,
      'invalid.has_elastic' => l.errHasElastic,
      'invalid.has_binding' => l.errHasBinding,
      'invalid.not_a_contour' => l.errNotAContour,
      'invalid.other_kind' => l.errOtherKind,
      'invalid.has_bone' => l.errHasBone,
      'invalid.not_a_ring' => l.errNotARing,
      'invalid.has_hoop' => l.errHasHoop,
      'invalid.no_hoops' => l.errNoHoops,
      'invalid.too_short_for_bone' => l.errTooShortForBone,
      'invalid.closes' => l.errZipperCloses,
      'invalid.twice' => l.errZipperTwice,
      'invalid.not_end_to_end' => l.errZippersApart,
      'not_following' => l.errNotAContour,
      'invalid.not_closed' => l.errNotClosed,
      'invalid.not_stretched' => l.errNotStretched,
      'invalid.fitted' => l.errFitted(arg('value'), arg('min'), arg('max')),
      'invalid.bias_too_stiff' => l.errBiasTooStiff,
      'invalid.too_limp' => l.errTooLimp,
      'invalid.not_joined' => l.errNotJoined,
      'invalid.not_around' => l.errNotAround,
      'invalid.no_upright_seam' => l.errNoUprightSeam,
      'invalid.not_upright' => l.errNotUpright,
      'invalid.kept_level' => l.errKeptLevel,
      'invalid.too_narrow' => l.errTooNarrow,
      'invalid.has_facing' => l.errHasFacing,
      'invalid.not_a_facing' => l.errNotAFacing,
      'invalid.no_flap' => l.errNoFlap,
      'invalid.lapel_partly_faced' => l.errLapelPartlyFaced,
      'invalid.lapel_buttoned' => l.errLapelButtoned,
      'invalid.no_lapel' => l.errNoLapel,
      'invalid.no_print' => l.errNoPrint,
      'invalid.not_lace' => l.errNotLace,
      'invalid.is_lace' => l.errIsLace,
      'invalid.other_cloth' => l.errOtherCloth,
      'invalid.not_beside' => l.errNotBeside,
      'invalid.same_edge' => l.errSameEdge,
      'invalid.other_panel' => l.errOtherPanel,
      'invalid.print_loop' => l.errPrintLoop,
      'held_by_constraints' => l.errHeldByConstraints(arg('constraints')),
      'formula.syntax' => l.errFormulaSyntax(arg('at')),
      'formula.unknown_name' => l.errFormulaUnknown(arg('name')),
      'formula.no_body' => l.errFormulaNoBody(arg('name')),
      'formula.cycle' => l.errFormulaCycle(arg('name')),
      'too_large' || 'integrity.too_large' => l.errTooLarge,
      'too_much_cloth' => l.errTooMuchCloth,
      'too_many_pages' => l.errTooManyPages(arg('limit')),
      'formula.unit' => l.errFormulaUnit,
      'formula.domain' => l.errFormulaDomain,
      'formula.range' => l.errFormulaRange(arg('value')),
      'formula.bad_name' => l.errFormulaBadName(arg('name')),
      'file.io' || 'write_failed' => l.errFileIo,
      'read_failed' => l.errReadFile,
      'import_malformed' => l.errImportMalformed(arg('format')),
      'rules.malformed' => l.errRulesMalformed(arg('detail')),
      'rules.one_size' => l.errRulesOneSize,
      'rules.other_table' => l.errRulesOtherTable(arg('wanted'), arg('found')),
      'rules.missing_rule' => l.errRulesMissingRule(arg('rule')),
      'rules.unused' => l.errRulesUnused,
      'invalid.has_sizes' => l.errHasSizes,
      'import_binary_dxf' => l.errImportBinaryDxf,
      'import_no_pieces' => l.errImportNoPieces,
      'import_pdf_pages_differ' => l.errImportPagesDiffer,
      'import_encrypted' => l.errImportEncrypted,
      'file.not_a_project' => l.errNotAProject,
      'file.too_new' || 'file.unsupported_version' => l.errTooNew,
      'file.corrupted' || 'file.json' => l.errCorrupted,
      'file.already_exists' => l.errAlreadyExists,
      'archive.invalid' => l.errArchiveInvalid,
      'archive.no_project' => l.errArchiveNoProject,
      'archive.too_large' => l.errArchiveTooLarge(arg('limit_mb')),
      'pattern_file.invalid' => l.errPatternFileInvalid,
      'pattern_file.newer' => l.errPatternFileNewer,
      'online.unreachable' => l.errOnlineUnreachable,
      'online.invalid' => l.errOnlineInvalid,
      'online.newer' || 'online.pattern_newer' => l.errOnlineNewer,
      'online.missing' => l.errOnlineMissing,
      'blender.missing' => l.errBlenderMissing,
      'blender.failed' => l.errBlenderFailed(arg('detail')),
      'preview.no_pieces' => l.errPreviewNoPieces,
      'photo_too_large' => l.errPhotoTooLarge,
      'no_photo' => l.errNoPhoto,
      _ => e.text,
    };
  }

  /// A body preset's name for display: the built-in sizes are translated,
  /// the user's own presets are shown as they named them.
  String presetName(Map<String, dynamic> preset) {
    final name = preset['name'] as String;
    if (preset['builtin'] != true) return name;
    return switch (name.split(' ')) {
      ['Women', final size] => l.presetWomen(size),
      ['Men', final size] => l.presetMen(size),
      ['Girls', final size] => l.presetGirls(size),
      ['Boys', final size] => l.presetBoys(size),
      ['Baby', final months] => l.presetBaby(months.replaceAll('m', '')),
      _ => name,
    };
  }
}

/// The piece names templates give, translated when the project is made
/// (they are the user's data afterwards).
Map<String, String> pieceNames(L l) => {
  'Front': l.pieceFront,
  'Back': l.pieceBack,
  'Back left': l.pieceBackLeft,
  'Back right': l.pieceBackRight,
  'Side front left': l.pieceSideFrontLeft,
  'Side front right': l.pieceSideFrontRight,
  'Side back left': l.pieceSideBackLeft,
  'Side back right': l.pieceSideBackRight,
  'Band left': l.pieceBandLeft,
  'Band right': l.pieceBandRight,
  'Sleeve left': l.pieceSleeveLeft,
  'Sleeve right': l.pieceSleeveRight,
};

/// Pick the UI language.
class LanguageButton extends StatelessWidget {
  const LanguageButton({
    super.key,
    required this.current,
    required this.onChanged,
  });

  final String current;
  final ValueChanged<String> onChanged;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return PopupMenuButton<String>(
      tooltip: context.l.languageTooltip,
      initialValue: current,
      onSelected: onChanged,
      itemBuilder: (_) => [
        for (final (code, name) in languages)
          PopupMenuItem(value: code, child: Text(name)),
      ],
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.translate_rounded, size: 18, color: p.textMuted),
            const SizedBox(width: 4),
            Text(
              current.toUpperCase(),
              style: ts(
                fontSize: 12,
                fontWeight: FontWeight.w600,
                color: p.textMuted,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// A measured fabric's test by its key (`bend_warp`, spec 49).
String measuredTestName(L l, String key) => switch (key) {
  'weighed' => l.measureWeighed,
  'stretch_warp' => l.measureStretchWarp,
  'stretch_weft' => l.measureStretchWeft,
  'stretch_bias' => l.measureStretchBias,
  'bend_warp' => l.measureBendWarp,
  _ => l.measureBendWeft,
};
