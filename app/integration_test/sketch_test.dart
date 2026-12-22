// Sketching on the board (specs 19, 30): a half piece drawn with Line
// and Half piece is unfolded; edges picked with a click and a Ctrl-click
// get a constraint from the action bar; a dimension added from the bar
// opens its value field on the board, and the value typed there redraws
// the piece; two corners get a width the same way; a construction line is
// drawn with G; an ellipse is added from the Shapes dialog.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('half piece, constraints, dimension, line, ellipse', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Bodice', body: store.standardBody()),
    );
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    List<dynamic> panels() =>
        run({'type': 'project.summary'})['panels'] as List<dynamic>;

    // Opening fits the body (a busy card over the window): wait for it.
    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    final boardFinder = find.byWidgetPredicate(
      (w) => w is RustView && w.kind == ViewKind.board,
    );
    var board = tester.getRect(boardFinder);
    Offset at(double fx, double fy) =>
        board.topLeft + Offset(board.width * fx, board.height * fy);

    // A half piece: Line with Half piece on, four corners, Enter.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyP);
    await frames(2);
    await tester.tap(find.widgetWithText(FilterChip, 'Half piece'));
    await frames(2);
    for (final f in const [
      // Off level and upright: nothing is constrained as it is drawn.
      Offset(0.5, 0.3),
      Offset(0.55, 0.7),
      Offset(0.7, 0.65),
      Offset(0.66, 0.34),
    ]) {
      await tester.tapAt(at(f.dx, f.dy));
      await frames(2);
    }
    await tester.sendKeyEvent(LogicalKeyboardKey.enter);
    await frames();
    final piece = panels().single;
    var got = run({'type': 'panel.get', 'panel': piece['id']}) as Map;
    expect(got['symmetry'], isNotNull);
    expect(got['point_count'], 6);

    // Click the two drawn horizontal-ish edges (the waist and the top),
    // picking the second with ⇧, then make them parallel.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyV);
    await frames(2);
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    final drawn = [
      for (final e in got['edges'] as List)
        if (e['derived'] != true) e as Map,
    ];
    // [extend]: Ctrl-click (⌘ on macOS), adding to the selection.
    Future<void> clickEdge(Map e, {bool extend = false}) async {
      final a = e['start']['pos'] as List;
      final b = e['end']['pos'] as List;
      final mid = [
        ((a[0] as num) + (b[0] as num)) / 2,
        ((a[1] as num) + (b[1] as num)) / 2,
      ];
      for (var view = 0; view < 8; view++) {
        final px = engine.toView(
          view: view,
          xMm: mid[0].toDouble(),
          yMm: mid[1].toDouble(),
        );
        if (px == null) continue;
        final p = board.topLeft + Offset(px[0], px[1]) / ratio;
        if (!board.contains(p)) continue;
        final ctrl = LogicalKeyboardKey.controlLeft;
        if (extend) await tester.sendKeyDownEvent(ctrl);
        await tester.tapAt(p);
        if (extend) await tester.sendKeyUpEvent(ctrl);
        await frames(4);
        if (engine.selectedEdges().contains(e['id'])) return;
      }
    }

    await clickEdge(drawn[0]);
    await clickEdge(drawn[2], extend: true);
    expect(engine.selectedEdges(), [drawn[0]['id'], drawn[2]['id']]);
    await tester.tap(find.byKey(const ValueKey('bar_parallel')));
    await frames();
    var list = run({'type': 'constraint.list', 'panel': piece['id']}) as Map;
    expect((list['constraints'] as List).single['kind'], 'parallel');

    // One edge: Length in the bar keeps its length and opens the value
    // field on the board; the value typed there redraws the piece.
    await clickEdge(drawn[1]);
    await tester.tap(find.byKey(const ValueKey('bar_length')));
    await frames();
    list = run({'type': 'constraint.list', 'panel': piece['id']}) as Map;
    final length = (list['constraints'] as List).firstWhere(
      (c) => c['kind'] == 'length',
    );
    final field = find.descendant(
      of: find.byKey(ValueKey('placed-${length['id']}')),
      matching: find.byType(TextField),
    );
    expect(field, findsOneWidget);
    await tester.enterText(field, '12');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    got = run({'type': 'panel.get', 'panel': piece['id']}) as Map;
    final edge = (got['edges'] as List).firstWhere(
      (e) => e['id'] == drawn[1]['id'],
    );
    expect(edge['length_mm'], closeTo(120, 0.01));

    // The same length from a formula of the body's waist.
    final formula = find.byKey(ValueKey('formula-${length['id']}'));
    await tester.ensureVisible(formula);
    await frames();
    await tester.tap(formula);
    await frames();
    await tester.enterText(find.byKey(const Key('formula')), 'waist / 6');
    await tester.tap(find.widgetWithText(FilledButton, 'Apply'));
    await frames();
    final waist = (run({'type': 'variable.list'})['body']['waist'] as num)
        .toDouble();
    got = run({'type': 'panel.get', 'panel': piece['id']}) as Map;
    final byFormula = (got['edges'] as List).firstWhere(
      (e) => e['id'] == drawn[1]['id'],
    );
    expect(byFormula['length_mm'], closeTo(waist / 6, 0.01));

    // Two corners (the waist's ends): Width, typed 1 cm wider.
    Future<void> clickCorner(Map pos, {bool extend = false}) async {
      final xy = pos['pos'] as List;
      for (var view = 0; view < 8; view++) {
        final px = engine.toView(
          view: view,
          xMm: (xy[0] as num).toDouble(),
          yMm: (xy[1] as num).toDouble(),
        );
        if (px == null) continue;
        final p = board.topLeft + Offset(px[0], px[1]) / ratio;
        if (!board.contains(p)) continue;
        final ctrl = LogicalKeyboardKey.controlLeft;
        if (extend) await tester.sendKeyDownEvent(ctrl);
        await tester.tapAt(p);
        if (extend) await tester.sendKeyUpEvent(ctrl);
        await frames(4);
        if (engine.selectedPoints().any((q) => q.id == pos['id'])) return;
      }
    }

    got = run({'type': 'panel.get', 'panel': piece['id']}) as Map;
    final waistEdge = (got['edges'] as List).firstWhere(
      (e) => e['id'] == drawn[0]['id'],
    );
    await clickCorner(waistEdge['start'] as Map);
    await clickCorner(waistEdge['end'] as Map, extend: true);
    expect(engine.selectedPoints().length, 2);
    expect(find.byKey(const ValueKey('bar_coincident')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey('bar_width')));
    await frames();
    list = run({'type': 'constraint.list', 'panel': piece['id']}) as Map;
    final width = (list['constraints'] as List).firstWhere(
      (c) => c['kind'] == 'distance' && c['along'] == 'horizontal',
    );
    final widthField = find.descendant(
      of: find.byKey(ValueKey('placed-${width['id']}')),
      matching: find.byType(TextField),
    );
    final wider = (width['mm'] as num) / 10 + 1;
    await tester.enterText(widthField, wider.toStringAsFixed(1));
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    list = run({'type': 'constraint.list', 'panel': piece['id']}) as Map;
    final typed = (list['constraints'] as List).firstWhere(
      (c) => c['id'] == width['id'],
    );
    expect(
      (typed['mm'] as num).toDouble(),
      closeTo(double.parse(wider.toStringAsFixed(1)) * 10, 0.01),
    );
    expect(typed['holds'], true);

    // A construction line: G, two clicks (above the view's corner
    // buttons).
    board = tester.getRect(boardFinder);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyG);
    await frames(2);
    await tester.tapAt(at(0.1, 0.8));
    await frames(2);
    await tester.tapAt(at(0.7, 0.8));
    await frames();
    expect((run({'type': 'guide.list'}) as List).length, 1);

    // A dart, from the Details group: click the half piece's side.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyV);
    await frames(2);
    // The rail scrolls in a short window.
    await tester.ensureVisible(find.bySemanticsLabel('Darts and pleats'));
    await frames(2);
    await tester.tap(find.bySemanticsLabel('Darts and pleats'));
    await frames();
    await tester.tap(find.text('Dart').last);
    await frames();
    final seams = (run({'type': 'seam.list'}) as List).length;
    final side = (run({
      'type': 'panel.get',
      'panel': piece['id'],
    }) as Map)['edges'].firstWhere((e) => e['id'] == drawn[1]['id']) as Map;
    final a = side['start']['pos'] as List;
    final b = side['end']['pos'] as List;
    for (var view = 0; view < 8; view++) {
      final px = engine.toView(
        view: view,
        xMm: ((a[0] as num) + (b[0] as num)) / 2,
        yMm: ((a[1] as num) + (b[1] as num)) / 2,
      );
      if (px == null) continue;
      final p = board.topLeft + Offset(px[0], px[1]) / ratio;
      if (!board.contains(p)) continue;
      await tester.tapAt(p);
      await frames();
      if (find.widgetWithText(FilledButton, 'Create').evaluate().isNotEmpty) {
        break;
      }
    }
    await tester.tap(find.widgetWithText(FilledButton, 'Create'));
    await frames();
    expect((run({'type': 'seam.list'}) as List).length, seams + 1);

    // An ellipse: E, the dialog's defaults.
    await tester.sendKeyEvent(LogicalKeyboardKey.keyE);
    await frames();
    await tester.tap(find.widgetWithText(FilledButton, 'Create'));
    await frames();
    expect(panels().length, 2);

    // The new piece is selected: the bar offers the piece's actions.
    // Join asks for the other piece, this one kept.
    await tester.tap(find.byKey(const ValueKey('bar_join')));
    await frames();
    expect(find.text('1 selected'), findsOneWidget);
    expect(find.text('Click a piece on the pattern'), findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await frames();
    await tester.tap(find.byKey(const ValueKey('bar_mirror')));
    await frames();
    expect(panels().length, 3);
  });
}
