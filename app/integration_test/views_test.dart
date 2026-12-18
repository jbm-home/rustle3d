// Maximized views: the board or the 3D view takes the space of both; the
// drape pauses while the 3D view is hidden and goes on when it is back.
// And the buttons over the 3D view keep clear of each other.

import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:rustle3d/main.dart';
import 'package:rustle3d/src/i18n.dart';
import 'package:rustle3d/src/projects.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';
import 'package:rustle3d/src/views/rust_view.dart';

/// Where each size is saved as a PNG, for a visual review.
const captureDir = String.fromEnvironment('R3D_CAPTURE');

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('maximize a view, the drape pauses and goes on', (tester) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = Engine.open(path: '$dir/Skirt.r3d');
    engine.run(
      stepJson: jsonEncode({
        'type': 'template.apply',
        'template': 'a_line_skirt',
      }),
    );
    File('$dir/tour-seen').createSync();
    await tester.pumpWidget(
      Rustle3dApp(
        store: ProjectStore(projectsDir: dir, libraryDir: dir),
        engine: engine,
      ),
    );
    Future<void> settle() async {
      for (var i = 0; i < 10; i++) {
        await tester.pump(const Duration(milliseconds: 50));
      }
    }

    await settle();
    Finder view(ViewKind kind) =>
        find.byWidgetPredicate((w) => w is RustView && w.kind == kind);
    final board = view(ViewKind.board);
    final garment = view(ViewKind.garment);
    final boardWidth = tester.getSize(board).width;

    await engine.runSimulation(running: true);
    await settle();

    // The board takes both views' space; the hidden drape pauses.
    await tester.tap(find.byKey(const ValueKey('maximizeView')).first);
    await settle();
    expect(garment, findsNothing);
    expect(tester.getSize(board).width, greaterThan(boardWidth * 1.8));
    expect(engine.simulationStatus().running, isFalse);

    // Back to both views: the drape goes on.
    await tester.tap(find.byKey(const ValueKey('restoreViews')));
    await settle();
    expect(garment, findsOneWidget);
    expect(engine.simulationStatus().running, isTrue);

    // The 3D view maximized keeps draping; M brings both views back.
    await tester.tap(find.byKey(const ValueKey('maximizeView')).last);
    await settle();
    expect(board, findsNothing);
    expect(engine.simulationStatus().running, isTrue);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyM);
    await settle();
    expect(board, findsOneWidget);
    expect(garment, findsOneWidget);

    // A drape paused by the user stays paused when the views come back.
    await engine.runSimulation(running: false);
    await tester.tap(find.byKey(const ValueKey('maximizeView')).first);
    await settle();
    await tester.tap(find.byKey(const ValueKey('restoreViews')));
    await settle();
    expect(engine.simulationStatus().running, isFalse);
  });

  // The title and the buttons over the 3D view, and the top bar's, from
  // the smallest window to a wide one, in every language.
  for (final (code, _) in languages) {
    testWidgets('$code: nothing overlaps over the 3D view', (tester) async {
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final dir = Directory.systemTemp.createTempSync('r3d').path;
      LanguageMemory(dir).code = code;
      File('$dir/tour-seen').createSync();
      final l = await L.delegate.load(Locale(code));
      final store = ProjectStore(projectsDir: dir, libraryDir: dir);
      final path = await tester.runAsync(
        () => store.create(
          name: 'Robe Asym',
          body: store.standardBody(),
          template: 'a_line_skirt',
          pieceNames: pieceNames(l),
        ),
      );
      final engine = Engine.open(path: path!);
      // A skin: the underwear button shows too.
      engine.run(
        stepJson: jsonEncode({'type': 'avatar.set_skin', 'skin': 'medium'}),
      );
      for (final size in const [
        Size(960, 640),
        Size(1152, 720),
        Size(1280, 800),
        Size(1440, 900),
        Size(1920, 1080),
      ]) {
        tester.view.physicalSize = size;
        await tester.pumpWidget(Rustle3dApp(store: store, engine: engine));
        for (var i = 0; i < 10; i++) {
          await tester.pump(const Duration(milliseconds: 50));
        }
        final view = tester.getRect(
          find.byWidgetPredicate(
            (w) => w is RustView && w.kind == ViewKind.garment,
          ),
        );
        final shown = {
          'title': find.text('3D'),
          'front': find.text(l.camFront),
          'three quarters': find.text('¾'),
          'simulate': find.text(l.simulate),
          for (final key in [
            'untangleButton',
            'motionButton',
            'fitButton',
            'underwearButton',
            'photoButton',
            'frameBody',
          ])
            key: find.byKey(ValueKey(key)),
        }.map((name, f) => MapEntry(name, tester.getRect(f)));
        for (final MapEntry(key: a, value: ra) in shown.entries) {
          expect(
            view.contains(ra.topLeft) && view.contains(ra.bottomRight),
            isTrue,
            reason: '$a out of the 3D view at $size',
          );
          for (final MapEntry(key: b, value: rb) in shown.entries) {
            if (a == b) continue;
            expect(ra.overlaps(rb), isFalse, reason: '$a on $b at $size');
          }
        }
        // The top bar too: its last button is in the window (and nothing
        // overflows, which fails the test by itself).
        final theme = tester.getRect(find.byIcon(Icons.dark_mode_outlined));
        expect(theme.right, lessThan(size.width), reason: 'top bar at $size');
        if (captureDir.isEmpty) continue;
        final root = tester.binding.renderViews.first;
        await tester.runAsync(() async {
          // ignore: invalid_use_of_protected_member
          final layer = root.debugLayer! as OffsetLayer;
          final image = await layer.toImage(Offset.zero & root.size);
          final png = await image.toByteData(format: ui.ImageByteFormat.png);
          File('$captureDir/$code-${size.width.round()}.png')
            ..createSync(recursive: true)
            ..writeAsBytesSync(png!.buffer.asUint8List());
        });
      }
      await tester.pumpWidget(const SizedBox());
    });
  }
}
