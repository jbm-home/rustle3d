// The right panel (spec 63): the garments listed with their pieces, folded
// one by one or all at once, their menus, and the settings of what is
// picked.

import 'dart:convert';
import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

/// An outfit of a skirt and a garment of one piece, opened in the app.
class Outfit {
  Outfit(this.tester);

  final WidgetTester tester;
  late final String dir;
  late final Engine engine;

  dynamic run(Map<String, Object?> step) =>
      jsonDecode(engine.run(stepJson: jsonEncode(step)));

  List<Map> get garments =>
      (run({'type': 'project.summary'})['garments'] as List).cast<Map>();
  List<Map> get panels =>
      (run({'type': 'project.summary'})['panels'] as List).cast<Map>();
  List<String> piecesOf(String garment) => [
    for (final p in panels)
      if (p['garment'] == garment) p['id'] as String,
  ];

  Future<void> frames([int n = 12]) async {
    for (var i = 0; i < n; i++) {
      await tester.pump(const Duration(milliseconds: 40));
    }
  }

  Future<void> tap(String key, {int buttons = kPrimaryButton}) async {
    final target = find.byKey(ValueKey(key));
    await tester.ensureVisible(target);
    await frames(2);
    await tester.tap(target, buttons: buttons);
    await frames();
  }

  /// Click the board at a point of the pattern (mm); its view's id is
  /// found by trying the few there are.
  Future<void> clickBoard(double x, double y) async {
    final board = tester.getRect(
      find.byWidgetPredicate((w) => w is RustView && w.kind == ViewKind.board),
    );
    final ratio = RustView.pixelRatio(tester.view.devicePixelRatio);
    for (var view = 0; view < 8; view++) {
      final px = engine.toView(view: view, xMm: x, yMm: y);
      if (px == null) continue;
      final at = board.topLeft + Offset(px[0], px[1]) / ratio;
      if (!board.contains(at)) continue;
      await tester.tapAt(at);
      await frames();
      if (engine.selection().isNotEmpty) return;
    }
  }

  Future<void> open() async {
    dir = Directory.systemTemp.createTempSync('r3d').path;
    File('$dir/tour-seen').createSync();
    final store = ProjectStore(projectsDir: dir, libraryDir: dir);
    engine = Engine.open(
      path: await store.create(
        name: 'Outfit',
        body: store.standardBody(),
        template: 'a_line_skirt',
      ),
    );
    run({'type': 'garment.add', 'name': 'Cape'});
    final cape = garments.last['id'];
    final piece = run({
      'type': 'panel.create_rect',
      'name': 'Yoke',
      'origin': [1500, 0],
      'width': 300,
      'height': 200,
    })['created'][0];
    run({'type': 'panel.set_garment', 'panel': piece, 'garment': cape});
    await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
    for (var i = 0; i < 400; i++) {
      await frames(1);
      if (find.byType(ModalBarrier).evaluate().isEmpty) break;
    }
    await frames(5);
  }
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('the garments fold, and their pieces are picked there', (
    tester,
  ) async {
    final o = Outfit(tester);
    await o.open();
    final [skirt, cape] = [for (final g in o.garments) g['id'] as String];
    final piece = o.piecesOf(skirt).first;
    final yoke = o.piecesOf(cape).single;
    Finder line(String id) => find.byKey(ValueKey('pieceLine:$id'));

    // They come folded; all unfold, then fold, at once.
    expect(line(piece), findsNothing);
    await o.tap('foldAll');
    expect(line(piece), findsOneWidget);
    expect(line(yoke), findsOneWidget);
    // The skirt's mirror copy has its sign.
    expect(find.byIcon(Icons.flip_rounded), findsWidgets);
    await o.tap('foldAll');
    expect(line(piece), findsNothing);
    expect(line(yoke), findsNothing);

    // A piece selected elsewhere shows: its garment alone unfolds.
    await o.clickBoard(1650, 100);
    expect(o.engine.selection(), [yoke]);
    expect(line(yoke), findsOneWidget);
    expect(line(piece), findsNothing);
    await o.tap('garmentFold:$skirt');
    expect(line(piece), findsOneWidget);

    // A click selects a piece alone; Ctrl (⌘) adds one; again, it goes.
    await o.tap('pieceLine:$piece');
    expect(o.engine.selection(), [piece]);
    expect(find.byKey(const Key('seam-allowance')), findsOneWidget);
    final other = o.piecesOf(skirt)[1];
    final key = Platform.isMacOS
        ? LogicalKeyboardKey.metaLeft
        : LogicalKeyboardKey.controlLeft;
    await tester.sendKeyDownEvent(key);
    await o.tap('pieceLine:$other');
    expect(o.engine.selection(), [piece, other]);
    await o.tap('pieceLine:$other');
    await tester.sendKeyUpEvent(key);
    expect(o.engine.selection(), [piece]);
    await o.tap('pieceLine:$piece');
    expect(o.engine.selection(), isEmpty);
  });

  testWidgets('a garment picked, its menu, and the Delete key', (tester) async {
    final o = Outfit(tester);
    await o.open();
    final [skirt, cape] = [for (final g in o.garments) g['id'] as String];

    // The project's settings, then the garment's, and back.
    expect(find.text('Add a size range'), findsOneWidget);
    await o.tap('garmentLine:$cape');
    expect(find.text('Add a size range'), findsNothing);
    expect(find.byKey(const Key('fabric')), findsOneWidget);

    // Delete never deletes a garment.
    await tester.sendKeyEvent(LogicalKeyboardKey.delete);
    await o.frames();
    expect(o.garments, hasLength(2));
    await o.tap('garmentLine:$cape');
    expect(find.text('Add a size range'), findsOneWidget);

    // The layers, from ⋯; one step to undo.
    await o.tap('garmentMenu:$cape');
    await o.tap('wearUnder:$cape');
    expect([for (final g in o.garments) g['id']], [cape, skirt]);
    o.run({'type': 'history.undo'});
    expect([for (final g in o.garments) g['id']], [skirt, cape]);

    // Renamed from a right click.
    await o.tap('garmentLine:$cape', buttons: kSecondaryButton);
    await o.tap('renameGarment:$cape');
    await tester.enterText(find.byKey(const Key('piece-name-field')), 'Shawl');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await o.frames();
    expect(o.garments.last['name'], 'Shawl');

    // Its piece moved to the skirt.
    final yoke = o.piecesOf(cape).single;
    await o.tap('garmentFold:$cape');
    await o.tap('pieceMenu:$yoke');
    await o.tap('moveTo:$skirt');
    expect(o.piecesOf(skirt), contains(yoke));

    // A blank garment is picked once added.
    await o.tap('addGarment');
    await o.tap('blankGarment');
    expect(o.garments, hasLength(3));
    expect(find.byKey(const Key('fabric')), findsOneWidget);
    expect(find.text('Garment 3'), findsNWidgets(2));
  });
}
