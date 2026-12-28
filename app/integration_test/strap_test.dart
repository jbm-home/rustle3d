// Straps (spec 69): an edge clicked, Strap, then the back edge clicked: a
// pair made to the body, its width set again in the right panel.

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

  testWidgets('a pair of straps in two clicks, set wider', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    File('$dir/tour-seen').createSync();
    File('$dir/region.json')
        .writeAsStringSync('{"sizes": "eu", "units": "metric"}');
    final engine = Engine.open(
      path: await store.create(name: 'Tube', body: store.standardBody()),
    );
    dynamic run(Map<String, Object?> q) =>
        jsonDecode(engine.run(stepJson: jsonEncode(q)));
    for (final (name, x, angle) in [('Front', 0, 0), ('Back', 600, 180)]) {
      final made = run({
        'type': 'panel.create_rect',
        'name': name,
        'origin': [x, 0],
        'width': 500,
        'height': 500,
      })['created'];
      run({
        'type': 'panel.place',
        'panel': made[0],
        'angle_deg': angle,
        'top_cm': 128,
      });
    }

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

    List straps() => [
      for (final p in run({'type': 'panel.list'}) as List)
        if ('${p['name']}'.startsWith('Strap')) p['id'],
    ];
    final strap = find.byKey(const ValueKey('bar_strap'));
    final add = find.widgetWithText(FilledButton, 'Add');
    bool canAdd() => tester.widget<FilledButton>(add).onPressed != null;
    Color? edgeOf(int button) => tester
        .widget<OutlinedButton>(find.byKey(Key('pick-$button')))
        .style
        ?.side
        ?.resolve({})
        ?.color;
    final prompt = find.text('Click a point on an edge');

    Future<void> openStrap() async {
      await tester.tap(strap);
      await frames(3);
      // Off the pattern, by its title.
      final title = find.descendant(
        of: find.byType(AppDialog),
        matching: find.byType(Text),
      );
      await tester.drag(title.first, const Offset(2000, 2000));
      await frames(3);
    }

    // From the point clicked on the front; Escape gives up.
    await tester.tapAt(onBoard(160, 500));
    await frames(5);
    await openStrap();
    expect(prompt, findsOneWidget);
    expect(canAdd(), isFalse);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await frames(3);
    expect(prompt, findsNothing);
    expect(straps(), isEmpty);

    // With nothing picked: the front, then the back's button is active.
    engine.select(panels: []);
    await tester.tapAt(onBoard(550, 250));
    await frames(5);
    await openStrap();
    expect(prompt, findsNWidgets(2));
    final accent = edgeOf(0);
    expect(edgeOf(1), isNot(accent));
    await tester.tapAt(onBoard(100, 500));
    await frames(5);
    expect(prompt, findsOneWidget);
    expect(edgeOf(1), accent);
    // The front's again: another click moves its point.
    await tester.tap(find.byKey(const Key('pick-0')));
    await frames(3);
    expect(edgeOf(0), accent);
    await tester.tapAt(onBoard(160, 500));
    await frames(5);
    expect(prompt, findsOneWidget);
    expect(edgeOf(1), accent);
    await tester.tapAt(onBoard(940, 500));
    await frames(5);
    expect(canAdd(), isTrue);
    await tester.tap(add);
    await frames();
    expect(straps(), hasLength(2));
    final got = run({'type': 'strap.get', 'panel': straps().first});
    expect(got['width_mm'], 10.0);
    expect(got['panels'], hasLength(2));

    // The strap is picked: its width, for both.
    final width = find.byKey(const Key('strap-width_mm'));
    await tester.ensureVisible(width);
    await frames(3);
    await tester.enterText(width, '2');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await frames();
    for (final id in straps()) {
      expect(run({'type': 'strap.get', 'panel': id})['width_mm'], 20.0);
    }

    // Cut too long, then measured on the body again.
    num length() =>
        run({'type': 'strap.get', 'panel': straps().first})['length_mm'] as num;
    final cut = length();
    run({'type': 'strap.set', 'panels': straps(), 'length_mm': 700});
    final onBody = find.byKey(const Key('strap-on-body'));
    await tester.ensureVisible(onBody);
    await frames(3);
    await tester.tap(onBody);
    await frames();
    expect(length(), closeTo(cut, 3));

    // A piece added joins the selected piece's garment, then the one
    // picked in the list, not the newest.
    String garmentOf(Object? panel) =>
        (run({'type': 'panel.list'}) as List).firstWhere(
              (p) => p['id'] == panel,
            )['garment']
            as String;
    final first = garmentOf(straps().first);
    run({'type': 'garment.add', 'name': 'Second'});
    Future<Object?> added() async {
      await tester.sendKeyEvent(LogicalKeyboardKey.keyR);
      await frames();
      return (run({'type': 'panel.list'}) as List).last['id'];
    }

    expect(garmentOf(await added()), first);
    engine.select(panels: []);
    await tester.tapAt(onBoard(550, 250));
    await frames();
    await tester.tap(find.byKey(ValueKey('garmentLine:$first')));
    await frames();
    expect(garmentOf(await added()), first);
  });
}
