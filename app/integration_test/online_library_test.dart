// The online pattern library in the app (spec 47): the Online tab lists a
// catalogue, one click downloads a pattern into My patterns and adds it to
// the open project; a catalogue that cannot be reached is said so, and
// the Library tab still works.

import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rustle3d/src/design/tokens.dart';
import 'package:rustle3d/src/i18n.dart';
import 'package:rustle3d/src/pattern_library.dart';
import 'package:rustle3d/src/rust/api/engine.dart';
import 'package:rustle3d/src/rust/api/library.dart';
import 'package:rustle3d/src/rust/frb_generated.dart';

/// A 1 × 1 PNG.
final _png = base64Decode(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
);

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  /// A project with an A-line skirt, its library at `user`.
  Future<Engine> skirtProject(WidgetTester tester, String dir) async {
    final engine = Engine.open(path: '$dir/Skirt.r3d');
    await tester.runAsync(
      () => engine.runLong(
        stepJson: jsonEncode({
          'type': 'template.apply',
          'template': 'a_line_skirt',
        }),
      ),
    );
    return engine;
  }

  List<dynamic> garments(Engine engine) => jsonDecode(
    engine.run(stepJson: '{"type":"project.summary"}'),
  )['garments'];

  /// The library dialog over a bare app, opened.
  Future<void> openLibrary(
    WidgetTester tester,
    Engine engine,
    String user,
    String source,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: buildTheme(false),
        localizationsDelegates: const [
          L.delegate,
          ...GlobalMaterialLocalizations.delegates,
        ],
        supportedLocales: L.supportedLocales,
        locale: const Locale('en'),
        home: Scaffold(
          body: Builder(
            builder: (context) => TextButton(
              key: const ValueKey('open'),
              onPressed: () => showPatternLibrary(
                context,
                engine: engine,
                libraryDir: user,
                onlineSource: source,
                add: (step) => engine.runLong(stepJson: jsonEncode(step)),
              ),
              child: const Text('open'),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.byKey(const ValueKey('open')));
    for (var i = 0; i < 12; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
  }

  Future<void> waitFor(WidgetTester tester, bool Function() done) async {
    for (var i = 0; i < 200 && !done(); i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 100)),
      );
      await tester.pump();
    }
  }

  testWidgets('a pattern of the catalogue is downloaded and added', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = await skirtProject(tester, dir);

    // The maintainer's catalogue: the skirt, exported as a pattern file.
    final maintainer = '$dir/maintainer';
    await tester.runAsync(() => engine.setLibrary(libraryDir: maintainer));
    engine.run(
      stepJson: jsonEncode({
        'type': 'library.save',
        'garment': garments(engine).first['id'],
        'name': 'Online skirt',
        'kind': 'dresses_and_skirts',
      }),
    );
    final site = Directory('$dir/site')..createSync();
    final file = '${site.path}/online-skirt.r3dp';
    await tester.runAsync(
      () => exportLibraryPattern(
        libraryDir: maintainer,
        name: 'Online skirt',
        archive: file,
      ),
    );
    final bytes = File(file).readAsBytesSync();
    File('${site.path}/online-skirt.png').writeAsBytesSync(_png);
    File('${site.path}/index.json').writeAsStringSync(
      jsonEncode({
        'format': 'rustle3d.library',
        'version': 1,
        'patterns': [
          {
            'id': 'online-skirt',
            'file': 'online-skirt.r3dp',
            'picture': 'online-skirt.png',
            'bytes': bytes.length,
            'sha256': sha256.convert(bytes).toString(),
            'manifest': {
              'format': 'rustle3d.pattern',
              'version': 1,
              'app_version': '26.12.2',
              'name': 'Online skirt',
              'kind': 'dresses_and_skirts',
              'template': 'a_line_skirt',
              'object': false,
              'to_measure': true,
              'fabric': 'cotton',
              'color': '#3366AA',
              'print': false,
              'chart': 'women',
              'sizes': ['36', '38', '40'],
              'base_size': '38',
              'yardage': null,
              'pieces': 2,
            },
          },
        ],
      }),
    );

    final user = '$dir/user';
    await tester.runAsync(() => engine.setLibrary(libraryDir: user));
    await openLibrary(tester, engine, user, site.path);

    // The catalogue is asked only once the tab is opened.
    expect(find.text('Online skirt'), findsNothing);
    await tester.tap(find.byKey(const ValueKey('libraryTabOnline')));
    final tile = find.byKey(const ValueKey('libraryOnline:online-skirt'));
    await waitFor(tester, () => tile.evaluate().isNotEmpty);
    expect(tile, findsOneWidget);
    expect(find.textContaining('36–40'), findsOneWidget);

    // One click: downloaded into My patterns, added to the project.
    await tester.tap(tile);
    await waitFor(tester, () => garments(engine).length == 2);
    expect(garments(engine), hasLength(2));
    final mine = jsonDecode(libraryPatterns(libraryDir: user)) as List;
    expect(mine.map((m) => m['name']), ['Online skirt']);
    expect(mine.first['online']['id'], 'online-skirt');
  });

  testWidgets('a catalogue that cannot be reached is said so', (
    tester,
  ) async {
    final dir = Directory.systemTemp.createTempSync('r3d').path;
    final engine = await skirtProject(tester, dir);
    final user = '$dir/user';
    await tester.runAsync(() => engine.setLibrary(libraryDir: user));
    await openLibrary(tester, engine, user, '$dir/nowhere');

    await tester.tap(find.byKey(const ValueKey('libraryTabOnline')));
    final retry = find.byKey(const ValueKey('libraryOnlineRetry'));
    await waitFor(tester, () => retry.evaluate().isNotEmpty);
    expect(retry, findsOneWidget);

    // The library itself is unaffected.
    await tester.tap(find.byKey(const ValueKey('libraryTabMine')));
    for (var i = 0; i < 12; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
    expect(find.byKey(const ValueKey('libraryBuiltin:jeans')), findsOneWidget);
  });
}
