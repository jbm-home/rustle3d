// Bias bindings (spec 69): one edge of a neckline picked, Binding, Add: the
// whole neckline is bound; its values and Remove in the right panel.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/design/dialog.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('a neckline bound from one of its edges, set again, removed', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    final engine = Engine.open(
      path: await store.create(name: 'Tee', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    run({'type': 'template.apply', 'template': 't_shirt'});

    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    Future<void> frames([int n = 12]) async {
      for (var i = 0; i < n; i++) {
        await tester.pump(const Duration(milliseconds: 40));
      }
    }

    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
    Offset onBoard(double x, double y) {
      final board = tester.getRect(
        find.byWidgetPredicate(
          (w) => w is RustView && w.kind == ViewKind.board,
        ),
      );
      final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
      for (var view = 0; view < 8; view++) {
        final px = engine.toView(view: view, xMm: x, yMm: y);
        if (px == null) continue;
        final p = board.topLeft + Offset(px[0], px[1]) / ratio;
        if (board.contains(p)) return p;
      }
      throw StateError('($x, $y) is not on the board');
    }

    List bindings() => run({'type': 'binding.list'})['bindings'] as List;
    // The bottom of the front's neckline.
    final front = (run({'type': 'panel.list'}) as List).firstWhere(
      (p) => p['name'] == 'Front',
    );
    final edges = run({'type': 'panel.get', 'panel': front['id']})['edges'];
    final neck = (edges as List).firstWhere((e) {
      final [ax, ay] = (e['start']['pos'] as List).cast<num>();
      final [bx, by] = (e['end']['pos'] as List).cast<num>();
      return e['curve']['kind'] == 'cubic' && ay == by && ax != bx;
    });
    // The middle of its curve.
    double mid(int k) =>
        ((neck['start']['pos'][k] as num) +
            3 * (neck['curve']['c1'][k] as num) +
            3 * (neck['curve']['c2'][k] as num) +
            (neck['end']['pos'][k] as num)) /
        8;
    // The dialog moved aside, another edge is picked under it: the rest of
    // the window and its shortcuts wait, and Escape does nothing.
    final hem = edges.firstWhere((e) {
      final [ax, ay] = (e['start']['pos'] as List).cast<num>();
      final [bx, by] = (e['end']['pos'] as List).cast<num>();
      return e['curve']['kind'] == 'line' && ay == by && ax != bx;
    });
    Offset middleOf(dynamic e) => onBoard(
      ((e['start']['pos'][0] as num) + (e['end']['pos'][0] as num)) / 2,
      e['start']['pos'][1] as double,
    );
    final add = find.byKey(const Key('binding-add'));
    final title = find.text('Bias binding').last;
    await tester.tapAt(middleOf(hem));
    await frames(5);
    expect(engine.selectedEdges(), [hem['id']]);
    await tester.tap(find.byKey(const ValueKey('bar_binding')));
    await frames(5);
    final opened = tester.getTopLeft(title);
    await tester.drag(title, const Offset(2000, 2000));
    await frames(3);
    expect(tester.getTopLeft(title), isNot(opened));
    expect(find.text('1 selected'), findsOneWidget);
    await tester.tapAt(onBoard(mid(0), mid(1)));
    await frames(5);
    expect(find.text('2 selected'), findsOneWidget);
    // The selection waits for the dialog to be confirmed.
    expect(engine.selectedEdges(), [hem['id']]);
    expect(add, findsOneWidget);
    final pieces = (run({'type': 'panel.list'}) as List).length;
    for (final key in [
      LogicalKeyboardKey.delete,
      LogicalKeyboardKey.space,
      LogicalKeyboardKey.keyS,
    ]) {
      await tester.sendKeyEvent(key);
    }
    await frames(3);
    expect(find.byType(AppDialog), findsOneWidget);
    expect(run({'type': 'panel.list'}), hasLength(pieces));
    expect(engine.simulationStatus().running, isFalse);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await frames(3);
    expect(add, findsNothing);
    expect(bindings(), isEmpty);

    // Its place is forgotten; the piece removed under it, no error.
    await tester.tapAt(onBoard(mid(0), mid(1)));
    await frames(5);
    await tester.tap(find.byKey(const ValueKey('bar_binding')));
    await frames(5);
    expect(tester.getTopLeft(title), opened);
    run({'type': 'panel.delete', 'panel': front['id'], 'confirm': true});
    await frames(10);
    expect(engine.selectedEdges(), isEmpty);
    expect(add, findsOneWidget);
    expect(tester.takeException(), isNull);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    run({'type': 'history.undo'});
    await frames(10);

    await tester.tapAt(onBoard(mid(0), mid(1)));
    await frames(5);
    await tester.tap(find.byKey(const ValueKey('bar_binding')));
    await frames(5);
    await tester.tap(find.byKey(const Key('binding-add')));
    await frames();
    expect(bindings(), hasLength(1));
    // Over the seams, on the back too.
    expect(bindings().first['panels'], hasLength(2));
    expect(bindings().first['width_mm'], 12.0);

    await tester.tap(find.byKey(const ValueKey('tab_details')));
    await frames(5);
    final id = bindings().first['id'];
    final width = find.byKey(Key('binding-width-$id'));
    await tester.ensureVisible(width);
    await frames(3);
    await tester.enterText(width, '8');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    expect(bindings().first['width_mm'], 8.0);

    // A new fabric of its own, its settings under it.
    Future<void> tapOn(Finder f) async {
      await tester.ensureVisible(f);
      await frames(3);
      await tester.tap(f);
      await frames();
    }

    List contrasts() =>
        (run({'type': 'project.summary'})['garments'] as List)
                .first['contrasts']
            as List;
    await tapOn(find.byKey(const Key('cloth-new')));
    expect(contrasts(), hasLength(1));
    final cloth = contrasts().first['id'];
    expect(bindings().first['cloth'], cloth);
    await tapOn(find.byKey(const ValueKey('colour-open')));
    await tapOn(find.byKey(const ValueKey('colour-red')));
    expect(contrasts().first['color'], isNotNull);
    await tapOn(find.byKey(const ValueKey('cloth-main')));
    expect(bindings().first['cloth'], isNull);

    final remove = find.byKey(ValueKey('binding-remove-$id'));
    await tester.ensureVisible(remove);
    await frames(3);
    await tester.tap(remove);
    await frames();
    expect(bindings(), isEmpty);

    // A new fabric asked for in the dialog, made with the binding.
    await tester.tapAt(onBoard(mid(0), mid(1)));
    await frames(5);
    await tester.tap(find.byKey(const ValueKey('bar_binding')));
    await frames(5);
    await tapOn(find.byKey(const Key('cloth-new')));
    await tapOn(find.byKey(const ValueKey('colour-open')).last);
    await tapOn(find.byKey(const ValueKey('colour-red')).last);
    expect(contrasts(), hasLength(1));
    await tester.tap(find.byKey(const Key('binding-add')));
    await frames();
    expect(contrasts(), hasLength(2));
    expect(bindings().first['cloth'], contrasts().last['id']);
    expect(contrasts().last['color'], isNotNull);
  });
}
