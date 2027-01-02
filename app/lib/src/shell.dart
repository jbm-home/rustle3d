// The main window: top bar, tool rail, the 2D board and the 3D view side by
// side, the inspector and the status bar (docs/ux.md §4).

import 'dart:async';
import 'dart:convert';
import 'dart:math' show atan2, cos, max, min, pi, sin, sqrt, sqrt1_2, tan;
import 'dart:typed_data';

import 'package:file_selector/file_selector.dart';
import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter/gestures.dart'
    show DragStartBehavior, PointerDeviceKind;
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'design/dialog.dart';
import 'agent_activity.dart';
import 'agents.dart';
import 'body_check.dart';
import 'body_panel.dart';
import 'body_picker.dart';
import 'busy.dart';
import 'design/tokens.dart';
import 'fabric_picker.dart';
import 'file_stem.dart';
import 'i18n.dart';
import 'learn.dart';
import 'motion_library.dart';
import 'panel_memory.dart';
import 'pattern_library.dart';
import 'photo.dart';
import 'projector.dart';
import 'region.dart';
import 'stuffing.dart';
import 'techpack.dart';
import 'tour.dart';
import 'versions.dart';
import 'rust/api/engine.dart';
import 'rust/api/library.dart';
import 'start_screen.dart' show Logo;
import 'views/rust_view.dart';

part 'marker.dart';
part 'game_export.dart';
part 'model_export.dart';
part 'ease.dart';
part 'refit.dart';
part 'facing.dart';
part 'spread.dart';
part 'lapel.dart';
part 'print_match.dart';
part 'fit.dart';
part 'sketch.dart';
part 'action_bar.dart';
part 'layer_settings.dart';
part 'measured_fabric.dart';
part 'colour_picker.dart';
part 'cloth_settings.dart';
part 'binding.dart';
part 'picking.dart';
part 'garment_list.dart';
part 'placed_images.dart';
part 'right_panel.dart';
part 'settings_tabs.dart';

class Shell extends StatefulWidget {
  const Shell({
    super.key,
    required this.engine,
    required this.libraryDir,
    this.project,
    required this.dark,
    required this.onToggleTheme,
    required this.language,
    required this.onLanguage,
    required this.onHome,
  });

  /// The open project. The shell owns it: it disposes it when it goes,
  /// after its views (they leave first, at the end of the transition
  /// back to the start screen).
  final Engine engine;

  /// The user's libraries (body presets).
  final String libraryDir;

  /// The project's folder, to find its garments folded as they were left.
  final String? project;
  final bool dark;
  final VoidCallback onToggleTheme;

  /// The UI language's code, and how to change it.
  final String language;
  final ValueChanged<String> onLanguage;

  /// Back to the start screen.
  final VoidCallback onHome;

  @override
  State<Shell> createState() => _ShellState();
}

class _ShellState extends State<Shell> {
  /// The right panel's width, divider and folding, kept between sessions.
  late final _layout = PanelMemory(widget.libraryDir, project: widget.project);

  Map<String, dynamic> _summary = const {};

  /// The imported body's check (`avatar.check`); `null` with the
  /// built-in body.
  Map<String, dynamic>? _bodyCheck;

  /// The imported body's arrangement points are drawn in the 3D view.
  bool _showPoints = false;
  List<String> _selection = const [];

  /// The garment picked in the right panel's list, or [_bodyLine], none
  /// while a piece is selected; and the garments that show their pieces
  /// there.
  String? _garment;
  late Set<String> _unfolded = _layout.unfolded;

  void _unfold(Set<String> garments) {
    _unfolded = garments;
    _layout
      ..unfolded = garments
      ..save();
  }

  /// The tab last chosen for the project, the body, a garment and a piece.
  Map<String, String> _tabs = const {};

  /// The body's settings, with what is typed there and not applied.
  late final _bodyEdit = BodyEdit(
    engine: widget.engine,
    libraryDir: widget.libraryDir,
    onChanged: _refresh,
  );

  /// Counts the refreshes: the body's settings are read again after one.
  int _revision = 0;

  void _showTab(String kind, String tab) =>
      setState(() => _tabs = {..._tabs, kind: tab});
  Map<String, dynamic>? _panel;
  List<dynamic> _pins = const [];
  List<dynamic> _seams = const [];

  /// The flounce dialog's last kind (0 gathered, 1 circular), fullness (%)
  /// and flare (°): it opens with them again.
  ({int kind, double fullness, double flare}) _lastFlounce = (
    kind: 0,
    fullness: 150,
    flare: 360,
  );

  /// Each seam's number is written by its two sides on the board.
  bool _seamNumbers = false;
  String? _edge;

  /// The Button tool's first click: the piece and the point (mm) where
  /// the button goes.
  (String, Offset)? _buttonFirst;

  /// Where the Select tool last pressed (mm, and mm per pixel): the point
  /// of the edge it picked.
  (Offset, double)? _pressed;

  /// What is picked on the board besides corners: edges, notches (with
  /// where they are) and construction lines.
  List<String> _edges = const [];
  List<PickedPoint> _notches = const [];
  List<String> _guides = const [];

  /// Every construction line (`guide.list`), to show those picked.
  List<dynamic> _guideList = const [];

  /// Every piece's constraints (`constraint.list`), drawn on the board;
  /// the selected piece's, and how constrained it is, in the inspector.
  List<dynamic> _allConstraints = const [];
  List<dynamic> _constraints = const [];
  List<dynamic> _constraintGroups = const [];

  /// A dimension just added from the action bar: its value field opens
  /// where its label is drawn.
  String? _fieldFor;

  /// Where each dimension's label was drawn (board pixels).
  final List<(Map<String, dynamic>, Rect)> _labelRects = [];

  /// A label being dragged: the dimension, its offset when pressed (mm),
  /// where it was pressed (mm), and whether it moved.
  (Map<String, dynamic>, Offset, Offset, bool)? _labelDrag;
  String _tool = 'select';

  /// The undo history: every step's command name, oldest first, and how
  /// many are done.
  /// The linked facings, and the name of the piece each follows; those the
  /// last change unlinked.
  Map<String, String> _facings = const {};
  Set<String> _unlinked = const {};

  List<String> _history = const [];
  int _historyAt = 0;

  // Performance readouts, smoothed and refreshed twice a second.
  double _boardMs = 0;
  double _garmentMs = 0;
  int _frames = 0;
  double _fps = 0;
  SimStatus? _sim;

  /// The photo shown in the 3D view (while it refines, and after).
  PhotoStatus? _photo;

  /// How the last photo was refined.
  PhotoChoice _photoChoice = const PhotoChoice();

  /// The file of the video shown in [_photo], when it is one.
  String? _videoName;

  /// The photo's size, given back when leaving the video.
  (int, int)? _photoSize;

  /// Whether a video is being made: the scene's panel waits for it.
  bool get _filming => _videoName != null && !(_photo?.finished ?? true);

  /// The photo scene's settings, while it is open (its panel replaces
  /// the inspector and the 3D view shows the photo as it will be).
  SceneSettings? _scene;
  final _clock = Stopwatch()..start();

  /// AI agents: whether they may connect, and the changes they made (the
  /// views refresh when it moves).
  AgentStatus _agent = AgentStatus.off;
  BigInt _agentChanges = BigInt.zero;

  /// Asks for both several times a second: an agent connects and works
  /// while the views may be still (its long actions hold the project, so
  /// nothing redraws).
  Timer? _agentPoll;

  /// Refreshes the render rate and the simulation's state. A timer, not
  /// the 3D frames: an unchanged view draws none.
  Timer? _statusPoll;

  /// The view taking the space of both views, if one does.
  ViewKind? _maximized;

  /// The drape was paused because the 3D view went out of sight: it goes
  /// on when the view comes back.
  bool _resumeDrape = false;

  /// The view under the pointer, which the shortcut maximizes.
  ViewKind _hovered = ViewKind.board;

  /// Bumped to fit the board to its pattern again.
  final _fitBoard = ValueNotifier(0);

  /// Where the window's one-key shortcuts listen: a press on a view gives
  /// the keys back to them (after typing in a field, say).
  final _keys = FocusNode(debugLabel: 'shortcuts');

  /// The tool's dialog that is open (spec 70): only the views answer.
  ({
    WidgetBuilder builder,
    _Picking picking,
    Completer<Map<String, Object?>?> answer,
    Offset corner,
  })?
  _asking;

  /// Open a tool's dialog over the views, whose clicks go to `picking`; the
  /// step it makes, null when cancelled.
  Future<Map<String, Object?>?> _askTool(
    _Picking picking,
    WidgetBuilder builder,
  ) {
    final view = _maximized == ViewKind.garment ? _tourGarment : _tourPattern;
    final box = view.currentContext?.findRenderObject();
    final corner = box is RenderBox
        ? box.localToGlobal(Offset(box.size.width - Space.m, Space.m))
        : Offset.zero;
    final answer = Completer<Map<String, Object?>?>();
    setState(
      () => _asking = (
        builder: builder,
        picking: picking,
        answer: answer,
        corner: corner,
      ),
    );
    return answer.future;
  }

  void _closeTool(Object? answer) {
    final asking = _asking;
    if (asking == null) return;
    setState(() => _asking = null);
    _keys.requestFocus();
    asking.answer.complete(answer as Map<String, Object?>?);
    // The dialog listens to it until it is gone.
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => asking.picking.dispose(),
    );
  }

  /// A press on a view gives the keys to the tools, unless a tool's
  /// dialog has them.
  void _viewPressed() {
    if (_asking == null) _keys.requestFocus();
  }

  /// When nothing in the window has the keys any more (a field let them
  /// go, or was removed while typing in it), they go back to the tools.
  void _keepKeys() {
    final focus = FocusManager.instance.primaryFocus;
    if (focus != null && focus == _keys.enclosingScope) _keys.requestFocus();
  }

  /// The body is being fitted to new measurements (the 3D view shows the
  /// old one meanwhile).
  bool _fitting = false;

  /// The fit map colouring the cloth (`strain`, `gap`), its legend, and
  /// the timer that refreshes the legend's tightest value.
  String _clothView = 'fabric';
  FitLegend? _fitLegend;
  Timer? _fitPoll;

  /// The tape measure's last reading round the cloth (Tape measure tool).
  TapeReading? _tape;

  /// The tape measures a length between two points, not round.
  bool _tapeLength = false;

  /// The length's first point (m), while the second is awaited.
  List<double>? _lengthFrom;

  /// The last length measured.
  LengthReading? _length;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_keepKeys);
    // Saved patterns, for the app's and attached agents' library steps.
    widget.engine.setLibrary(libraryDir: widget.libraryDir);
    _refresh();
    _agentPoll = Timer.periodic(
      const Duration(milliseconds: 200),
      (_) => _pollAgents(),
    );
    _statusPoll = Timer.periodic(
      const Duration(milliseconds: 500),
      (_) => _pollStatus(),
    );
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _maybeTour();
      // The garment placed around the body, ready to simulate (the body is
      // fitted first: seconds on the first project opened).
      if (!(_guard(widget.engine.simulationStatus)?.loaded ?? true)) {
        _drape(widget.engine.resetSimulation, title: context.l.busyOpening);
      }
    });
  }

  @override
  void dispose() {
    // The project closes under a tool's dialog: nothing is done.
    _asking
      ?..answer.complete()
      ..picking.dispose();
    _bodyEdit.dispose();
    FocusManager.instance.removeListener(_keepKeys);
    _keys.dispose();
    _fitBoard.dispose();
    _agentPoll?.cancel();
    _statusPoll?.cancel();
    _fitPoll?.cancel();
    widget.engine.dispose();
    super.dispose();
  }

  /// An agent's change: show it at once; and whether one is connected.
  void _pollAgents() {
    if (!mounted) return;
    final changes = _guard(widget.engine.agentChanges);
    if (changes != null && changes != _agentChanges) {
      _agentChanges = changes;
      _refresh();
    }
    final agent = _guard(widget.engine.agentStatus) ?? AgentStatus.off;
    if (agent != _agent) setState(() => _agent = agent);
    final fitting = _guard(widget.engine.bodyFitting) ?? false;
    if (fitting != _fitting) setState(() => _fitting = fitting);
    // An agent may start the drape while the 3D view is out of sight.
    if (_maximized == ViewKind.board) _pauseHidden();
  }

  /// Let `view` take the space of both views, or (`null`) show both.
  void _maximize(ViewKind? view) {
    if (view == _maximized) return;
    setState(() => _maximized = view);
    if (view == ViewKind.board) {
      _pauseHidden();
    } else if (_resumeDrape) {
      _resumeDrape = false;
      _setRunning(true);
    }
  }

  void _toggleMaximized(ViewKind view) =>
      _maximize(_maximized == null ? view : null);

  /// Pause a running drape while the 3D view is hidden; it goes on when
  /// the view comes back.
  void _pauseHidden() {
    final status = _guard(widget.engine.simulationStatus);
    if (status == null) return;
    if (status.running) {
      _resumeDrape = true;
      _drape(() => widget.engine.runSimulation(running: false));
    } else if (status != _sim) {
      setState(() => _sim = status);
    }
  }

  /// What went wrong with the drape, if anything: pins that keep it from
  /// going on, a piece that gave way, or pieces that fell off the body.
  Widget? _drapeNotice(L l) {
    final sim = _sim;
    if (sim == null) return null;
    if (sim.refusedPins.isNotEmpty) {
      return _DrapeNotice(
        key: const ValueKey('refusedPins'),
        icon: Icons.push_pin_rounded,
        text: [
          if (sim.pinsFar.isNotEmpty) l.pinsFar(sim.pinsFar),
          if (sim.pinsInBody.isNotEmpty) l.pinsInBody(sim.pinsInBody),
          if (sim.pinsApart.isNotEmpty) l.pinsApart(sim.pinsApart),
          l.pinsPaused,
        ].join('\n'),
      );
    }
    if (sim.blewUp.isNotEmpty) {
      return _DrapeNotice(
        key: const ValueKey('blewUp'),
        icon: Icons.warning_amber_rounded,
        text: l.blewUp(sim.blewUp),
      );
    }
    if (sim.fallen.isNotEmpty) {
      return _DrapeNotice(
        key: const ValueKey('fallen'),
        icon: Icons.south_rounded,
        text: l.fallenPieces(sim.fallen),
      );
    }
    return null;
  }

  /// Shows or hides the underwear of a body in a skin tone (spec 58);
  /// none for the dress form or an imported body.
  Widget? _underwearToggle(L l) {
    final avatar = _summary['avatar'] as Map<String, dynamic>?;
    if (avatar == null ||
        avatar['skin'] == 'mannequin' ||
        avatar['imported'] == true) {
      return null;
    }
    final shown =
        (avatar['underwear'] as Map<String, dynamic>?)?['shown'] as bool? ??
        true;
    return _Pill(
      child: _IconAction(
        key: const ValueKey('underwearButton'),
        icon: shown ? Icons.checkroom_rounded : Icons.checkroom_outlined,
        tip: shown ? l.underwearHide : l.underwearShow,
        onTap: () {
          _run({'type': 'avatar.set_underwear', 'shown': !shown});
          _refresh();
        },
      ),
    );
  }

  /// Show the body's settings under one of their tabs.
  void _showBody(String tab) {
    _tabs = {..._tabs, _bodyLine: tab};
    _pickGarment(_bodyLine);
  }

  /// The standard body new projects start with (a garment again).
  Map<String, dynamic> _standardBody() =>
      (jsonDecode(bodyPresets(libraryDir: widget.libraryDir)) as List)
          .cast<Map<String, dynamic>>()
          .firstWhere((p) => p['name'] == 'Women M');

  /// An object project's stuffing (docs/specs/36-objects.md), null for a
  /// garment worn.
  double? get _stuffing =>
      ((_summary['object'] as Map?)?['stuffing'] as num?)?.toDouble();

  /// Fit the body or rebuild it with [step], off the UI thread (seconds).
  /// Whether it was done.
  Future<bool> _rebuildBody(Map<String, Object?> step) async {
    final l = context.l;
    try {
      await runBusy(
        context,
        widget.engine,
        l.busyBodyTitle,
        () => widget.engine.runLong(stepJson: jsonEncode(step)),
        step: l.busyBodyFit,
      );
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
      return false;
    }
    if (mounted) _refresh();
    return mounted;
  }

  /// An object made a garment again, on the standard body.
  Future<void> _wearOnBody() {
    final standard = _standardBody();
    return _rebuildBody({
      'type': 'batch',
      'label': 'object.clear',
      'commands': [
        {'type': 'object.clear'},
        {
          'type': 'avatar.set',
          'body': standard['body'],
          'preset': standard['name'],
        },
      ],
    });
  }

  /// Make the project an object: its body goes, the 3D view shows it
  /// weightless (one undo step).
  void _makeObject() {
    try {
      widget.engine.run(stepJson: '{"type":"object.set"}');
    } on ApiError catch (e) {
      _toast(context.error(e));
      return;
    }
    _refresh();
    _toast(context.l.objectMade);
  }

  /// "The body has things to check", with a way to the check.
  void _bodyNotice() {
    final l = context.l;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(l.bodyHasWarnings),
          behavior: SnackBarBehavior.floating,
          action: SnackBarAction(
            label: l.bodyMenuCheck,
            onPressed: () => _showBody('check'),
          ),
        ),
      );
  }

  /// An entry of the body's menu, in the right panel's list.
  void _onBodyMenu(String choice) {
    switch (choice) {
      case 'object':
        _makeObject();
      case 'wear':
        _wearOnBody();
      case 'import':
        _importBody();
      case 'points':
        setState(() => _showPoints = !_showPoints);
      case 'builtin':
        _builtinBody();
    }
  }

  /// Ask for a body file (OBJ, glTF, GLB, PLY, STL), import it, show its check.
  Future<void> _importBody() async {
    final l = context.l;
    final file = await _askBodyFile();
    if (file == null || !mounted) return;
    try {
      await runBusy(
        context,
        widget.engine,
        l.bodyMenuImport,
        () => widget.engine.importBody(path: file.path),
      );
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
      return;
    }
    if (!mounted) return;
    _refresh();
    _toast(l.bodyImported);
    _showBody('check');
  }

  Future<XFile?> _askBodyFile() => openFile(
    acceptedTypeGroups: [
      XTypeGroup(
        label: context.l.bodyFiles,
        extensions: const ['obj', 'gltf', 'glb', 'ply', 'stl'],
      ),
    ],
  );

  /// Drape on the built-in body again.
  Future<void> _builtinBody() async {
    final done = await _rebuildBody({'type': 'avatar.remove_mesh'});
    if (done && mounted) _toast(context.l.bodyBuiltinBack);
  }

  final _scaffold = GlobalKey<ScaffoldState>();

  // What the first-launch tour points at.
  final _tourTop = GlobalKey();
  final _tourPattern = GlobalKey();
  final _tourGarment = GlobalKey();

  // What Learn cards point at, besides the tour's areas.
  final _spotInspector = GlobalKey();

  /// The garments list, measured as its divider starts to move.
  final _list = GlobalKey();
  final _spotSimulate = GlobalKey();
  final _spotPhoto = GlobalKey();
  final _spotCameras = GlobalKey();
  final _spotTools = {'sew': GlobalKey(), 'draw': GlobalKey()};

  void _maybeTour() {
    final memory = TourMemory(widget.libraryDir);
    if (memory.seen) return;
    memory.markSeen();
    final l = context.l;
    showTour(context, [
      TourStop(_tourPattern, l.tourPatternTitle, l.tourPatternText),
      TourStop(_tourGarment, l.tourGarmentTitle, l.tourGarmentText),
      TourStop(_tourTop, l.tourHelpTitle, l.tourHelpText),
    ]);
  }

  /// A Learn card's coach marks. Only what is picked may change, for the
  /// settings it points at to show.
  void _showLearn(List<LearnStop> stops) {
    bool points(Spot spot) => stops.any((s) => s.$1 == spot);
    if (points(Spot.fabric)) {
      final first = ((_summary['garments'] as List?) ?? const []).firstOrNull;
      _tabs = {..._tabs, 'garment': 'fabric'};
      _pickGarment(first?['id'] as String?);
    } else if (points(Spot.body)) {
      _showBody('size');
    } else if (points(Spot.pins)) {
      _tabs = {..._tabs, 'project': 'drape'};
      _pickGarment(null);
    }
    // The marks point at both views.
    if (_maximized != null) {
      _maximize(null);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _showLearn(stops);
      });
      return;
    }
    showTour(context, [
      for (final (spot, title, text) in stops)
        TourStop(
          switch (spot) {
            Spot.pattern => _tourPattern,
            Spot.garment => _tourGarment,
            Spot.inspector ||
            Spot.fabric ||
            Spot.pins ||
            Spot.body => _spotInspector,
            Spot.simulate => _spotSimulate,
            Spot.cameras => _spotCameras,
            Spot.sewTool => _spotTools['sew']!,
            Spot.drawTool => _spotTools['draw']!,
            Spot.photo => _spotPhoto,
          },
          title,
          text,
        ),
    ], done: context.l.gotIt);
  }

  void _look(CameraSide side) =>
      _guard(() => widget.engine.lookFrom(side: side));

  /// Steps that can take seconds: drafting a template or a size range in
  /// every size, fitting a body to new measurements.
  static const _longSteps = {
    'template.apply',
    'library.add',
    'grading.use_chart',
    'grading.set_sizes',
    'grading.show_size',
    'avatar.set',
    'garment.redraft',
  };

  /// Run a step that can take seconds off the UI thread, showing its
  /// progress; the user may stop it (nothing changes then).
  Future<dynamic> _runLong(Map<String, Object?> step) async {
    final l = context.l;
    final title = switch (step['type']) {
      'template.apply' => l.busyTemplate,
      'library.add' => l.busyLibraryAdd,
      'avatar.set' => l.busyBodyTitle,
      'garment.redraft' => l.busyRedraft,
      'garment.refit' => l.busyRefit,
      _ => l.busySizesTitle,
    };
    try {
      final out = await runBusy(
        context,
        widget.engine,
        title,
        () => widget.engine.runLong(stepJson: jsonEncode(step)),
        cancellable: true,
      );
      return jsonDecode(out);
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
      return null;
    }
  }

  /// Lay the pieces out on the board in `shape` (`pattern.arrange`) and
  /// show them all.
  void _arrangeBoard(Object shape) {
    if (_run({'type': 'pattern.arrange', 'shape': shape}) == null) return;
    _refresh();
    _fitBoard.value++;
  }

  /// Run `step`; `dragging`: one move of a drag, saved on release.
  dynamic _run(Map<String, Object?> step, {bool dragging = false}) {
    final json = jsonEncode(step);
    try {
      return jsonDecode(
        dragging
            ? widget.engine.runDragging(stepJson: json)
            : widget.engine.run(stepJson: json),
      );
    } on ApiError catch (e) {
      _toast(context.error(e));
      return null;
    }
  }

  /// See [_RunLive].
  void _runLive(Map<String, Object?> step, {required bool done}) {
    _run(step, dragging: true);
    if (done) _guard(widget.engine.release);
    _refreshSoon();
  }

  bool _refreshQueued = false;

  /// [_refresh] once at the next frame, however many moves a drag makes
  /// before it (a mouse can report a thousand a second).
  void _refreshSoon() {
    if (_refreshQueued) return;
    _refreshQueued = true;
    SchedulerBinding.instance.scheduleFrameCallback((_) {
      _refreshQueued = false;
      if (mounted) _refresh();
    });
  }

  void _toast(String text) {
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(content: Text(text), behavior: SnackBarBehavior.floating),
      );
  }

  void _refresh() {
    setState(() {
      _revision++;
      _summary =
          (_run({'type': 'project.summary'}) as Map<String, dynamic>?) ??
          const {};
      try {
        _bodyCheck = jsonDecode(
          widget.engine.run(stepJson: '{"type":"avatar.check"}'),
        ) as Map<String, dynamic>;
      } on ApiError {
        // The built-in body: nothing to check.
        _bodyCheck = null;
        _showPoints = false;
      }
      _followSelection(widget.engine.selection());
      _panel = _selection.length == 1
          ? _run({'type': 'panel.get', 'panel': _selection.first})
                as Map<String, dynamic>?
          : null;
      _readImages();
      _pins = (_run({'type': 'pin.list'}) as List<dynamic>?) ?? const [];
      _seams = (_run({'type': 'seam.list'}) as List<dynamic>?) ?? const [];
      final edge = _guard<String?>(widget.engine.selectedEdge);
      final corners = _guard(widget.engine.selectedPoints) ?? const [];
      // Its card is in the Piece tab.
      if ((edge != null && edge != _edge) ||
          corners.any((c) => !_points.any((p) => p.id == c.id))) {
        _tabs = {..._tabs, 'piece': 'piece'};
      }
      _edge = edge;
      _points = corners;
      _edges = _guard(widget.engine.selectedEdges) ?? const [];
      _guides = _guard(widget.engine.selectedGuides) ?? const [];
      _notches = _guard(widget.engine.selectedNotches) ?? const [];
      _guideList = (_run({'type': 'guide.list'}) as List?) ?? const [];
      final constraints =
          _run({'type': 'constraint.list'}) as Map<String, dynamic>?;
      _allConstraints = (constraints?['constraints'] as List?) ?? const [];
      final piece = _selection.length == 1 ? _selection.first : null;
      _constraints = [
        for (final c in _allConstraints)
          if (c['panel'] == piece) c,
      ];
      final ids = {for (final c in _constraints) c['id']};
      _constraintGroups = [
        for (final g in (constraints?['groups'] as List?) ?? const [])
          if ((g['constraints'] as List).any(ids.contains)) g,
      ];
      final history = _run({'type': 'history.list'}) as Map<String, dynamic>?;
      _history = [
        for (final step in (history?['steps'] as List<dynamic>? ?? const []))
          step['label'] as String,
      ];
      _historyAt = (history?['at'] as int?) ?? 0;
    });
    _noteFacings();
    _asking?.picking.prune();
  }

  void _readImages() {
    final piece = _panel?['id'];
    final all = piece == null
        ? const []
        : (_run({'type': 'detail.list'})?['images'] as List?) ?? const [];
    _images = [
      for (final i in all.cast<Map<String, dynamic>>())
        if (i['panel'] == piece)
          _ImageBox(
            i,
            _guard(
                  () => widget.engine.imageAspect(path: i['file'] as String),
                ) ??
                1,
          ),
    ];
    if (_pickedImage == null) _image = null;
  }

  _ImageBox? get _pickedImage =>
      _images.where((i) => i.id == _image).firstOrNull;

  /// Pick an image of the selected piece (null: none), and nothing else
  /// of the piece; its settings show.
  void _pickImage(String? image) {
    if (image != null) {
      final piece = _panel?['id'] as String?;
      if (piece != null) {
        _guard(() => widget.engine.select(panels: [piece]));
      }
      _tabs = {..._tabs, 'piece': 'fabric'};
    }
    _image = image;
    _refresh();
  }

  /// Take the engine's selection; a piece just selected, on the board, in
  /// 3D or by a command, shows in the list: its garment unfolds.
  void _followSelection(List<String> selection) {
    final added = selection.where((id) => !_selection.contains(id)).lastOrNull;
    _selection = selection;
    final garments = (_summary['garments'] as List?) ?? const [];
    if (selection.isNotEmpty ||
        (_garment != _bodyLine && !garments.any((g) => g['id'] == _garment))) {
      _garment = null;
    }
    final piece = ((_summary['panels'] as List?) ?? const [])
        .where((x) => x['id'] == added)
        .firstOrNull;
    final garment = piece?['garment'] as String?;
    if (garment != null && !_unfolded.contains(garment)) {
      _unfold({..._unfolded, garment});
    }
  }

  /// Select these pieces from the right panel's list.
  void _selectPieces(List<String> panels) {
    _guard(() => widget.engine.select(panels: panels));
    _refresh();
  }

  /// Show a garment's settings, or the body's (null: the project's), the
  /// pieces deselected.
  void _pickGarment(String? garment) {
    _guard(() => widget.engine.select(panels: const []));
    _garment = garment;
    _refresh();
  }

  /// The garment a piece drawn now joins, as a command's field: the one
  /// picked in the list, or the selected piece's. Empty: the newest.
  Map<String, Object> get _joins {
    final piece = ((_summary['panels'] as List?) ?? const [])
        .where((x) => x['id'] == _selection.lastOrNull)
        .firstOrNull;
    final garment = piece?['garment'] ?? _garment;
    return {
      if (garment != null && garment != _bodyLine) 'garment': garment as Object,
    };
  }

  /// Add a garment without pieces, and pick it.
  void _addBlankGarment() {
    final count = (_summary['garments'] as List?)?.length ?? 0;
    final out = _run({
      'type': 'garment.add',
      'name': context.l.garmentNewName(count + 1),
    });
    if (out == null) return;
    _refresh();
    _pickGarment(
      ((out as Map)['created'] as List?)?.whereType<String>().firstOrNull,
    );
  }

  void _onFrame(bool board, double ms) {
    if (board) {
      _boardMs = _boardMs * 0.9 + ms * 0.1;
      return;
    }
    _garmentMs = _garmentMs * 0.9 + ms * 0.1;
    _frames++;
    final photo = _photo;
    if (photo != null && !photo.finished) {
      final now = _guard(widget.engine.photoStatus);
      if (now != null &&
          (now.samples != photo.samples ||
              now.pictures != photo.pictures ||
              now.finished ||
              (now.seconds - photo.seconds).abs() >= 1)) {
        setState(() => _photo = now);
      }
    }
  }

  /// The 3D frames drawn per second and the simulation's state, redrawn
  /// only when they changed.
  void _pollStatus() {
    final elapsed = _clock.elapsedMilliseconds;
    if (elapsed <= 0) return;
    final fps = _frames * 1000 / elapsed;
    final sim = _guard(widget.engine.simulationStatus);
    _frames = 0;
    _clock.reset();
    if (fps != _fps || sim != _sim) {
      setState(() {
        _fps = fps;
        _sim = sim;
      });
    }
  }

  T? _guard<T>(T Function() call) {
    try {
      return call();
    } on ApiError catch (e) {
      _toast(context.error(e));
      return null;
    }
  }

  /// Put the tape away: its band off the cloth, the readings cleared.
  void _clearTape() {
    _guard(widget.engine.clearTape);
    _tape = null;
    _lengthFrom = null;
    _length = null;
  }

  /// A click with the tape on pixel (`x`, `y`) of 3D view `view`: round
  /// the cloth there, or the first or second point of a length.
  void _measure(int view, double x, double y) {
    final engine = widget.engine;
    if (!_tapeLength) {
      final reading = _guard(() => engine.tapeAt(view: view, x: x, y: y));
      setState(() => _tape = reading);
      return;
    }
    final point = _guard(() => engine.clothPoint(view: view, x: x, y: y));
    if (point == null) return;
    final from = _lengthFrom;
    if (from == null) {
      _guard(engine.clearTape);
      setState(() {
        _lengthFrom = point;
        _length = null;
      });
      return;
    }
    final reading = _guard(() => engine.lengthBetween(from: from, to: point));
    setState(() {
      _lengthFrom = null;
      _length = reading;
    });
  }

  /// Start, pause or rebuild the drape, off the UI thread: placing the
  /// pieces around the body takes a moment, fitting a new body seconds.
  Future<void> _drape(
    Future<SimStatus> Function() call, {
    String? title,
  }) async {
    try {
      final status = await runBusy(
        context,
        widget.engine,
        title ?? context.l.busyDrapeTitle,
        call,
      );
      if (mounted) setState(() => _sim = status);
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
    }
  }

  /// Run or pause the drape; running it brings the 3D view back.
  void _setRunning(bool running) {
    if (running) {
      // An imported body with something to check says so; one that
      // cannot be draped does not start.
      final concern = checkConcern(_bodyCheck);
      if (concern != null) _bodyNotice();
      if (concern == 'error') return;
    }
    if (running && _maximized == ViewKind.board) {
      _resumeDrape = false;
      setState(() => _maximized = null);
    }
    _drape(() => widget.engine.runSimulation(running: running));
  }

  /// The project's captured motions (their paths in it).
  List<String> _capturedMotions() {
    try {
      return widget.engine.motions();
    } on ApiError {
      return const [];
    }
  }

  /// Make the avatar move (`walk`, `idle`, `turn`, `raise_arms`) or stand still
  /// (`null`); the drape runs, and the 3D view comes back if needed.
  void _setMotion(String? motion) {
    if (_maximized == ViewKind.board) {
      _resumeDrape = false;
      setState(() => _maximized = null);
    }
    _drape(() => widget.engine.setMotion(motion: motion));
  }

  /// Ask for a BVH motion capture, copy it into the project and play it.
  Future<void> _importMotion() async {
    final l = context.l;
    final file = await openFile(
      acceptedTypeGroups: [
        XTypeGroup(label: l.motionFiles, extensions: const ['bvh']),
      ],
    );
    if (file == null || !mounted) return;
    final String motion;
    try {
      motion = await widget.engine.importMotion(path: file.path);
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
      return;
    }
    if (!mounted) return;
    _setMotion(motion);
    // Offered after the import rather than asked before it.
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(l.motionImported),
          behavior: SnackBarBehavior.floating,
          action: SnackBarAction(
            label: l.motionAddToLibrary,
            onPressed: () {
              try {
                final name = addLibraryMotion(
                  libraryDir: widget.libraryDir,
                  path: file.path,
                );
                if (mounted) _toast(context.l.motionAddedToLibrary(name));
              } on ApiError catch (e) {
                if (mounted) _toast(context.error(e));
              }
            },
          ),
        ),
      );
  }

  /// Play the motion `name` of the library: the project gets a copy.
  Future<void> _useLibraryMotion(String name) async {
    final String motion;
    try {
      motion = await widget.engine.useLibraryMotion(
        libraryDir: widget.libraryDir,
        name: name,
      );
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
      return;
    }
    if (mounted) _setMotion(motion);
  }

  void _showMotionLibrary() => showMotionLibrary(
    context,
    libraryDir: widget.libraryDir,
    onPlay: _useLibraryMotion,
  );

  /// The pattern library: a pattern added becomes a garment, draped from
  /// around the body.
  void _showPatternLibrary() => showPatternLibrary(
    context,
    engine: widget.engine,
    libraryDir: widget.libraryDir,
    add: (step) async {
      await _runLong(step);
      if (!mounted) return;
      _refresh();
      await _restart();
    },
  );

  /// Untangle the draped cloth again; the drape runs, and the 3D view
  /// comes back if needed.
  void _untangle() {
    if (_maximized == ViewKind.board) {
      _resumeDrape = false;
      setState(() => _maximized = null);
    }
    _drape(widget.engine.untangleSimulation);
  }

  /// Rebuild the simulation from the pattern, keeping it running if it was.
  Future<void> _restart() async {
    final wasRunning = _sim?.running ?? false;
    await _drape(widget.engine.resetSimulation);
    if (wasRunning && mounted) {
      await _drape(() => widget.engine.runSimulation(running: true));
    }
  }

  /// Open the photo scene: the project's, or a studio through the 3D
  /// view's lens.
  void _openScene() {
    try {
      final scene = widget.engine.photoScene();
      widget.engine.openScene(settings: scene);
      setState(() => _scene = scene);
    } on ApiError catch (e) {
      _toast(context.error(e));
    }
  }

  /// A change in the scene panel: the 3D view shows it at once (back to
  /// the live photo if a finished one was showing).
  void _setScene(SceneSettings scene) {
    if (_photo != null) _closePhoto();
    setState(() => _scene = scene);
    _guard(() => widget.engine.setScene(settings: scene));
  }

  /// A change in how the photo is made; a video has sizes of its own.
  void _setPhotoChoice(PhotoChoice choice) {
    final scene = _scene;
    final turned = choice.video != _photoChoice.video;
    setState(() => _photoChoice = choice);
    if (!turned || scene == null) return;
    if (choice.video) {
      _photoSize = (scene.width, scene.height);
      _setScene(sceneSized(scene, videoSizes.first));
    } else {
      _backToPhoto(scene);
    }
  }

  /// Give the scene the photo's size back.
  void _backToPhoto(SceneSettings scene) {
    final size = _photoSize;
    _photoSize = null;
    if (size != null) _setScene(sceneSized(scene, size));
  }

  /// Render the photo of the scene, refining in the 3D view, or its video
  /// into a file asked for first.
  Future<void> _shoot() async {
    String? path;
    if (_photoChoice.video) {
      path = await _askWhere('mp4', 'MP4');
      if (path == null || !mounted) return;
    }
    final scene = _scene;
    if (scene == null) return;
    final status = _guard(
      () => widget.engine.startPhoto(
        request: _photoChoice.request(scene, videoPath: path),
      ),
    );
    if (status != null) {
      setState(() {
        _photo = status;
        _videoName = path?.split(RegExp(r'[/\\]')).last;
      });
    }
    _refresh();
  }

  /// Close the photo scene (saved in the project) and any photo.
  void _closeScene() {
    final scene = _scene;
    if (_photoChoice.video && scene != null) {
      _setPhotoChoice(
        PhotoChoice(
          quality: _photoChoice.quality,
          seconds: _photoChoice.seconds,
          samples: _photoChoice.samples,
          bounces: _photoChoice.bounces,
          denoise: _photoChoice.denoise,
        ),
      );
    }
    _guard(widget.engine.closeScene);
    _guard(widget.engine.closePhoto);
    setState(() {
      _scene = null;
      _photo = null;
      _videoName = null;
    });
    _refresh();
  }

  void _stopPhoto() => _guard(widget.engine.stopPhoto);

  void _closePhoto() {
    _guard(widget.engine.closePhoto);
    setState(() {
      _photo = null;
      _videoName = null;
    });
  }

  /// Ask where to save a picture or a video of the garment.
  Future<String?> _askWhere(String extension, String label) async {
    final name = (_summary['name'] as String?) ?? 'Rustle3D';
    final location = await getSaveLocation(
      suggestedName: '${fileStem(name)}.$extension',
      acceptedTypeGroups: [
        XTypeGroup(label: label, extensions: [extension]),
      ],
    );
    return location?.path;
  }

  /// Ask where to save the photo as it is now, and save it there (PNG).
  Future<void> _savePhoto() async {
    final l = context.l;
    final path = await _askWhere('png', 'PNG');
    if (path == null || !mounted) return;
    try {
      await widget.engine.savePhoto(path: path);
      if (!mounted) return;
      _toast(l.photoSaved(path.split(RegExp(r'[/\\]')).last));
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
    }
  }

  /// The Sew tool's first side, once picked (as `seam.add` takes it).
  Map<String, Object>? _sewFirst;

  /// Edges ⌘-clicked so far for the side being picked.
  final List<String> _sewChain = [];

  /// A press on a track with the Sew tool: where it started, where the
  /// pointer is along it now, and the board's scale then.
  (SewSpot, SewSpot, double)? _sewDrag;

  /// Where the Sew tool would pick, under the pointer.
  SewSpot? _sewHover;

  /// The Dimension tool: the corners or edges picked so far.
  final List<BoardPick> _dimPicks = [];

  /// The corner or edge under the pointer, and where the pointer is (mm).
  BoardPick? _dimHover;
  Offset? _dimPointer;

  /// A dimension just placed, and where its value is typed (board
  /// pixels).
  (Map<String, dynamic>, Offset)? _dimField;

  /// Where the pointer last went down on the board (board pixels).
  Offset _boardDown = Offset.zero;

  /// The Hole tool's corners so far (mm).
  final List<Offset> _polygon = [];

  /// Corners picked on the board (one, or two to measure between).
  List<PickedPoint> _points = const [];

  /// The curve handle being dragged (Bend, Select): its edge, and `c1` or
  /// `c2`.
  (String, String)? _handle;

  /// The selected piece being turned or scaled by its frame's handles.
  _FrameDrag? _frameDrag;

  /// The images on the selected piece, from the bottom one to the top one;
  /// the one picked, and being dragged.
  List<_ImageBox> _images = const [];
  String? _image;
  _ImageDrag? _imageDrag;

  /// The points placed so far with Line and Curve (a closed piece, both
  /// tools adding to it) or Cut (an open line), in mm.
  final List<_Anchor> _path = [];

  /// The tool of each rail group last used, shown on its button.
  final Map<String, String> _groupShown = {};

  /// Polygon and Curve draw half a piece, mirrored on the closing edge.
  bool _symmetric = false;

  /// The Cut tool sews the two pieces back together (spec 64).
  bool _sewCut = true;

  /// Where the pointer is over the board while drawing, snapped.
  Snap? _hover;

  /// The points the pointer last passed over while drawing (two at most):
  /// the next point may line up with them.
  final List<Offset> _picked = [];

  /// Millimetres per pixel where the drawing was last pressed: a drag
  /// snaps with it.
  double _drawMmPerPx = 1;

  /// With Line, the arc being dragged from the last point: where it ends.
  Offset? _arcTo;

  /// Where the pointer is over the board (board pixels): Tab's fields
  /// open there.
  Offset _boardPointer = Offset.zero;

  /// Tab's fields are open: the next point's length and angle typed.
  bool _typing = false;

  /// The construction line's first point, once clicked.
  Offset? _guideStart;

  /// Show the cloth by its `fabric`, in plain `grey`, or by a fit map
  /// (`strain`, `gap`), whose legend follows the drape once a second.
  void _setClothView(String view) {
    final set = _guard(() {
      widget.engine.setClothView(view: view);
      return true;
    });
    if (set == null) return;
    _fitPoll?.cancel();
    final legend = _legend();
    _fitPoll = legend == null
        ? null
        : Timer.periodic(const Duration(seconds: 1), (_) {
            if (mounted) setState(() => _fitLegend = _legend());
          });
    setState(() {
      _clothView = view;
      _fitLegend = legend;
    });
  }

  /// The fit map's legend now, `null` without one or on an error.
  FitLegend? _legend() {
    try {
      return widget.engine.fitLegend();
    } on ApiError {
      return null;
    }
  }

  void _setTool(String tool) => setState(() {
    if (_tool == 'tape' && tool != 'tape') _clearTape();
    // Line and Curve draw the same outline: switching keeps it.
    final keep = _outlining && (tool == 'line' || tool == 'curve');
    _tool = tool;
    for (final (group, tools) in _ToolRail.groups) {
      if (tools.contains(tool)) _groupShown[group] = tool;
    }
    _sewFirst = null;
    _sewChain.clear();
    _sewDrag = null;
    _sewHover = null;
    _dimPicks.clear();
    _dimHover = null;
    _dimPointer = null;
    _polygon.clear();
    // Line and Curve draw the same outline.
    if (!keep) {
      _path.clear();
      _picked.clear();
    }
    _arcTo = null;
    _typing = false;
    _guideStart = null;
    _hover = null;
    _buttonFirst = null;
  });

  /// The points placed so far by the tool drawing.
  List<Offset> get _placed => [
    ..._polygon,
    for (final a in _path) a.at,
    ?_guideStart,
  ];

  /// Line and Curve draw a piece's outline.
  bool get _outlining => _tool == 'line' || _tool == 'curve';

  /// The straight edges of the outline drawn so far, the one arriving at
  /// the last point first: their segment index and ends.
  List<(int, Offset, Offset)> get _straights => [
    for (var i = _path.length - 2; i >= 0; i--)
      if (_isStraight(_path, i)) (i, _path[i].at, _path[i + 1].at),
  ];

  /// What a new point lines up with: the points placed (it lands on
  /// them), the last and the first placed and those picked up (level or
  /// upright with them), and with Line and Curve the outline's straight
  /// edges (square to the last one, parallel to any).
  SnapAim get _aim {
    final placed = _placed;
    Float64List flat(Iterable<Offset> pts) => Float64List.fromList([
      for (final p in pts) ...[p.dx, p.dy],
    ]);
    return SnapAim(
      points: flat(placed),
      align: flat([
        if (placed.isNotEmpty) placed.last,
        if (placed.length > 2) placed.first,
        ..._picked,
      ]),
      from: _outlining && placed.isNotEmpty ? flat([placed.last]) : null,
      refs: Float64List.fromList([
        if (_outlining)
          for (final (_, a, b) in _straights) ...[a.dx, a.dy, b.dx, b.dy],
      ]),
    );
  }

  /// Where a point placed at `mm` lands (see [_aim]).
  Snap? _land(Offset mm, double mmPerPx) => _guard(
    () => widget.engine.snap(
      xMm: mm.dx,
      yMm: mm.dy,
      maxMm: _pickPx * mmPerPx,
      aim: _aim,
    ),
  );

  Offset _snapped(Offset mm, double mmPerPx) {
    final s = _land(mm, mmPerPx);
    return s == null ? mm : Offset(s.xMm, s.yMm);
  }

  /// The pointer moved over the board while drawing: show where a click
  /// would land. A point passed over is picked up.
  void _hoverAt(Offset mm, double mmPerPx) {
    final s = _land(mm, mmPerPx);
    setState(() {
      _hover = s;
      if (s == null || s.kind != 'point') return;
      final at = Offset(s.xMm, s.yMm);
      _picked.removeWhere((p) => (p - at).distance < 1e-6);
      _picked.insert(0, at);
      if (_picked.length > 2) _picked.removeLast();
    });
  }

  /// The segment of the outline a landing is square or parallel to.
  int? _refIndex(Snap? s) {
    final r = s?.reference;
    if (r == null || r.length != 4) return null;
    for (final (i, a, b) in _straights) {
      if ((a - Offset(r[0], r[1])).distance < 1e-9 &&
          (b - Offset(r[2], r[3])).distance < 1e-9) {
        return i;
      }
    }
    return null;
  }

  /// Whether Tab may type the next point: a drawing is going on.
  bool get _canType =>
      _placed.isNotEmpty &&
      const {'line', 'curve', 'cut', 'hole', 'guide'}.contains(_tool);

  /// Tab: type the next point's length and angle from the last one.
  void _typeNext() => setState(() => _typing = true);

  /// Tab's fields closed: the keys go back to the board's tools.
  void _typed() {
    setState(() => _typing = false);
    _keys.requestFocus();
  }

  /// The next point typed: `mm` from the last one, at `deg`
  /// counter-clockwise from the right.
  void _placeTyped(double mm, double deg) {
    final from = _placed.last;
    // On the axes exactly, so a level edge is level.
    final quarter = (deg / 90).round();
    final dir = (deg - quarter * 90).abs() < 1e-9
        ? const [
            Offset(1, 0),
            Offset(0, 1),
            Offset(-1, 0),
            Offset(0, -1),
          ][quarter % 4]
        : Offset(cos(deg * pi / 180), sin(deg * pi / 180));
    final at = from + dir * mm;
    _typed();
    switch (_tool) {
      case 'hole':
        setState(() => _polygon.add(at));
      case 'guide':
        _guidePlace(at);
      default:
        setState(() => _path.add(_Anchor(at)));
    }
  }

  /// Backspace: while drawing, the last point placed goes; otherwise the
  /// selection is deleted.
  void _backspace() {
    if (_path.isNotEmpty) {
      return setState(() {
        _path.removeLast();
        _arcTo = null;
      });
    }
    if (_polygon.isNotEmpty) return setState(_polygon.removeLast);
    if (_guideStart != null) return setState(() => _guideStart = null);
    unawaited(_deleteSelected());
  }

  /// Construction line: the first click starts it, the second ends it.
  void _guideTap(Offset mm, double mmPerPx) =>
      _guidePlace(_snapped(mm, mmPerPx));

  void _guidePlace(Offset at) {
    final start = _guideStart;
    if (start == null) {
      setState(() => _guideStart = at);
      return;
    }
    if ((at - start).distance < 1e-6) return;
    final out = _run({
      'type': 'guide.add',
      'a': [start.dx, start.dy],
      'b': [at.dx, at.dy],
    });
    setState(() => _guideStart = null);
    _refresh();
    if (out != null) _toast(context.l.toastGuideAdded);
  }

  /// Hole: the corners clicked cut a hole in the selected piece.
  void _finishHole() {
    if (_polygon.length < 3) return;
    final l = context.l;
    final pts = List.of(_polygon);
    setState(_polygon.clear);
    if (_selection.length != 1) return _toast(l.holeSelectFirst);
    final [first, ...rest] = pts;
    final out = _run({
      'type': 'panel.add_hole',
      'panel': _selection.first,
      'start': [first.dx, first.dy],
      'segments': [
        for (final p in rest)
          {
            'kind': 'line',
            'to': [p.dx, p.dy],
          },
      ],
    });
    _refresh();
    if (out != null) _toast(l.toastHoleAdded);
  }

  /// Where on an edge a click landed, or null off the edges.
  EdgeSpot? _spot(Offset mm, double mmPerPx) => _guard<EdgeSpot?>(
    () => widget.engine.edgeSpotNear(
      xMm: mm.dx,
      yMm: mm.dy,
      maxMm: _pickPx * mmPerPx,
    ),
  );

  /// Button: a click where the button goes, then one where it buttons
  /// (the buttonhole's end, on the piece lapped over it).
  void _buttonTap(Offset mm, double mmPerPx) {
    final l = context.l;
    final panel = _guard(
      () => widget.engine.pickPieceAt(xMm: mm.dx, yMm: mm.dy),
    );
    if (panel == null) return _toast(l.buttonClickPiece);
    final first = _buttonFirst;
    if (first == null) {
      _buttonFirst = (panel, mm);
      return _refresh();
    }
    _buttonFirst = null;
    final out = _run({
      'type': 'button.add',
      'panel': first.$1,
      'at': [first.$2.dx, first.$2.dy],
      'hole_panel': panel,
      'hole_at': [mm.dx, mm.dy],
    });
    _refresh();
    if (out != null) _toast(l.toastButtonAdded);
  }

  /// Right of the pieces on the board, at the height of the first one.
  List<double> _freeSpot(double margin) {
    final panels = (_summary['panels'] as List<dynamic>? ?? const []);
    var right = 0.0;
    for (final p in panels) {
      final max = (p['bbox']?['max'] as List<dynamic>?)?.first as num?;
      if (max != null && max > right) right = max.toDouble();
    }
    return [right + 60 + margin, 0];
  }

  Future<void> _addEllipse() async {
    final l = context.l;
    final picked = await _askNumbers(
      context,
      title: l.toolEllipse,
      fields: [(l.width, Quantity.cm, 30), (l.height, Quantity.cm, 20)],
    );
    if (picked == null || !mounted) return;
    final [w, h] = picked.$1;
    if (w <= 0 || h <= 0) return;
    final spot = _freeSpot(w * 5);
    final panels = (_summary['panels'] as List<dynamic>? ?? const []);
    _shapeAdded(
      _run({
        'type': 'panel.create_ellipse',
        ..._joins,
        'name': l.pieceNew(panels.length + 1),
        'centre': [spot[0], h * 5],
        'radii': [w * 5, h * 5],
      }),
    );
  }

  /// After a shape is added: back to Select with the new pieces selected,
  /// so the next click picks a piece rather than going to the tool used
  /// before. `out` is a command's output or a batch's list of them.
  void _shapeAdded(dynamic out) {
    if (out == null) return;
    final panels = [
      for (final o in out is List ? out : [out])
        for (final id in ((o as Map?)?['created'] as List? ?? const []))
          if (id is String && id.startsWith('panel:')) id,
    ];
    _setTool('select');
    _guard(() => widget.engine.select(panels: panels));
    _refresh();
  }

  /// A circle skirt: the pieces of a full, half or quarter circle for the
  /// waist and length typed (a full circle is two half pieces).
  Future<void> _addSector() async {
    final l = context.l;
    final waist =
        ((_summary['avatar'] as Map?)?['body']?['waist_cm'] as num?)
            ?.toDouble() ??
        70;
    final picked = await _askNumbers(
      context,
      title: l.toolSector,
      fields: [
        (l.sectorWaist, Quantity.cm, waist + 2),
        (l.sectorLength, Quantity.cm, 60),
      ],
      choices: [l.sectorFull, l.sectorHalf, l.sectorQuarter],
      hint: l.sectorHint,
    );
    if (picked == null || !mounted) return;
    final ([w, len], choice) = picked;
    if (w <= 0 || len <= 0) return;
    final (pieces, sweep) = switch (choice) {
      0 => (2, 180.0),
      1 => (1, 180.0),
      _ => (1, 90.0),
    };
    final panels = (_summary['panels'] as List<dynamic>? ?? const []);
    final inner = w * 10 / pieces;
    final radius = inner / (sweep * 3.141592653589793 / 180) + len * 10;
    final spot = _freeSpot(radius);
    final out = _run({
      'type': 'batch',
      'label': 'panel.create_sector',
      'commands': [
        for (var k = 0; k < pieces; k++)
          {
            'type': 'panel.create_sector',
            ..._joins,
            'name': l.pieceNew(panels.length + 1 + k),
            'centre': [spot[0] + k * (2 * radius + 60), 0],
            'inner_length_mm': inner,
            'length_mm': len * 10,
            'sweep_deg': sweep,
          },
      ],
    });
    _shapeAdded(out);
  }

  /// Board pick tolerance (logical pixels).
  static const _pickPx = 12.0;

  void _holeTap(Offset mm, double mmPerPx) {
    if (_polygon.length >= 3 &&
        (mm - _polygon.first).distance < _pickPx * mmPerPx) {
      _finishHole();
      return;
    }
    final at = _snapped(mm, mmPerPx);
    setState(() => _polygon.add(at));
  }

  void _notchTap(Offset mm, double mmPerPx) {
    final notch = _guard(
      () => widget.engine.addNotchNear(
        xMm: mm.dx,
        yMm: mm.dy,
        maxMm: _pickPx * mmPerPx,
      ),
    );
    if (notch != null) {
      _refresh();
      _toast(context.l.toastNotchAdded);
    }
  }

  /// The picked edge, as `panel.get` gives it.
  Map<String, dynamic>? get _pickedEdge => (_panel?['edges'] as List?)
      ?.cast<Map<String, dynamic>>()
      .where((e) => e['id'] == _edge)
      .firstOrNull;

  static Offset _at(Object? pos) =>
      Offset(((pos as List)[0] as num).toDouble(), (pos[1] as num).toDouble());

  /// Whether the outline drawn so far can close: three points, or two
  /// with a curve between them.
  bool get _canClose =>
      _path.length >= 3 ||
      (_path.length == 2 && !(_isStraight(_path, 0) && _isStraight(_path, 1)));

  /// Line, Curve and Cut: a press places a point. With Curve and Cut,
  /// dragging pulls its handle out (a smooth point, the curve leaving it
  /// towards the pointer); with Line, a press on the last point drags an
  /// arc from it. With Line and Curve, a press on the first point closes
  /// the piece.
  bool _pathPress(Offset mm, double mmPerPx) {
    _drawMmPerPx = mmPerPx;
    final reach = _pickPx * mmPerPx;
    if (_outlining && _canClose && (mm - _path.first.at).distance < reach) {
      _finishPath();
      return true;
    }
    if (_tool == 'line' &&
        _path.isNotEmpty &&
        (mm - _path.last.at).distance < reach) {
      if (_tangentOut(_path) != null) setState(() => _arcTo = _path.last.at);
      return true;
    }
    final land = _land(mm, mmPerPx);
    final at = land == null ? mm : Offset(land.xMm, land.yMm);
    final ref = _outlining ? _refIndex(land) : null;
    setState(
      () => _path.add(
        _Anchor(
          at,
          square: land?.kind == 'perpendicular' ? ref : null,
          parallel: land?.kind == 'parallel' ? ref : null,
        ),
      ),
    );
    return true;
  }

  void _pathDrag(Offset mm) {
    if (_path.isEmpty) return;
    if (_arcTo != null) {
      setState(() => _arcTo = _snapped(mm, _drawMmPerPx));
      return;
    }
    if (_tool == 'line') return;
    setState(() => _path.last = _path.last.withHandle(mm));
  }

  /// Line: the arc dragged from the last point ends where it is let go.
  void _pathRelease() {
    final to = _arcTo;
    if (to == null) return;
    final arc = _arcFromLast(to);
    setState(() {
      _arcTo = null;
      if (arc != null) _path.add(_Anchor(to, arcIn: arc));
    });
  }

  /// The arc from the last point to `to`, leaving along the outline: its
  /// two handles, or null when it is too short or would turn more than
  /// half a turn.
  (Offset, Offset)? _arcFromLast(Offset to) {
    final t = _tangentOut(_path);
    if (t == null || (to - _path.last.at).distance < _pickPx * _drawMmPerPx) {
      return null;
    }
    return _tangentArc(_path.last.at, t, to);
  }

  /// The path's segments (`panel.create_path`, `panel.cut`); `closed`
  /// adds the edge back to the first point.
  static List<Map<String, Object>> _segments(
    List<_Anchor> pts, {
    required bool closed,
  }) {
    List<double> xy(Offset o) => [o.dx, o.dy];
    final n = pts.length;
    return [
      for (var i = 0; i < (closed ? n : n - 1); i++)
        if (pts[(i + 1) % n].arcIn case (final c1, final c2))
          {
            'kind': 'cubic',
            'c1': xy(c1),
            'c2': xy(c2),
            'to': xy(pts[(i + 1) % n].at),
          }
        else if ((pts[i].handle, pts[(i + 1) % n].handleIn)
            case (final c1, final c2) when c1 != null || c2 != null)
          {
            'kind': 'cubic',
            'c1': xy(c1 ?? pts[i].at),
            'c2': xy(c2 ?? pts[(i + 1) % n].at),
            'to': xy(pts[(i + 1) % n].at),
          }
        else
          {'kind': 'line', 'to': xy(pts[(i + 1) % n].at)},
    ];
  }

  /// Enter: close the polygon or the curved piece, or make the cut.
  void _finish() {
    if (_tool == 'hole') return _finishHole();
    if (_tool == 'sew' && _sewChain.isNotEmpty) {
      return _sewRun(List.of(_sewChain));
    }
    if (_outlining || _tool == 'cut') return _finishPath();
  }

  void _finishPath() {
    if (_outlining ? !_canClose : _path.length < 2) return;
    final l = context.l;
    final start = [_path.first.at.dx, _path.first.at.dy];
    final Map<String, Object> step;
    if (_outlining) {
      final panels = (_summary['panels'] as List<dynamic>? ?? const []);
      step = {
        'type': 'panel.create_path',
        ..._joins,
        'name': l.pieceNew(panels.length + 1),
        'start': start,
        'segments': _segments(_path, closed: true),
        if (_symmetric) 'symmetric': true,
        'constraints': _drawnConstraints(_path, symmetric: _symmetric),
      };
    } else {
      step = {
        'type': 'panel.cut',
        'start': start,
        'segments': _segments(_path, closed: false),
        if (!_sewCut) 'sew': false,
      };
    }
    final out = _run(step);
    setState(() {
      _path.clear();
      _picked.clear();
    });
    _refresh();
    if (out != null) {
      _toast(
        _outlining
            ? l.toastPieceAdded
            : _sewCut
            ? l.toastCut
            : l.toastCutOpen,
      );
    }
  }

  /// Straighten: a curved edge clicked becomes a straight line.
  void _straightenTap(Offset mm, double mmPerPx) {
    _guard(
      () => widget.engine.pickEdgeNear(
        xMm: mm.dx,
        yMm: mm.dy,
        maxMm: _pickPx * mmPerPx,
      ),
    );
    _refresh();
    final e = _pickedEdge;
    if (e == null || e['curve']['kind'] != 'cubic') return;
    _run({
      'type': 'edge.set_curve',
      'edge': e['id'],
      'curve': {'kind': 'line'},
    });
    _refresh();
  }

  void _addPointTap(Offset mm, double mmPerPx) {
    final point = _guard(
      () => widget.engine.addPointNear(
        xMm: mm.dx,
        yMm: mm.dy,
        maxMm: _pickPx * mmPerPx,
      ),
    );
    if (point != null) {
      _refresh();
      _toast(context.l.toastPointAdded);
    }
  }

  /// Bend: pick an edge; a straight one gets handles on its line.
  void _bendTap(Offset mm, double mmPerPx) {
    _guard(
      () => widget.engine.pickEdgeNear(
        xMm: mm.dx,
        yMm: mm.dy,
        maxMm: _pickPx * mmPerPx,
      ),
    );
    _refresh();
    final e = _pickedEdge;
    if (e == null || e['curve']['kind'] != 'line') return;
    final (a, b) = (_at(e['start']['pos']), _at(e['end']['pos']));
    final (c1, c2) = (a + (b - a) / 3, a + (b - a) * 2 / 3);
    _run({
      'type': 'edge.set_curve',
      'edge': e['id'],
      'curve': {
        'kind': 'cubic',
        'c1': [c1.dx, c1.dy],
        'c2': [c2.dx, c2.dy],
      },
    });
    _refresh();
  }

  /// The curve handles shown on the board: both of the curved edge picked
  /// (Bend, Select), or, with Select, a picked corner's: one on each
  /// curve meeting there.
  List<(Map<String, dynamic>, String)> get _handles {
    if (_tool != 'bend' && _tool != 'select') return const [];
    bool cubic(Map<String, dynamic> e) => e['curve']['kind'] == 'cubic';
    if (_pickedEdge case final e? when cubic(e)) return [(e, 'c1'), (e, 'c2')];
    if (_tool != 'select' || _points.length != 1) return const [];
    final corner = _points.first.id;
    return [
      for (final e
          in (_panel?['edges'] as List? ?? const [])
              .cast<Map<String, dynamic>>())
        if (cubic(e)) ...[
          if (e['start']['id'] == corner) (e, 'c1'),
          if (e['end']['id'] == corner) (e, 'c2'),
        ],
    ];
  }

  /// The selected piece's bounding box (mm), with Select and nothing
  /// picked on it, when it can be turned and scaled by its frame (not a
  /// linked mirror copy or facing: these follow their source).
  Rect? get _frame {
    final panel = _panel;
    if (_tool != 'select' ||
        panel == null ||
        panel['mirror_of'] != null ||
        panel['facing_of'] != null ||
        _pickedEdge != null ||
        _image != null ||
        _points.isNotEmpty) {
      return null;
    }
    final box = panel['bbox'] as Map<String, dynamic>?;
    if (box == null) return null;
    return Rect.fromPoints(_at(box['min']), _at(box['max']));
  }

  /// The frame's handles (mm) on a board at `mmPerPx`: each corner with
  /// the piece's bounding-box corner it stands for (set off from it, so
  /// the piece's own corners stay free to drag), then the turning handle
  /// above the piece.
  (List<(Offset, Offset)>, Offset)? _frameHandles(double mmPerPx) {
    final f = _frame;
    if (f == null) return null;
    // Board y goes up: the rectangle's bottom is the piece's top.
    final r = f.inflate(12 * mmPerPx);
    return (
      [
        (r.topLeft, f.topLeft),
        (r.topRight, f.topRight),
        (r.bottomRight, f.bottomRight),
        (r.bottomLeft, f.bottomLeft),
      ],
      Offset(f.center.dx, r.bottom + 28 * mmPerPx),
    );
  }

  /// A press on a handle of the selected piece's frame: the turning
  /// handle turns it about its centre, a corner scales it from the
  /// opposite corner.
  bool _framePress(Offset mm, double mmPerPx) {
    final id = _panel?['id'] as String?;
    final f = _frame;
    final handles = _frameHandles(mmPerPx);
    if (id == null || f == null || handles == null) return false;
    final (corners, turn) = handles;
    final near = _pickPx * mmPerPx;
    if ((turn - mm).distance < near) {
      _frameDrag = _FrameDrag(id, f.center, mm, null);
      return true;
    }
    for (final (i, (handle, corner)) in corners.indexed) {
      if ((handle - mm).distance < near) {
        _frameDrag = _FrameDrag(id, corners[(i + 2) % 4].$2, mm, corner);
        return true;
      }
    }
    return false;
  }

  /// Turn (in whole degrees, 15° steps with ⇧) or scale (both ways at
  /// once with ⇧) the piece to follow the pointer, by what is left to
  /// apply since the last move.
  void _frameDragTo(Offset mm) {
    final d = _frameDrag;
    if (d == null || d.refused) return;
    final shift = HardwareKeyboard.instance.isShiftPressed;
    final Map<String, Object?> step;
    var angle = d.angle;
    var factor = d.factor;
    if (d.corner case final corner?) {
      final from = corner - d.pivot;
      final now = corner + (mm - d.grab) - d.pivot;
      double ratio(double to, double was) =>
          was.abs() < 1e-9 ? 1 : (to / was).clamp(0.05, 20);
      if (shift && from.distanceSquared > 1e-9) {
        final k = ((now.dx * from.dx + now.dy * from.dy) / from.distanceSquared)
            .clamp(0.05, 20.0);
        factor = Offset(k, k);
      } else {
        factor = Offset(ratio(now.dx, from.dx), ratio(now.dy, from.dy));
      }
      if (factor == d.factor) return;
      step = {
        'type': 'panel.scale',
        'panel': d.panel,
        'factor': [factor.dx / d.factor.dx, factor.dy / d.factor.dy],
        'centre': [d.pivot.dx, d.pivot.dy],
      };
    } else {
      double direction(Offset v) => atan2(v.dy, v.dx) * 180 / pi;
      final swept =
          (direction(mm - d.pivot) - direction(d.grab - d.pivot) + 180) % 360 -
          180;
      angle = shift ? (swept / 15).round() * 15.0 : swept.roundToDouble();
      if (angle == d.angle) return;
      step = {
        'type': 'panel.rotate',
        'panel': d.panel,
        'angle_deg': angle - d.angle,
        'centre': [d.pivot.dx, d.pivot.dy],
      };
    }
    try {
      widget.engine.runDragging(stepJson: jsonEncode(step));
      d
        ..angle = angle
        ..factor = factor;
    } on ApiError catch (e) {
      // Refused once (a constraint): not again for every move.
      d.refused = true;
      _toast(context.error(e));
    }
    _refreshSoon();
  }

  void _frameRelease() {
    if (_frameDrag == null) return;
    _frameDrag = null;
    // The whole drag is one undo step.
    _guard(widget.engine.release);
  }

  /// A press on the picked image's frame holds it; on another image of
  /// the selected piece, away from its corners and edges, picks that one
  /// too; elsewhere no image is picked any more.
  bool _imagePress(Offset mm, double mmPerPx) {
    final near = _pickPx * mmPerPx;
    if (_pickedImage case final box?) {
      if ((box.turnHandle(mmPerPx).$2 - mm).distance < near) {
        _imageDrag = _ImageDrag(box, _ImageGrip.turn, mm, slack: 3 * mmPerPx);
        return true;
      }
      for (final (i, corner) in box.corners.indexed) {
        if ((corner - mm).distance < near) {
          _imageDrag = _ImageDrag(
            box,
            _ImageGrip.corner,
            mm,
            corner: i,
            slack: 3 * mmPerPx,
          );
          return true;
        }
      }
      if (box.contains(mm)) {
        _imageDrag = _ImageDrag(box, _ImageGrip.move, mm, slack: 3 * mmPerPx);
        return true;
      }
    }
    final hit = _images.reversed.where((i) => i.contains(mm)).firstOrNull;
    final taken =
        hit == null ||
        _panel?['id'] !=
            _guard(() => widget.engine.pickPieceAt(xMm: mm.dx, yMm: mm.dy)) ||
        _guard<BoardPick?>(
              () => widget.engine.cornerOrEdgeNear(
                xMm: mm.dx,
                yMm: mm.dy,
                maxMm: near,
              ),
            ) !=
            null;
    if (taken) {
      if (_image != null) setState(() => _image = null);
      return false;
    }
    _pickImage(hit.id);
    _imageDrag = _ImageDrag(hit, _ImageGrip.move, mm, slack: 3 * mmPerPx);
    return true;
  }

  void _imageDragTo(Offset mm) {
    final d = _imageDrag;
    if (d == null) return;
    if (!d.moved && (mm - d.grab).distance < d.slack) return;
    d.moved = true;
    final step = d.to(mm, steps: HardwareKeyboard.instance.isShiftPressed);
    try {
      widget.engine.runDragging(stepJson: jsonEncode(step));
    } on ApiError {
      // Off its piece, or too large: it waits for the pointer to be back.
      return;
    }
    _refreshSoon();
  }

  void _imageRelease() {
    final d = _imageDrag;
    _imageDrag = null;
    // The whole drag is one undo step.
    if (d != null && d.moved) _guard(widget.engine.release);
  }

  /// A press on a curve handle holds it; elsewhere it does what the tool
  /// does.
  bool _handlePress(Offset mm, double mmPerPx) {
    for (final (e, key) in _handles) {
      if ((_at(e['curve'][key]) - mm).distance < _pickPx * mmPerPx) {
        _handle = (e['id'] as String, key);
        return true;
      }
    }
    return false;
  }

  void _handleDrag(Offset mm) {
    final (id, key) = _handle ?? ('', '');
    final e = (_panel?['edges'] as List? ?? const [])
        .cast<Map<String, dynamic>>()
        .where((e) => e['id'] == id)
        .firstOrNull;
    if (e == null) return;
    final c1 = key == 'c1' ? mm : _at(e['curve']['c1']);
    final c2 = key == 'c2' ? mm : _at(e['curve']['c2']);
    _run({
      'type': 'edge.set_curve',
      'edge': e['id'],
      'curve': {
        'kind': 'cubic',
        'c1': [c1.dx, c1.dy],
        'c2': [c2.dx, c2.dy],
      },
    }, dragging: true);
    _refreshSoon();
  }

  void _handleRelease() {
    if (_handle == null) return;
    _handle = null;
    // The whole drag is one undo step.
    _guard(widget.engine.release);
  }

  /// The outline drawn so far on the screen, `closed` back to its first
  /// point.
  Path _outlinePath(
    Offset Function(Offset mm) toScreen, {
    required bool closed,
  }) {
    final path = Path();
    final first = toScreen(_path.first.at);
    path.moveTo(first.dx, first.dy);
    for (final s in _segments(_path, closed: closed)) {
      Offset at(String key) {
        final v = s[key]! as List<double>;
        return toScreen(Offset(v[0], v[1]));
      }

      final to = at('to');
      if (s['kind'] == 'cubic') {
        final (c1, c2) = (at('c1'), at('c2'));
        path.cubicTo(c1.dx, c1.dy, c2.dx, c2.dy, to.dx, to.dy);
      } else {
        path.lineTo(to.dx, to.dy);
      }
    }
    if (closed) path.close();
    return path;
  }

  /// What the board tools draw over the pattern.
  void _boardOverlay(
    Canvas canvas,
    Offset Function(Offset mm) toScreen,
    Palette p,
  ) {
    final line = Paint()
      ..color = p.accent
      ..strokeWidth = 1.5
      ..style = PaintingStyle.stroke;
    final dot = Paint()..color = p.accent;
    final ring = Paint()
      ..color = p.surface
      ..style = PaintingStyle.fill;
    void point(Offset at, double r) {
      canvas.drawCircle(at, r + 1.5, ring);
      canvas.drawCircle(at, r, dot);
    }

    if (_tool == 'sew') _paintSew(canvas, toScreen, p);
    if (_tool == 'dimension') _paintDimension(canvas, toScreen, p);
    if (_buttonFirst case (_, final at) when _tool == 'button') {
      canvas.drawCircle(toScreen(at), 7, line);
      point(toScreen(at), 2.5);
    }
    for (final outline in _asking?.picking.outlines ?? const <List<Offset>>[]) {
      final path = Path()
        ..addPolygon([for (final q in outline) toScreen(q)], true);
      canvas.drawPath(path, line);
    }
    // The active button's place in the accent, the other's paler.
    for (final (at, active)
        in _asking?.picking.spots ?? const <(Offset, bool)>[]) {
      final color = active ? p.accent : p.accent.withValues(alpha: 0.45);
      canvas
        ..drawCircle(toScreen(at), 7, Paint.from(line)..color = color)
        ..drawCircle(toScreen(at), 4, ring)
        ..drawCircle(toScreen(at), 2.5, Paint()..color = color);
    }
    if (_polygon.isNotEmpty) {
      final pts = [for (final q in _polygon) toScreen(q)];
      for (var i = 1; i < pts.length; i++) {
        canvas.drawLine(pts[i - 1], pts[i], line);
      }
      for (final (i, q) in pts.indexed) {
        point(q, i == 0 ? 6 : 4);
      }
    }
    // The outline being drawn closes on its first point: shown filled.
    final closing =
        _hover != null &&
        _outlining &&
        _canClose &&
        (Offset(_hover!.xMm, _hover!.yMm) - _path.first.at).distance < 1e-6;
    if (closing) {
      canvas.drawPath(
        _outlinePath(toScreen, closed: true),
        Paint()..color = p.accent.withValues(alpha: 0.15),
      );
    }
    if (_path.isNotEmpty) {
      final cut = _tool == 'cut';
      final pen = Paint()
        ..color = cut ? p.danger : p.accent
        ..strokeWidth = 1.5
        ..style = PaintingStyle.stroke;
      canvas.drawPath(_outlinePath(toScreen, closed: false), pen);
      // The arc being dragged from the last point.
      if (_arcTo case final to?) {
        final arc = _arcFromLast(to);
        final from = toScreen(_path.last.at);
        final end = toScreen(to);
        final preview = Path()..moveTo(from.dx, from.dy);
        if (arc case (final c1, final c2)) {
          final (a, b) = (toScreen(c1), toScreen(c2));
          preview.cubicTo(a.dx, a.dy, b.dx, b.dy, end.dx, end.dy);
        } else {
          preview.lineTo(end.dx, end.dy);
        }
        canvas.drawPath(
          preview,
          Paint()
            ..color = arc == null ? p.danger : p.accent
            ..strokeWidth = 1.5
            ..style = PaintingStyle.stroke,
        );
        point(end, 4);
      }
      for (final (i, a) in _path.indexed) {
        if (a.handle case final h?) {
          final (o, hi) = (toScreen(h), toScreen(a.handleIn!));
          canvas.drawLine(hi, o, line);
          point(o, 3);
          point(hi, 3);
        }
        point(toScreen(a.at), i == 0 && !cut ? (closing ? 8 : 6) : 4);
      }
    }
    // The selected piece's frame: corners to scale it, a handle on a
    // stalk to turn it.
    final pxPerMm =
        (toScreen(const Offset(1, 0)) - toScreen(Offset.zero)).distance;
    if (_frameHandles(pxPerMm > 0 ? 1 / pxPerMm : 1) case (
      final corners,
      final turn,
    )) {
      final frame = Paint()
        ..color = p.accent.withValues(alpha: 0.6)
        ..strokeWidth = 1
        ..style = PaintingStyle.stroke;
      final screen = [for (final (h, _) in corners) toScreen(h)];
      canvas.drawPath(Path()..addPolygon(screen, true), frame);
      final top = toScreen(Offset(turn.dx, corners[2].$1.dy));
      canvas.drawLine(top, toScreen(turn), frame);
      for (final c in screen) {
        canvas.drawRect(Rect.fromCenter(center: c, width: 9, height: 9), ring);
        canvas.drawRect(Rect.fromCenter(center: c, width: 7, height: 7), dot);
      }
      point(toScreen(turn), 5);
    }
    if (_pickedImage case final box? when _tool == 'select') {
      final frame = Paint()
        ..color = p.accent
        ..strokeWidth = 1
        ..style = PaintingStyle.stroke;
      final screen = box.corners.map(toScreen).toList();
      canvas.drawPath(Path()..addPolygon(screen, true), frame);
      final (top, turn) = box.turnHandle(pxPerMm > 0 ? 1 / pxPerMm : 1);
      canvas.drawLine(toScreen(top), toScreen(turn), frame);
      for (final c in screen) {
        canvas.drawRect(Rect.fromCenter(center: c, width: 9, height: 9), ring);
        canvas.drawRect(Rect.fromCenter(center: c, width: 7, height: 7), dot);
      }
      point(toScreen(turn), 5);
    }
    for (final (e, key) in _handles) {
      final end = e[key == 'c1' ? 'start' : 'end']['pos'];
      final h = toScreen(_at(e['curve'][key]));
      canvas.drawLine(toScreen(_at(end)), h, line);
      point(h, 5);
    }
    // The line or edge being drawn follows the pointer.
    if (_hover case final h? when _arcTo == null) {
      final placed = _placed;
      final to = Offset(h.xMm, h.yMm);
      if (placed.isNotEmpty) {
        canvas.drawLine(
          toScreen(placed.last),
          toScreen(to),
          line..color = p.accent.withValues(alpha: 0.5),
        );
        line.color = p.accent;
        if (!closing) _paintRun(context, canvas, toScreen, placed.last, to, p);
      }
      _paintSnap(
        context,
        canvas,
        toScreen,
        h,
        p,
        last: placed.isEmpty ? null : placed.last,
        label: closing ? context.l.snapClose : null,
      );
    }
    if (_guideStart case final g?) point(toScreen(g), 4);
    if (_tool == 'select') {
      if (_guard(widget.engine.dragSnap) case final s?) {
        _paintSnap(context, canvas, toScreen, s, p);
      }
    }
    for (final g in _guideList.cast<Map<String, dynamic>>()) {
      if (!_guides.contains(g['id'])) continue;
      final (a, b) = (_at(g['a']), _at(g['b']));
      final d = (b - a) / max((b - a).distance, 1e-9);
      canvas.drawLine(
        toScreen(a - d * 1e5),
        toScreen(b + d * 1e5),
        Paint()
          ..color = p.accent.withValues(alpha: 0.45)
          ..strokeWidth = 4,
      );
    }
    for (final n in _notches) {
      final at = toScreen(Offset(n.xMm, n.yMm));
      canvas.drawCircle(at, 7, line);
      point(at, 3);
    }
    if (_seamNumbers) _paintSeamNumbers(canvas, toScreen, p);
    _labelRects
      ..clear()
      ..addAll(
        _paintConstraints(
          context,
          canvas,
          toScreen,
          _allConstraints,
          _selection,
          p,
        ),
      );
    // A dimension just added: its field opens on its label.
    if (_fieldFor case final id?) {
      final placed = _labelRects.where((r) => r.$1['id'] == id).firstOrNull;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        setState(() {
          _fieldFor = null;
          if (placed != null) {
            _dimField = (placed.$1, placed.$2.center - const Offset(0, 22));
          }
        });
      });
    }
    if (_tool == 'select' && _points.isNotEmpty) {
      final pts = [for (final q in _points) toScreen(Offset(q.xMm, q.yMm))];
      if (pts.length == 2) {
        final (a, b) = (pts[0], pts[1]);
        final n = ((b - a).distance / 8).floor();
        for (var i = 0; i < n; i += 2) {
          canvas.drawLine(
            Offset.lerp(a, b, i / n)!,
            Offset.lerp(a, b, (i + 1) / n)!,
            line,
          );
        }
      }
      for (final q in pts) {
        point(q, 5);
      }
    }
  }

  /// Each seam's number, in its colour, inside the piece by the middle
  /// of each of its two sides.
  void _paintSeamNumbers(
    Canvas canvas,
    Offset Function(Offset mm) toScreen,
    Palette p,
  ) {
    for (final (i, seam) in _seams.indexed) {
      final color = seamColors[i % seamColors.length];
      final text = TextPainter(
        text: TextSpan(
          text: '${i + 1}',
          style: ts(
            fontSize: 11,
            fontWeight: FontWeight.w700,
            color: Colors.white,
          ),
        ),
        textDirection: TextDirection.ltr,
      )..layout();
      for (final side in [seam['a'], seam['b']]) {
        if (side['mid'] == null || side['inward'] == null) continue;
        final mid = _at(side['mid']);
        final at = toScreen(mid);
        final inward = toScreen(mid + _at(side['inward'])) - at;
        if (inward.distance == 0) continue;
        final centre = at + inward / inward.distance * 14;
        final r = max(text.width, text.height) / 2 + 3;
        canvas.drawCircle(centre, r + 1, Paint()..color = p.surface);
        canvas.drawCircle(centre, r, Paint()..color = color);
        text.paint(canvas, centre - Offset(text.width / 2, text.height / 2));
      }
    }
  }

  /// Open the value field of dimension `id` where its label is drawn
  /// (once drawn).
  void _openField(String id) => setState(() => _fieldFor = id);

  /// A press on a dimension's label (Select): held, to drag the label or,
  /// without moving, to open its value field.
  bool _labelPress(Offset mm) {
    final hit = _labelRects.reversed
        .where((r) => r.$2.inflate(2).contains(_boardDown))
        .firstOrNull;
    if (hit == null) return false;
    final c = hit.$1;
    final at = c['label'] == null ? Offset.zero : _at(c['label']);
    _labelDrag = (c, at, mm, false);
    return true;
  }

  void _labelDragTo(Offset mm) {
    final (c, at, from, _) = _labelDrag!;
    _labelDrag = (c, at, from, true);
    final to = at + (mm - from);
    // One undo step for the whole drag (the command merges).
    _run({
      'type': 'constraint.place_label',
      'constraint': c['id'],
      'offset': [to.dx, to.dy],
    }, dragging: true);
    _refreshSoon();
  }

  void _labelRelease() {
    final drag = _labelDrag;
    if (drag == null) return;
    _labelDrag = null;
    if (drag.$4) {
      // Saves the drag.
      _guard(widget.engine.release);
      return;
    }
    // A click on a label: its value field.
    final rect = _labelRects.where((r) => r.$1['id'] == drag.$1['id']);
    if (rect.isEmpty) return;
    setState(
      () => _dimField = (drag.$1, rect.first.$2.center - const Offset(0, 22)),
    );
  }

  /// The pick's points on the board (mm): a corner, or an edge's polyline.
  static List<Offset> _pickPoints(BoardPick pick) => [
    for (var i = 0; i + 1 < pick.points.length; i += 2)
      Offset(pick.points[i], pick.points[i + 1]),
  ];

  static bool _isCorner(BoardPick pick) => pick.id.startsWith('point:');

  void _dimHoverAt(Offset mm, double mmPerPx) => setState(() {
    _dimPointer = mm;
    _dimHover = _guard<BoardPick?>(
      () => widget.engine.cornerOrEdgeNear(
        xMm: mm.dx,
        yMm: mm.dy,
        maxMm: _pickPx * mmPerPx,
      ),
    );
  });

  /// A distance between two corners, pulled out to `mm`: a width when
  /// pulled above or below both, a height when pulled beside both,
  /// straight between them otherwise.
  String _dimAlong(Offset a, Offset b, Offset mm) {
    final inX = mm.dx > min(a.dx, b.dx) && mm.dx < max(a.dx, b.dx);
    final inY = mm.dy > min(a.dy, b.dy) && mm.dy < max(a.dy, b.dy);
    if (inX && !inY) return 'horizontal';
    if (inY && !inX) return 'vertical';
    return 'direct';
  }

  /// Dimension: click an edge (its length), two corners (the distance
  /// between them) or two edges (the angle between them), then click where
  /// the dimension goes; its value is typed there.
  void _dimTap(Offset mm, double mmPerPx) {
    final pick = _guard<BoardPick?>(
      () => widget.engine.cornerOrEdgeNear(
        xMm: mm.dx,
        yMm: mm.dy,
        maxMm: _pickPx * mmPerPx,
      ),
    );
    final picks = _dimPicks;
    if (picks.isEmpty) {
      if (pick != null) setState(() => picks.add(pick));
      return;
    }
    final first = picks.first;
    final another = pick != null && pick.id != first.id;
    if (picks.length == 1 && _isCorner(first)) {
      // A corner is measured to a second corner.
      if (another && _isCorner(pick)) setState(() => picks.add(pick));
      return;
    }
    if (picks.length == 1 && another && !_isCorner(pick)) {
      return setState(() => picks.add(pick));
    }
    final c = switch (picks) {
      [final a, final b] when _isCorner(a) => {
        'kind': 'distance',
        'a': a.id,
        'b': b.id,
        'mm': 1,
        'along': _dimAlong(_pickPoints(a).first, _pickPoints(b).first, mm),
      },
      [final a, final b] => {'kind': 'angle', 'a': a.id, 'b': b.id, 'deg': 90},
      _ => {'kind': 'length', 'edge': first.id, 'mm': 1},
    };
    // The label stays where the dimension was placed.
    Offset halfway(List<Offset> pts) {
      final total = [
        for (var i = 1; i < pts.length; i++) (pts[i] - pts[i - 1]).distance,
      ].fold(0.0, (a, b) => a + b);
      var walked = 0.0;
      for (var i = 1; i < pts.length; i++) {
        final len = (pts[i] - pts[i - 1]).distance;
        if (walked + len >= total / 2 && len > 0) {
          return Offset.lerp(pts[i - 1], pts[i], (total / 2 - walked) / len)!;
        }
        walked += len;
      }
      return pts.first;
    }

    final marks = [
      for (final pick in picks)
        _isCorner(pick) ? _pickPoints(pick).first : halfway(_pickPoints(pick)),
    ];
    if (_labelAnchor(c, marks) case final anchor?) {
      final off = mm - anchor;
      c['label'] = [off.dx, off.dy];
    }
    setState(picks.clear);
    final out = _run({
      'type': 'constraint.add',
      'constraint': c,
      'measure': true,
    });
    if (out == null) return;
    final id = (out['created'] as List?)?.firstOrNull;
    _guard(() => widget.engine.select(panels: [first.panel]));
    _refresh();
    final placed = _constraints.cast<Map<String, dynamic>>().where(
      (c) => c['id'] == id,
    );
    if (placed.isNotEmpty) {
      setState(() => _dimField = (placed.first, _boardDown));
    }
  }

  /// The Dimension tool: what is under the pointer, what is picked, and
  /// the dimension being pulled out with its value.
  void _paintDimension(
    Canvas canvas,
    Offset Function(Offset mm) toScreen,
    Palette p,
  ) {
    Paint pen(double alpha, double width) => Paint()
      ..color = p.accent.withValues(alpha: alpha)
      ..strokeWidth = width
      ..strokeCap = StrokeCap.round
      ..style = PaintingStyle.stroke;
    void show(BoardPick pick, Paint paint) {
      final pts = [for (final q in _pickPoints(pick)) toScreen(q)];
      if (pts.length == 1) {
        canvas.drawCircle(pts.first, 6, paint);
        return;
      }
      for (var i = 1; i < pts.length; i++) {
        canvas.drawLine(pts[i - 1], pts[i], paint);
      }
    }

    if (_dimHover case final h?) show(h, pen(0.35, 5));
    for (final pick in _dimPicks) {
      show(pick, pen(1, 3));
    }
    final at = _dimPointer;
    if (at == null) return;
    switch (_dimPicks) {
      case [final a, final b] when _isCorner(a):
        final (pa, pb) = (_pickPoints(a).first, _pickPoints(b).first);
        final along = _dimAlong(pa, pb, at);
        final (s, e, mm) = switch (along) {
          'horizontal' => (
            Offset(pa.dx, at.dy),
            Offset(pb.dx, at.dy),
            (pb.dx - pa.dx).abs(),
          ),
          'vertical' => (
            Offset(at.dx, pa.dy),
            Offset(at.dx, pb.dy),
            (pb.dy - pa.dy).abs(),
          ),
          _ => (pa, pb, (pb - pa).distance),
        };
        final dash = pen(0.7, 1);
        canvas.drawLine(toScreen(pa), toScreen(s), dash);
        canvas.drawLine(toScreen(pb), toScreen(e), dash);
        canvas.drawLine(toScreen(s), toScreen(e), pen(1, 1.5));
        _pill(
          canvas,
          Offset.lerp(toScreen(s), toScreen(e), 0.5)!,
          context.length(mm),
          p.surface,
          p.accent,
        );
      case [final a] when !_isCorner(a):
        final pts = _pickPoints(a);
        var mm = 0.0;
        for (var i = 1; i < pts.length; i++) {
          mm += (pts[i] - pts[i - 1]).distance;
        }
        _pill(
          canvas,
          toScreen(at) + const Offset(0, -18),
          context.length(mm),
          p.surface,
          p.accent,
        );
    }
  }

  /// Where the Sew tool picks at `mm`: on the edge or line there, or
  /// along track `on`; snapped to ends, notches and other seams' ends.
  SewSpot? _sewSpot(Offset mm, double mmPerPx, {String? on}) =>
      _guard<SewSpot?>(
        () => widget.engine.sewSpotNear(
          xMm: mm.dx,
          yMm: mm.dy,
          maxMm: _pickPx * mmPerPx,
          along: on,
        ),
      );

  void _sewHoverAt(Offset mm, double mmPerPx) =>
      setState(() => _sewHover = _sewSpot(mm, mmPerPx));

  /// Sew tool: a press on an edge or a line holds it (a click picks it
  /// whole, a drag picks the stretch dragged along); elsewhere it pans.
  bool _sewPress(Offset mm, double mmPerPx) {
    final spot = _sewSpot(mm, mmPerPx);
    if (spot == null) return false;
    setState(() => _sewDrag = (spot, spot, mmPerPx));
    return true;
  }

  void _sewDragTo(Offset mm) {
    final drag = _sewDrag;
    if (drag == null) return;
    final (start, _, mmPerPx) = drag;
    final spot = _sewSpot(mm, mmPerPx, on: start.track);
    if (spot != null) setState(() => _sewDrag = (start, spot, mmPerPx));
  }

  void _sewRelease() {
    final drag = _sewDrag;
    if (drag == null) return;
    setState(() => _sewDrag = null);
    final (start, end, mmPerPx) = drag;
    final key = start.track.startsWith('line:') ? 'line' : 'edge';
    final (from, to) = start.offsetMm < end.offsetMm
        ? (start.offsetMm, end.offsetMm)
        : (end.offsetMm, start.offsetMm);
    // Dragged along: that stretch only (all of it when dragged end to end).
    if (to - from > _pickPx * mmPerPx) {
      final whole = from < 1e-6 && to > start.lengthMm - 1e-6;
      return _sewSide({
        key: start.track,
        if (!whole) 'from_mm': from,
        if (!whole) 'to_mm': to,
      });
    }
    if (key == 'line') return _sewSide({'line': start.track});
    final keys = HardwareKeyboard.instance;
    if (keys.isControlPressed || keys.isMetaPressed || keys.isShiftPressed) {
      // ⌘-click: one more edge of a run sewn as one side (again: one less).
      return setState(() {
        if (!_sewChain.remove(start.track)) _sewChain.add(start.track);
      });
    }
    _sewRun([..._sewChain.where((e) => e != start.track), start.track]);
  }

  /// The edges ⌘-clicked, as one side, in their order around the piece.
  void _sewRun(List<String> edges) {
    final run = _guard(() => widget.engine.sewChain(edges: edges)) ?? edges;
    _sewSide(run.length == 1 ? {'edge': run.first} : {'edges': run});
  }

  /// A side picked: the first is kept, the second sews them.
  void _sewSide(Map<String, Object> side) {
    final first = _sewFirst;
    setState(() {
      _sewChain.clear();
      _sewFirst = first == null ? side : null;
    });
    if (first == null) return;
    _sew(first, side);
  }

  /// Sew side `b` to side `a`. To a whole edge sewn already, the new piece
  /// goes under or over the ones there, or level with the first when they
  /// all lie elsewhere: asked, then sewn.
  Future<void> _sew(Map<String, Object> a, Map<String, Object> b) async {
    List<dynamic> there(Map<String, Object> side) => [
      for (final s in _seams)
        if (side['edge'] != null &&
            (s['a']['edge'] == side['edge'] || s['b']['edge'] == side['edge']))
          s,
    ];
    final (onA, onB) = (there(a), there(b));
    // The new piece is the one not sewn there yet.
    final (on, piece) = onA.isEmpty && onB.isNotEmpty ? (b, a) : (a, b);
    final sewn = onA.isEmpty ? onB : onA;
    String? goes;
    if (sewn.isNotEmpty) {
      goes = await _askLayer(level: sewn.every((s) => s['b_goes'] != null));
      if (goes == null || !mounted) return;
    }
    final out = _run({
      'type': 'seam.add',
      'a': on,
      'b': piece,
      if (goes != 'level') 'b_goes': ?goes,
    });
    _refresh();
    if (out != null) _toast(context.l.toastSewn);
  }

  /// Under or over the pieces sewn there, or `level` when it can be
  /// (`under`, `over`; null: not sewn after all).
  Future<String?> _askLayer({required bool level}) => showAppDialog<String>(
    context: context,
    builder: (context) {
      final l = context.l;
      return AppDialog(
        title: l.sewLayerTitle,
        content: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 380),
          child: Text(l.sewLayerText),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(l.cancel),
          ),
          for (final (goes, name) in [
            ('under', l.layerUnder),
            if (level) ('level', l.layerMain),
            ('over', l.layerOver),
          ])
            FilledButton(
              key: ValueKey('sew-$goes'),
              onPressed: () => Navigator.pop(context, goes),
              child: Text(name),
            ),
        ],
      );
    },
  );

  /// Where a seam side runs on the board (mm).
  List<Offset> _sidePoints(Map<String, Object> side) {
    // As the document stores it: one edge is a run of one.
    final stored = {
      for (final MapEntry(:key, :value) in side.entries)
        if (key == 'edge') 'edges': [value] else key: value,
      'reversed': false,
    };
    final List<double> xy;
    try {
      xy = widget.engine.sewSidePoints(sideJson: jsonEncode(stored));
    } on ApiError {
      return const []; // painting: nothing to show, nothing to report
    }
    return [
      for (var i = 0; i + 1 < xy.length; i += 2) Offset(xy[i], xy[i + 1]),
    ];
  }

  /// The Sew tool's picks: the track under the pointer, the edges
  /// ⌘-clicked, the first side and the stretch being dragged.
  void _paintSew(
    Canvas canvas,
    Offset Function(Offset mm) toScreen,
    Palette p,
  ) {
    Paint pen(double alpha, double width) => Paint()
      ..color = p.accent.withValues(alpha: alpha)
      ..strokeWidth = width
      ..strokeCap = StrokeCap.round
      ..style = PaintingStyle.stroke;
    void stroke(List<Offset> mm, Paint paint) {
      if (mm.length < 2) return;
      final pts = [for (final q in mm) toScreen(q)];
      final path = Path()..moveTo(pts.first.dx, pts.first.dy);
      for (final s in pts.skip(1)) {
        path.lineTo(s.dx, s.dy);
      }
      canvas.drawPath(path, paint);
    }

    Map<String, Object> whole(String track) => {
      track.startsWith('line:') ? 'line' : 'edge': track,
    };
    final drag = _sewDrag;
    if (_sewHover case final h? when drag == null) {
      stroke(_sidePoints(whole(h.track)), pen(0.35, 5));
    }
    for (final e in _sewChain) {
      stroke(_sidePoints({'edge': e}), pen(0.7, 4));
    }
    if (_sewFirst case final first?) {
      stroke(_sidePoints(first), pen(1, 4));
    }
    final dot = Paint()..color = p.accent;
    if (drag case (final a, final b, _)) {
      final (from, to) = a.offsetMm < b.offsetMm
          ? (a.offsetMm, b.offsetMm)
          : (b.offsetMm, a.offsetMm);
      stroke(
        _sidePoints({...whole(a.track), 'from_mm': from, 'to_mm': to}),
        pen(1, 4),
      );
      for (final s in [a, b]) {
        canvas.drawCircle(toScreen(Offset(s.xMm, s.yMm)), 4, dot);
      }
    } else if (_sewHover case final h?) {
      canvas.drawCircle(toScreen(Offset(h.xMm, h.yMm)), 4, dot);
    }
  }

  void _addRectangle() {
    final panels = (_summary['panels'] as List<dynamic>? ?? const []);
    var right = 0.0;
    for (final p in panels) {
      final max = (p['bbox']?['max'] as List<dynamic>?)?.first as num?;
      if (max != null && max > right) right = max.toDouble();
    }
    _shapeAdded(
      _run({
        'type': 'panel.create_rect',
        ..._joins,
        'name': context.l.pieceNew(panels.length + 1),
        'origin': [right + 60, 0],
        'width': 300,
        'height': 400,
      }),
    );
  }

  /// Ask where to save, then export there: the pattern, or the garment as
  /// the 3D view shows it.
  Future<void> _export(
    ExportFormat format, {
    bool avatar = false,
    Movement? movement,
  }) async {
    // The first is the usual one; USD also comes with its images beside it,
    // binary for a garment that moves (text would be huge).
    final exts = switch (format) {
      ExportFormat.usd => ['usdz', movement == null ? 'usda' : 'usdc'],
      ExportFormat.svg => ['svg'],
      ExportFormat.pdfA4 || ExportFormat.pdfSingle => ['pdf'],
      ExportFormat.glb || ExportFormat.glbProtected => ['glb'],
      ExportFormat.obj => ['obj'],
      ExportFormat.stl => ['stl'],
      ExportFormat.fbx => ['fbx'],
      ExportFormat.dxf || ExportFormat.dxfRules => ['dxf'],
    };
    final name = (_summary['name'] as String?) ?? 'Rustle3D';
    final l = context.l;
    final location = await getSaveLocation(
      suggestedName: '${fileStem(name)}.${exts.first}',
      acceptedTypeGroups: [
        for (final ext in exts)
          XTypeGroup(label: ext.toUpperCase(), extensions: [ext]),
      ],
    );
    if (location == null || !mounted) return;
    try {
      await runBusy(
        context,
        widget.engine,
        l.export,
        () => widget.engine.exportFile(
          format: format,
          path: location.path,
          avatar: avatar,
          movement: movement,
        ),
        cancellable: movement != null,
      );
      if (mounted) {
        final file = location.path.split(RegExp(r'[/\\]')).last;
        _toast(
          format == ExportFormat.dxfRules
              ? l.exportedWithRules(file)
              : l.exported(file),
        );
      }
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
    }
  }

  /// A garment as a pattern file (`.r3dp`), to share or sell it.
  Future<void> _exportPatternFile() async {
    final garments = ((_summary['garments'] as List?) ?? const [])
        .cast<Map<String, dynamic>>();
    final said = await exportPatternFile(context, widget.engine, garments);
    if (said != null && mounted) _toast(said);
  }

  /// The marker dialog: the pieces laid out on the fabric.
  Future<void> _openMarker() async {
    final indicators = _run({'type': 'production.indicators'});
    await showAppDialog<void>(
      context: context,
      builder: (_) => _MarkerDialog(
        engine: widget.engine,
        summary: _summary,
        indicators: indicators is Map<String, dynamic> ? indicators : null,
      ),
    );
  }

  /// The garment in 3D for modelling programs: a dialog asks the format.
  Future<void> _openModelExport() async {
    final choice = await showAppDialog<(ExportFormat, bool, Movement?)>(
      context: context,
      builder: (_) => _ModelExportDialog(
        hasBody: _stuffing == null,
        captured: _capturedMotions(),
      ),
    );
    if (choice case (final format, final avatar, final movement) when mounted) {
      await _export(format, avatar: avatar, movement: movement);
    }
  }

  /// The game-engine export dialog; a toast once the file is written.
  Future<void> _openGameExport() async {
    final saved = await showAppDialog<String>(
      context: context,
      builder: (_) => _GameExportDialog(
        engine: widget.engine,
        name: (_summary['name'] as String?) ?? 'Rustle3D',
      ),
    );
    if (saved != null && mounted) _toast(context.l.exported(saved));
  }

  /// Ask where to save, then write the tech pack: the garment as the 3D
  /// view shows it now, front and back, then the production details, in
  /// the user's language.
  Future<void> _exportTechpack() async {
    final name = (_summary['name'] as String?) ?? 'Rustle3D';
    final l = context.l;
    final location = await getSaveLocation(
      suggestedName: '${fileStem(name)}-techpack.pdf',
      acceptedTypeGroups: [
        const XTypeGroup(label: 'PDF', extensions: ['pdf']),
      ],
    );
    if (location == null || !mounted) return;
    try {
      await runBusy(
        context,
        widget.engine,
        l.export,
        () => widget.engine.exportTechpack(
          path: location.path,
          labelsJson: jsonEncode(techpackLabels(l)),
          letter: false,
        ),
      );
      if (mounted) {
        _toast(l.exported(location.path.split(RegExp(r'[/\\]')).last));
      }
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
    }
  }

  /// The pattern at 1:1 for a projector over the cutting table: the
  /// pieces selected (all when none is), in the size shown in 3D.
  Future<void> _openProjector() async {
    final selection = widget.engine.selection();
    final String drawing;
    try {
      drawing = widget.engine.projectorDrawing(panels: selection);
    } on ApiError catch (e) {
      _toast(context.error(e));
      return;
    }
    await Navigator.of(context).push(
      PageRouteBuilder<void>(
        opaque: true,
        pageBuilder: (_, _, _) => ProjectorPage(
          drawing: jsonDecode(drawing) as Map<String, dynamic>,
          memory: ProjectorMemory(widget.libraryDir),
        ),
      ),
    );
  }

  /// Ask for a pattern file and import its pieces; a DXF's grade rule
  /// table may be picked with it (next to it, it comes along). When the file does not
  /// say how big its units are, ask which unit it was drawn in and import
  /// it again in that unit (the first import is undone).
  Future<void> _importPattern() async {
    final l = context.l;
    final files = await openFiles(
      acceptedTypeGroups: [
        XTypeGroup(
          label: l.importFiles,
          extensions: const [
            'dxf',
            'rul',
            'svg',
            'pdf',
            'json',
            'sm2d',
            'val',
            'smis',
            'smms',
            'vit',
            'vst',
          ],
        ),
      ],
    );
    if (files.isEmpty || !mounted) return;
    bool isTable(XFile f) => f.path.toLowerCase().endsWith('.rul');
    final file = files.where((f) => !isTable(f)).firstOrNull;
    final rules = files.where(isTable).firstOrNull?.path;
    if (file == null) {
      _toast(l.importRulesAlone);
      return;
    }
    Map<String, dynamic>? result = await _importFile(file.path, null, rules);
    if (result == null || !mounted) return;
    if (result['scale'] == 'assumed') {
      final unit = await _askUnits();
      if (unit != null && mounted) {
        _run({'type': 'history.undo'});
        result = await _importFile(file.path, unit, rules) ?? result;
      }
    }
    if (!mounted) return;
    _refresh();
    // A measurement file gives the avatar's body.
    if (result['panels'] == null) {
      _toast(l.measurementsImported);
      return;
    }
    final pieces = (result['panels'] as List<dynamic>).length;
    final ignored = result['ignored'] as int? ?? 0;
    final unsupported = (result['unsupported'] as List<dynamic>?)?.length ?? 0;
    _toast(
      [
        l.imported(pieces),
        if (unsupported > 0)
          l.importUnsupported(unsupported)
        else if (ignored > 0)
          l.importIgnored(ignored),
        if (result['sizes'] case final List<dynamic> sizes)
          l.importSizes(sizes.length),
        if (result['rules_left_out'] case final Map<String, dynamic> why)
          l.importOneSize(
            context.error(
              ApiError(
                code: why['code'] as String,
                args: (why['args'] as Map<String, dynamic>)
                    .cast<String, String>(),
                text: why['text'] as String,
              ),
            ),
          ),
      ].join(' '),
    );
  }

  Future<Map<String, dynamic>?> _importFile(
    String path,
    String? units,
    String? rules,
  ) async {
    try {
      final out = await runBusy(
        context,
        widget.engine,
        context.l.importPattern,
        () =>
            widget.engine.importPattern(path: path, units: units, rules: rules),
      );
      return jsonDecode(out) as Map<String, dynamic>;
    } on ApiError catch (e) {
      if (mounted) _toast(context.error(e));
      return null;
    }
  }

  Future<String?> _askUnits() {
    final l = context.l;
    return showAppDialog<String>(
      context: context,
      builder: (context) => AppDialog(
        title: l.importUnitsTitle,
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(l.importUnitsBody),
            const SizedBox(height: Space.s),
            for (final (unit, label) in [
              ('mm', l.unitMm),
              ('cm', l.unitCm),
              ('in', l.unitIn),
              ('pt', l.unitPt),
              ('px', l.unitPx),
            ])
              ListTile(
                dense: true,
                title: Text(label),
                onTap: () => Navigator.pop(context, unit),
              ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text(l.importKeep),
          ),
        ],
      ),
    );
  }

  void _allowAgents(bool allow) {
    _guard(
      () => widget.engine.allowAgents(
        libraryDir: widget.libraryDir,
        allow: allow,
      ),
    );
    setState(
      () => _agent = _guard(widget.engine.agentStatus) ?? AgentStatus.off,
    );
  }

  // Undo, redo and going back in the history select what changed.
  void _undo() {
    if (_historyAt == 0) return;
    _run({'type': 'history.undo'});
    _refresh();
  }

  void _redo() {
    if (_historyAt == _history.length) return;
    _run({'type': 'history.redo'});
    _refresh();
  }

  /// Copy the selected pieces, with what belongs to them (seams between
  /// them, notches, lines, pins, grade rules), as a clip on the system
  /// clipboard: it pastes here or in another project.
  Future<void> _copy() async {
    final l = context.l;
    if (_selection.isEmpty) return _toast(l.selectToCopy);
    final clip = _run({'type': 'panel.copy', 'panels': _selection});
    if (clip == null) return;
    await Clipboard.setData(ClipboardData(text: jsonEncode(clip)));
    if (mounted) _toast(context.keys(l.copied(_selection.length)));
  }

  /// Paste the pieces of a clip, and select them.
  Future<void> _paste() async {
    final l = context.l;
    final text = (await Clipboard.getData(Clipboard.kTextPlain))?.text;
    if (!mounted) return;
    Object? clip;
    try {
      clip = text == null ? null : jsonDecode(text);
    } on FormatException {
      clip = null;
    }
    if (clip is! Map || clip['format'] != 'rustle3d.clip') {
      return _toast(context.keys(l.nothingToPaste));
    }
    final panels = _pasteClip(clip);
    if (panels != null) _toast(l.pasted(panels.length));
  }

  /// Copies of the selected pieces beside the pattern, selected; the
  /// clipboard is left alone (spec 64).
  void _duplicate() {
    final l = context.l;
    if (_selection.isEmpty) return _toast(l.selectToDuplicate);
    final from = _selection.toSet();
    final clip = _run({'type': 'panel.copy', 'panels': _selection});
    if (clip == null) return;
    final alone = _trimsAcross(from);
    final panels = _pasteClip(clip);
    if (panels == null) return;
    _toast(
      [
        l.duplicated(panels.length),
        if (alone > 0) l.duplicatedTrims(alone),
      ].join(' '),
    );
  }

  /// How many buttons and zippers join one of `pieces` to a piece left
  /// out: they cannot come with a copy.
  int _trimsAcross(Set<String> pieces) {
    final trims = _run({'type': 'trim.list'}) as Map<String, dynamic>?;
    bool across(Iterable<Object?> on) =>
        on.any(pieces.contains) && !on.every(pieces.contains);
    return [
      for (final b in trims?['buttons'] as List? ?? const [])
        if (across([b['panel'], b['hole_panel']])) b,
      for (final z in trims?['zippers'] as List? ?? const [])
        if (across(z['panels'] as List)) z,
    ].length;
  }

  /// Paste `clip` and select its pieces: their IDs, or null if refused.
  List<String>? _pasteClip(Object clip) {
    final out = _run({'type': 'panel.paste', 'clip': clip});
    if (out == null) return null;
    final panels = [
      for (final id in (out['created'] as List<dynamic>))
        if ((id as String).startsWith('panel:')) id,
    ];
    _guard(() => widget.engine.select(panels: panels));
    _refresh();
    return panels;
  }

  /// The project's versions; after going back to one, the views show it.
  Future<void> _showVersions() async {
    final back = await showVersions(context, widget.engine);
    if (back == null || !mounted) return;
    _refresh();
    _fitBoard.value++;
    _toast(context.l.versionRestored(back));
  }

  void _goToStep(int at) {
    _run({'type': 'history.go_to', 'at': at});
    _refresh();
  }

  Future<void> _deleteSelected() async {
    // Construction lines, notches, or a single corner, go without asking.
    if (_guides.isNotEmpty || _notches.isNotEmpty) {
      _run({
        'type': 'batch',
        'commands': [
          for (final g in _guides) {'type': 'guide.remove', 'guide': g},
          for (final n in _notches) {'type': 'notch.remove', 'notch': n.id},
        ],
      });
      return _refresh();
    }
    if (_image case final image?) {
      _run({'type': 'image.remove', 'image': image});
      return _refresh();
    }
    if (_tool == 'select' && _points.length == 1 && _edges.isEmpty) {
      _run({'type': 'point.remove', 'point': _points.first.id});
      return _refresh();
    }
    final panel = _panel;
    if (panel == null) return;
    final ok = await showAppDialog<bool>(
      context: context,
      builder: (context) => AppDialog(
        title: context.l.deleteTitle(panel['name'] as String),
        content: Text(context.keys(context.l.deleteUndo)),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: Text(context.l.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(context.l.delete),
          ),
        ],
      ),
    );
    if (ok == true) {
      _run({'type': 'panel.delete', 'panel': panel['id'], 'confirm': true});
      _refresh();
    }
  }

  String _simStats() {
    final s = _sim;
    if (s == null || !s.loaded) return '';
    return context.l.statsSim(
      s.particles,
      s.backend.toUpperCase(),
      context.number(s.stepMs, 1),
      context.number(s.timeS, 1),
    );
  }

  @override
  Widget build(BuildContext context) => Stack(
    children: [
      _window(context),
      if (_asking case final asking?)
        Positioned.fill(
          child: ToolDialogLayer(
            corner: asking.corner,
            onClose: _closeTool,
            child: Builder(builder: asking.builder),
          ),
        ),
    ],
  );

  Widget _window(BuildContext context) {
    final l = context.l;
    final asking = _asking != null;
    final picking = switch (_asking?.picking) {
      final p? => ViewPicking(
        onTap: p.click,
        onHover: p.hover,
        onExit: p.leave,
      ),
      null => null,
    };
    return _ToolKeys(
      bindings: {
        // ⌘ on macOS, Ctrl elsewhere (where Ctrl+Y redoes too).
        SingleActivator(LogicalKeyboardKey.keyZ, meta: isMac, control: !isMac):
            _undo,
        SingleActivator(
          LogicalKeyboardKey.keyZ,
          meta: isMac,
          control: !isMac,
          shift: true,
        ): _redo,
        if (!isMac)
          const SingleActivator(LogicalKeyboardKey.keyY, control: true): _redo,
        SingleActivator(LogicalKeyboardKey.keyC, meta: isMac, control: !isMac):
            _copy,
        SingleActivator(LogicalKeyboardKey.keyV, meta: isMac, control: !isMac):
            _paste,
        SingleActivator(LogicalKeyboardKey.keyD, meta: isMac, control: !isMac):
            _duplicate,
        const SingleActivator(LogicalKeyboardKey.keyR): _addRectangle,
        const SingleActivator(LogicalKeyboardKey.keyV): () =>
            _setTool('select'),
        const SingleActivator(LogicalKeyboardKey.keyD): () => _setTool('draw'),
        const SingleActivator(LogicalKeyboardKey.keyS): () => _setTool('sew'),
        const SingleActivator(LogicalKeyboardKey.keyP): () => _setTool('line'),
        const SingleActivator(LogicalKeyboardKey.keyC): () => _setTool('curve'),
        const SingleActivator(LogicalKeyboardKey.keyN): () => _setTool('notch'),
        const SingleActivator(LogicalKeyboardKey.keyB): () => _setTool('bend'),
        const SingleActivator(LogicalKeyboardKey.keyL): () =>
            _setTool('straighten'),
        const SingleActivator(LogicalKeyboardKey.keyA): () =>
            _setTool('addPoint'),
        const SingleActivator(LogicalKeyboardKey.keyK): () => _setTool('cut'),
        const SingleActivator(LogicalKeyboardKey.keyG): () => _setTool('guide'),
        const SingleActivator(LogicalKeyboardKey.keyT): () =>
            _setTool('dimension'),
        const SingleActivator(LogicalKeyboardKey.keyE): _addEllipse,
        const SingleActivator(LogicalKeyboardKey.enter): _finish,
        // Only while drawing: elsewhere Tab moves between fields.
        if (_canType) const SingleActivator(LogicalKeyboardKey.tab): _typeNext,
        const SingleActivator(LogicalKeyboardKey.escape): () => setState(() {
          _polygon.clear();
          _path.clear();
          _picked.clear();
          _arcTo = null;
          _guideStart = null;
          _sewFirst = null;
          _sewChain.clear();
          _dimPicks.clear();
          _image = null;
        }),
        const SingleActivator(LogicalKeyboardKey.backspace): _backspace,
        const SingleActivator(LogicalKeyboardKey.delete): _deleteSelected,
        const SingleActivator(LogicalKeyboardKey.digit1): () =>
            _look(CameraSide.front),
        const SingleActivator(LogicalKeyboardKey.digit2): () =>
            _look(CameraSide.left),
        const SingleActivator(LogicalKeyboardKey.digit3): () =>
            _look(CameraSide.back),
        const SingleActivator(LogicalKeyboardKey.digit4): () =>
            _look(CameraSide.threeQuarter),
        const SingleActivator(LogicalKeyboardKey.digit5): () =>
            _look(CameraSide.top),
        const SingleActivator(LogicalKeyboardKey.space): () =>
            _setRunning(!(_sim?.running ?? false)),
        const SingleActivator(LogicalKeyboardKey.keyM): () =>
            _toggleMaximized(_hovered),
      },
      child: Focus(
        focusNode: _keys,
        autofocus: true,
        child: Scaffold(
          key: _scaffold,
          endDrawer: LearnPanel(onShow: _showLearn),
          body: Column(
            children: [
              _Aside(
                on: asking,
                child: _TopBar(
                  key: _tourTop,
                  projectName: (_summary['name'] as String?) ?? '',
                  dark: widget.dark,
                  onToggleTheme: widget.onToggleTheme,
                  language: widget.language,
                  onLanguage: widget.onLanguage,
                  history: _history,
                  historyAt: _historyAt,
                  onUndo: _undo,
                  onRedo: _redo,
                  onGoTo: _goToStep,
                  onExport: _export,
                  graded: _summary['grading'] != null,
                  onProduction: (what) => switch (what) {
                    'marker' => _openMarker(),
                    'techpack' => _exportTechpack(),
                    'model' => _openModelExport(),
                    'game' => _openGameExport(),
                    'pattern_file' => _exportPatternFile(),
                    _ => _openProjector(),
                  },
                  onImport: _importPattern,
                  onLibrary: _showPatternLibrary,
                  agent: _agent,
                  onAgents: () => showAgents(
                    context,
                    engine: widget.engine,
                    onAllow: _allowAgents,
                    onDisconnect: () => _guard(widget.engine.disconnectAgent),
                  ),
                  onLearn: () => _scaffold.currentState?.openEndDrawer(),
                  onHome: widget.onHome,
                  onVersions: _showVersions,
                ),
              ),
              _Aside(
                on: asking,
                child: _ActionBar(
                  picked: _pickedText(l),
                  groups: _barActions(l),
                ),
              ),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(Space.s, 0, Space.m, 0),
                  child: Stack(
                    fit: StackFit.expand,
                    children: [
                      Row(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          _Aside(
                            on: asking,
                            child: _ToolRail(
                              active: _tool,
                              shown: _groupShown,
                              keys: _spotTools,
                              onSelect: (tool) {
                                for (final (group, tools) in _ToolRail.groups) {
                                  if (tools.contains(tool)) {
                                    setState(() => _groupShown[group] = tool);
                                  }
                                }
                                switch (tool) {
                                  case 'rectangle':
                                    _addRectangle();
                                  case 'ellipse':
                                    _addEllipse();
                                  case 'sector':
                                    _addSector();
                                  case 'zipper':
                                    _addZipper();
                                  default:
                                    _setTool(tool);
                                }
                              },
                            ),
                          ),
                          if (_maximized != ViewKind.garment)
                            Expanded(
                              child: MouseRegion(
                                onEnter: (_) => _hovered = ViewKind.board,
                                child: Listener(
                                  onPointerDown: (_) => _viewPressed(),
                                  child: _ViewCard(
                                    key: _tourPattern,
                                    title: l.viewPattern,
                                    icon: Icons.architecture_outlined,
                                    maximized: _maximized == ViewKind.board,
                                    onToggleSize: () =>
                                        _toggleMaximized(ViewKind.board),
                                    child: Stack(
                                      children: [
                                        Positioned.fill(
                                          child: Listener(
                                            // Where a dimension's value is typed.
                                            onPointerDown: (e) =>
                                                _boardDown = e.localPosition,
                                            onPointerHover: (e) =>
                                                _boardPointer = e.localPosition,
                                            child: RustView(
                                              engine: widget.engine,
                                              kind: ViewKind.board,
                                              picking: picking,
                                              // Corners and edges are dragged with Select.
                                              holding:
                                                  _tool == 'select' && !asking,
                                              drawing:
                                                  _tool == 'draw' && !asking,
                                              onDrawn: (_) {
                                                _refresh();
                                                _toast(l.toastLineAdded);
                                              },
                                              pattern: switch (_tool) {
                                                _ when asking => null,
                                                'guide' => PatternPointer(
                                                  onTap: _guideTap,
                                                  onHover: _hoverAt,
                                                ),
                                                'arc' => PatternPointer(
                                                  onTap: _arcTap,
                                                ),
                                                'dart' => PatternPointer(
                                                  onTap: _dartTap,
                                                ),
                                                'pleat' => PatternPointer(
                                                  onTap: _pleatTap,
                                                ),
                                                'button' => PatternPointer(
                                                  onTap: _buttonTap,
                                                ),
                                                'hole' => PatternPointer(
                                                  onTap: _holeTap,
                                                  onHover: _hoverAt,
                                                ),
                                                'notch' => PatternPointer(
                                                  onTap: _notchTap,
                                                ),
                                                'line' ||
                                                'curve' ||
                                                'cut' => PatternPointer(
                                                  onPress: _pathPress,
                                                  onDrag: _pathDrag,
                                                  onRelease: _pathRelease,
                                                  onHover: _hoverAt,
                                                ),
                                                'bend' => PatternPointer(
                                                  onTap: _bendTap,
                                                  onPress: _handlePress,
                                                  onDrag: _handleDrag,
                                                  onRelease: _handleRelease,
                                                ),
                                                'select' => PatternPointer(
                                                  onPress: (mm, k) {
                                                    _pressed = (mm, k);
                                                    return _labelPress(mm) ||
                                                        _imagePress(mm, k) ||
                                                        _framePress(mm, k) ||
                                                        _handlePress(mm, k);
                                                  },
                                                  onDrag: (mm) =>
                                                      _labelDrag != null
                                                      ? _labelDragTo(mm)
                                                      : _imageDrag != null
                                                      ? _imageDragTo(mm)
                                                      : _frameDrag != null
                                                      ? _frameDragTo(mm)
                                                      : _handleDrag(mm),
                                                  onRelease: () {
                                                    _labelRelease();
                                                    _imageRelease();
                                                    _frameRelease();
                                                    _handleRelease();
                                                  },
                                                ),
                                                'straighten' => PatternPointer(
                                                  onTap: _straightenTap,
                                                ),
                                                'dimension' => PatternPointer(
                                                  onTap: _dimTap,
                                                  onHover: _dimHoverAt,
                                                ),
                                                'sew' => PatternPointer(
                                                  onPress: _sewPress,
                                                  onDrag: _sewDragTo,
                                                  onRelease: _sewRelease,
                                                  onHover: _sewHoverAt,
                                                ),
                                                'addPoint' => PatternPointer(
                                                  onTap: _addPointTap,
                                                ),
                                                _ => null,
                                              },
                                              overlay: (canvas, toScreen) =>
                                                  _boardOverlay(
                                                    canvas,
                                                    toScreen,
                                                    Tokens.of(context),
                                                  ),
                                              onSelection: (_) => _refresh(),
                                              onFrameTime: (ms) =>
                                                  _onFrame(true, ms),
                                              fitRequests: _fitBoard,
                                            ),
                                          ),
                                        ),
                                        // Bottom left: the size switch is
                                        // bottom right.
                                        Positioned.fill(
                                          child: LayoutBuilder(
                                            builder: (context, box) => Align(
                                              alignment: Alignment.bottomLeft,
                                              child: Padding(
                                                padding: const EdgeInsets.all(
                                                  Space.m,
                                                ),
                                                child: _BoardLayoutBar(
                                                  onFit: () =>
                                                      _fitBoard.value++,
                                                  onArrange: asking
                                                      ? null
                                                      : _arrangeBoard,
                                                  seamNumbers: _seamNumbers,
                                                  onSeamNumbers: () => setState(
                                                    () => _seamNumbers =
                                                        !_seamNumbers,
                                                  ),
                                                  aspect: box.maxHeight > 0
                                                      ? box.maxWidth /
                                                            box.maxHeight
                                                      : 1,
                                                ),
                                              ),
                                            ),
                                          ),
                                        ),
                                        if (_typing && _placed.isNotEmpty)
                                          Positioned(
                                            left: _boardPointer.dx + 16,
                                            top: _boardPointer.dy + 16,
                                            width: 220,
                                            child: _NextPointField(
                                              from: _placed.last,
                                              to: _hover == null
                                                  ? _placed.last
                                                  : Offset(
                                                      _hover!.xMm,
                                                      _hover!.yMm,
                                                    ),
                                              onPlace: _placeTyped,
                                              onDone: _typed,
                                            ),
                                          ),
                                        if (_dimField case (final c, final at))
                                          Positioned(
                                            left: at.dx - 55,
                                            top: at.dy + 12,
                                            width: 110,
                                            child: DecoratedBox(
                                              decoration: BoxDecoration(
                                                color: Tokens.of(context)
                                                    .surface,
                                                borderRadius:
                                                    BorderRadius.circular(6),
                                              ),
                                              child: _DimensionField(
                                                key: ValueKey(
                                                  'placed-${c['id']}',
                                                ),
                                                constraint: c,
                                                autofocus: true,
                                                run: (step) {
                                                  _run(step);
                                                  _refresh();
                                                },
                                                onDone: () => setState(
                                                  () => _dimField = null,
                                                ),
                                              ),
                                            ),
                                          ),
                                        // Top right: the view's title is top left.
                                        if (_outlining)
                                          Positioned(
                                            right: Space.m,
                                            top: Space.m,
                                            child: Tooltip(
                                              message: l.symmetricHalfTip,
                                              // Enter still closes the piece.
                                              child: ExcludeFocus(
                                                child: FilterChip(
                                                  avatar: const Icon(
                                                    Icons.flip_rounded,
                                                    size: 16,
                                                  ),
                                                  label: Text(l.symmetricHalf),
                                                  selected: _symmetric,
                                                  onSelected: (on) => setState(
                                                    () => _symmetric = on,
                                                  ),
                                                ),
                                              ),
                                            ),
                                          ),
                                        if (_tool == 'cut')
                                          Positioned(
                                            right: Space.m,
                                            top: Space.m,
                                            child: Tooltip(
                                              message: l.sewCutTip,
                                              // Enter still cuts.
                                              child: ExcludeFocus(
                                                child: FilterChip(
                                                  key: const ValueKey('sewCut'),
                                                  label: Text(l.sewCut),
                                                  selected: _sewCut,
                                                  onSelected: (on) => setState(
                                                    () => _sewCut = on,
                                                  ),
                                                ),
                                              ),
                                            ),
                                          ),
                                      ],
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          if (_maximized == null)
                            const SizedBox(width: Space.m),
                          if (_maximized != ViewKind.board)
                            Expanded(
                              child: MouseRegion(
                                onEnter: (_) => _hovered = ViewKind.garment,
                                child: Listener(
                                  onPointerDown: (_) => _viewPressed(),
                                  child: _ViewCard(
                                    key: _tourGarment,
                                    title: _photo == null && _scene == null
                                        ? '3D'
                                        : l.photo,
                                    maximized: _maximized == ViewKind.garment,
                                    onToggleSize: () =>
                                        _toggleMaximized(ViewKind.garment),
                                    icon: _photo == null && _scene == null
                                        ? Icons.view_in_ar_outlined
                                        : Icons.photo_camera_outlined,
                                    controls: [
                                      if (_photo == null && _scene == null) ...[
                                        _CameraBar(
                                          key: _spotCameras,
                                          onLook: _look,
                                        ),
                                        _Aside(
                                          on: asking,
                                          child: _SimControls(
                                            key: _spotSimulate,
                                            status: _sim,
                                            onRun: _setRunning,
                                            onRestart: _restart,
                                            onUntangle: _untangle,
                                            onMotion: _setMotion,
                                            captured: _capturedMotions,
                                            library: () => libraryMotions(
                                              libraryDir: widget.libraryDir,
                                            ),
                                            onLibraryMotion: _useLibraryMotion,
                                            onImportMotion: _importMotion,
                                            onMotionLibrary: _showMotionLibrary,
                                          ),
                                        ),
                                        _Aside(
                                          on: asking,
                                          child: _FitButton(
                                            view: _clothView,
                                            onView: _setClothView,
                                          ),
                                        ),
                                        if (_underwearToggle(l)
                                            case final toggle?)
                                          _Aside(on: asking, child: toggle),
                                        _Aside(
                                          on: asking,
                                          child: _Pill(
                                            key: _spotPhoto,
                                            child: _IconAction(
                                              key: const ValueKey(
                                                'photoButton',
                                              ),
                                              icon: Icons.photo_camera_outlined,
                                              tip: l.photoTip,
                                              onTap: _openScene,
                                            ),
                                          ),
                                        ),
                                      ],
                                    ],
                                    below: _tool != 'tape'
                                        ? null
                                        : _Aside(
                                            on: asking,
                                            child: _TapeCard(
                                              length: _tapeLength,
                                              onLength: (length) =>
                                                  setState(() {
                                                    _clearTape();
                                                    _tapeLength = length;
                                                  }),
                                              reading: _tape,
                                              started: _lengthFrom != null,
                                              lengthReading: _length,
                                              onClose: () => _setTool('select'),
                                            ),
                                          ),
                                    overlay: _photo == null
                                        ? null
                                        : PhotoBar(
                                            status: _photo!,
                                            videoName: _videoName,
                                            onStop: _stopPhoto,
                                            onSave: _savePhoto,
                                            onClose: _closePhoto,
                                          ),
                                    child: Stack(
                                      children: [
                                        Positioned.fill(
                                          child: RustView(
                                            engine: widget.engine,
                                            kind: ViewKind.garment,
                                            picking: picking,
                                            onSelection: (_) => _refresh(),
                                            onFrameTime: (ms) =>
                                                _onFrame(false, ms),
                                            onPinned: asking
                                                ? null
                                                : (_) {
                                                    _refresh();
                                                    _toast(l.toastPinned);
                                                  },
                                            // In the photo scene, dragging
                                            // only turns the camera.
                                            holding: _scene == null && !asking,
                                            drawing:
                                                _tool == 'draw' &&
                                                _scene == null &&
                                                !asking,
                                            onDrawn: (_) {
                                              _refresh();
                                              _toast(l.toastLineAdded);
                                            },
                                            onMeasure:
                                                _tool == 'tape' &&
                                                    _scene == null &&
                                                    !asking
                                                ? _measure
                                                : null,
                                            bodyPoints: _showPoints && !asking,
                                            onBodyPoint: _refresh,
                                          ),
                                        ),
                                        if (_fitLegend case final legend?)
                                          // Above the view's size switch.
                                          Positioned(
                                            right: Space.m,
                                            bottom: 64,
                                            child: _FitLegendCard(
                                              legend: legend,
                                            ),
                                          ),
                                        if (_drapeNotice(l) case final notice?
                                            when _photo == null &&
                                                _scene == null)
                                          // Above the buttons at the bottom.
                                          Positioned(
                                            left: Space.m,
                                            bottom: 64,
                                            child: notice,
                                          ),
                                        // Bottom left: the size switch is
                                        // bottom right.
                                        Positioned(
                                          left: Space.m,
                                          bottom: Space.m,
                                          child: Row(
                                            mainAxisSize: MainAxisSize.min,
                                            children: [
                                              if (_photo == null &&
                                                  _scene == null)
                                                _Pill(
                                                  child: _IconAction(
                                                    key: const ValueKey(
                                                      'frameBody',
                                                    ),
                                                    icon: Icons
                                                        .center_focus_strong_rounded,
                                                    tip: l.frameBodyTip,
                                                    onTap: () => _guard(
                                                      widget.engine.frameBody,
                                                    ),
                                                  ),
                                                ),
                                              if (_fitting) ...[
                                                const SizedBox(width: Space.s),
                                                const _FittingChip(),
                                              ],
                                            ],
                                          ),
                                        ),
                                      ],
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          if (_scene case final scene?) ...[
                            const SizedBox(width: Space.m),
                            _Aside(
                              on: asking || _filming,
                              child: ScenePanel(
                                engine: widget.engine,
                                scene: scene,
                                choice: _photoChoice,
                                onScene: _setScene,
                                onChoice: _setPhotoChoice,
                                onShoot: _shoot,
                                onClose: _closeScene,
                              ),
                            ),
                          ] else ...[
                            _Aside(
                              on: asking,
                              child: _DragEdge(
                                key: const ValueKey('panelEdge'),
                                axis: Axis.horizontal,
                                thickness: Space.m,
                                start: () => _layout.width,
                                onMove: (from, by) =>
                                    setState(() => _layout.width = from - by),
                                onDone: _layout.save,
                                onReset: () => setState(
                                  () => _layout
                                    ..width = PanelMemory.widthDefault
                                    ..save(),
                                ),
                              ),
                            ),
                            SizedBox(
                              width: _layout.width,
                              child: _Aside(
                                on: asking,
                                child: _RightPanel(
                                  key: _spotInspector,
                                  engine: widget.engine,
                                  body: (
                                    avatar:
                                        _summary['avatar']
                                            as Map<String, dynamic>?,
                                    object: _summary['object'] != null,
                                    check: _bodyCheck,
                                    points: _showPoints,
                                  ),
                                  bodyEdit: _bodyEdit,
                                  revision: _revision,
                                  onBody: _onBodyMenu,
                                  onBodyChanged: _refresh,
                                  selection: _selection,
                                  picked: _garment,
                                  onPick: _pickGarment,
                                  onSelect: _selectPieces,
                                  unfolded: _unfolded,
                                  onUnfolded: (now) =>
                                      setState(() => _unfold(now)),
                                  listKey: _list,
                                  listHeight: _layout.list,
                                  onListHeight: (to, {required done}) {
                                    setState(() => _layout.list = to);
                                    if (done) _layout.save();
                                  },
                                  tabs: _tabs,
                                  onTab: _showTab,
                                  onBlank: _addBlankGarment,
                                  onKeys: _keys.requestFocus,
                                  onEase: _openEase,
                                  onRefit: _openRefit,
                                  points: _points,
                                  edges: _edges,
                                  constraints: _constraints,
                                  constraintGroups: _constraintGroups,
                                  panel: _panel,
                                  images: _images,
                                  image: _image,
                                  onImage: _pickImage,
                                  summary: _summary,
                                  edge: _edge,
                                  seams: _seams,
                                  pins: _pins,
                                  refusedPins: {
                                    ...?_sim?.refusedPins.split(', '),
                                  },
                                  onUnpin: (pin) {
                                    _guard(() => widget.engine.unpin(pin: pin));
                                    _refresh();
                                  },
                                  onArc: _askArc,
                                  run: (step) async {
                                    if (_longSteps.contains(step['type'])) {
                                      await _runLong(step);
                                    } else {
                                      _run(step);
                                    }
                                    if (!mounted) return;
                                    _refresh();
                                    // A new placement, or another size on its own
                                    // body, starts the drape again from around the
                                    // body.
                                    if (step['type'] == 'panel.place' ||
                                        step['type'] == 'grading.show_size' ||
                                        step['type'] == 'grading.use_chart' ||
                                        step['type'] == 'garment.grade') {
                                      await _restart();
                                    }
                                  },
                                  runLive: _runLive,
                                  query: _run,
                                  onLibrary: _showPatternLibrary,
                                  showSizes: widget.engine.showSizes(),
                                  onShowSizes: (show) => setState(
                                    () =>
                                        widget.engine.setShowSizes(show_: show),
                                  ),
                                ),
                              ),
                            ),
                          ],
                        ],
                      ),
                      // Over the views, above their buttons and
                      // clear of the side panel.
                      Positioned(
                        left: 0,
                        right: _layout.width,
                        bottom: 64,
                        child: Center(
                          child: AgentActivityCard(engine: widget.engine),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              _StatusBar(
                hint: switch (_tool) {
                  'sew' when _sewChain.isNotEmpty => context.keys(l.hintSewRun),
                  'sew' when _sewFirst == null => context.keys(l.hintSewFirst),
                  'sew' => context.keys(l.hintSewSecond),
                  'draw' => l.hintDraw,
                  'tape' => l.hintTape,
                  'line' => l.hintLine,
                  'curve' => l.hintCurve,
                  'bend' => l.hintBend,
                  'straighten' => l.hintStraighten,
                  'addPoint' => l.hintAddPoint,
                  'arc' => l.hintArc,
                  'dart' => l.hintDart,
                  'pleat' => l.hintPleat,
                  'hole' => l.hintHole,
                  'guide' => l.hintGuide,
                  'dimension' when _dimPicks.isEmpty => l.hintDimension,
                  'dimension' => l.hintDimensionPlace,
                  'cut' => l.hintCut,
                  'notch' => l.hintNotch,
                  _ when _selection.isEmpty => context.keys(l.hintIdle),
                  _ => context.keys(l.hintSelection),
                },
                stats:
                    _simStats() +
                    l.statsRender(
                      context.number(_boardMs, 1),
                      context.number(_garmentMs, 1),
                      context.number(_fps),
                    ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// A section's title in a menu: not a choice.
PopupMenuItem<T> _menuHeader<T>(BuildContext context, String title) =>
    PopupMenuItem<T>(
      enabled: false,
      height: 28,
      child: Text(
        title,
        style: ts(
          fontSize: 11,
          fontWeight: FontWeight.w600,
          color: Tokens.of(context).textMuted,
        ),
      ),
    );

/// The window's shortcuts. None acts while a field is typed in: every key
/// is the field's then (Backspace takes a letter back, not the piece
/// selected).
class _ToolKeys extends StatelessWidget {
  const _ToolKeys({required this.bindings, required this.child});

  final Map<ShortcutActivator, VoidCallback> bindings;
  final Widget child;

  static bool get _typing {
    final at = FocusManager.instance.primaryFocus?.context;
    return at != null &&
        (at.widget is EditableText ||
            at.findAncestorWidgetOfExactType<EditableText>() != null);
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (_typing) return KeyEventResult.ignored;
    for (final MapEntry(key: activator, value: act) in bindings.entries) {
      if (activator.accepts(event, HardwareKeyboard.instance)) {
        act();
        return KeyEventResult.handled;
      }
    }
    return KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) => Focus(
    canRequestFocus: false,
    skipTraversal: true,
    onKeyEvent: _key,
    child: child,
  );
}

/// A part of the window that does not answer, and is faded to say so,
/// while a tool's dialog is open.
class _Aside extends StatelessWidget {
  const _Aside({required this.on, required this.child});

  final bool on;
  final Widget child;

  @override
  Widget build(BuildContext context) => AbsorbPointer(
    absorbing: on,
    child: AnimatedOpacity(
      opacity: on ? 0.55 : 1,
      duration: Motion.fast,
      child: child,
    ),
  );
}

class _TopBar extends StatelessWidget {
  const _TopBar({
    super.key,
    required this.projectName,
    required this.dark,
    required this.onToggleTheme,
    required this.language,
    required this.onLanguage,
    required this.history,
    required this.historyAt,
    required this.onUndo,
    required this.onGoTo,
    required this.onRedo,
    required this.onExport,
    required this.graded,
    required this.onProduction,
    required this.onImport,
    required this.onLibrary,
    required this.agent,
    required this.onAgents,
    required this.onLearn,
    required this.onHome,
    required this.onVersions,
  });

  final String projectName;
  final bool dark;
  final VoidCallback onToggleTheme;
  final String language;
  final ValueChanged<String> onLanguage;

  /// The undo history (command names, oldest first) and the steps done.
  final List<String> history;
  final int historyAt;
  final VoidCallback onUndo;
  final VoidCallback onRedo;

  /// Go back or forward until this many steps are done.
  final ValueChanged<int> onGoTo;

  /// Export in a format (with the avatar, for 3D formats).
  final ValueChanged<ExportFormat> onExport;

  /// Whether the project has a size range (a DXF can hold its rules).
  final bool graded;

  /// A production export: `marker` (the pieces laid out on the fabric),
  /// `techpack` (the tech pack PDF) or `projector` (the pattern at 1:1 on
  /// a projector).
  final ValueChanged<String> onProduction;

  /// Import a pattern drawn elsewhere.
  final VoidCallback onImport;

  /// The pattern library: add a pattern, manage the user's own.
  final VoidCallback onLibrary;

  /// AI agents: allowed or not, connected or not.
  final AgentStatus agent;
  final VoidCallback onAgents;

  final VoidCallback onLearn;
  final VoidCallback onHome;

  /// The project's versions: save one, go back to one.
  final VoidCallback onVersions;

  static final _nameStyle = ts(fontSize: 17, fontWeight: FontWeight.w600);

  /// What the bar takes besides its labels and the project's name: icons
  /// and margins, where buttons are widest (touch screens).
  static const _chrome = 640.0;

  /// Whether the labels and the project's name (up to 160, then it may be
  /// cut) fit in [width].
  bool _labelsFit(BuildContext context, double width) {
    final l = context.l;
    double measure(String text, TextStyle? style) {
      final painter = TextPainter(
        text: TextSpan(text: text, style: style),
        textDirection: Directionality.of(context),
        textScaler: MediaQuery.textScalerOf(context),
      )..layout();
      final width = painter.width;
      painter.dispose();
      return width;
    }

    final style = Theme.of(context).textTheme.labelLarge;
    final labels = [
      l.versions,
      l.learn,
      l.libraryManage,
      _AgentButton.label(l, agent),
      l.importPattern,
      l.export,
    ].fold(0.0, (sum, label) => sum + measure(label, style));
    final name = min(160, measure(projectName, _nameStyle));
    return _chrome + labels + name <= width;
  }

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      height: 56,
      child: Padding(
        // Leave room for the macOS window buttons (transparent title bar).
        padding: const EdgeInsets.only(left: 84, right: Space.m),
        child: LayoutBuilder(
          builder: (context, box) =>
              _bar(context, compact: !_labelsFit(context, box.maxWidth)),
        ),
      ),
    );
  }

  /// [compact]: icons alone, their names in their tooltips.
  Widget _bar(BuildContext context, {required bool compact}) {
    final p = Tokens.of(context);
    final l = context.l;
    return Row(
      children: [
        Tooltip(
          message: l.allProjects,
          child: InkWell(
            onTap: onHome,
            borderRadius: BorderRadius.circular(8),
            child: Padding(
              padding: const EdgeInsets.all(4),
              child: Row(
                children: [
                  Icon(
                    Icons.chevron_left_rounded,
                    size: 18,
                    color: p.textMuted,
                  ),
                  const Logo(),
                ],
              ),
            ),
          ),
        ),
        const SizedBox(width: Space.m),
        // The name takes the room left, and is cut if it needs more.
        Expanded(
          child: Row(
            children: [
              Flexible(
                child: Text(
                  projectName,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: _nameStyle.copyWith(color: p.text),
                ),
              ),
              const SizedBox(width: Space.s),
              _BarButton(
                key: const ValueKey('versionsButton'),
                icon: Icons.history_rounded,
                label: l.versions,
                tip: l.versionsTip,
                compact: compact,
                onTap: onVersions,
              ),
            ],
          ),
        ),
        _BarButton(
          icon: Icons.school_outlined,
          label: l.learn,
          compact: compact,
          onTap: onLearn,
        ),
        _BarButton(
          key: const ValueKey('libraryButton'),
          icon: Icons.collections_bookmark_outlined,
          label: l.libraryManage,
          compact: compact,
          onTap: onLibrary,
        ),
        _AgentButton(status: agent, compact: compact, onOpen: onAgents),
        _BarButton(
          icon: Icons.file_open_outlined,
          label: l.importPattern,
          tip: l.importTip,
          compact: compact,
          onTap: onImport,
        ),
        PopupMenuButton<(ExportFormat?, String)>(
          tooltip: l.export,
          onSelected: (choice) {
            if (choice.$1 case final format?) {
              onExport(format);
            } else {
              onProduction(choice.$2);
            }
          },
          itemBuilder: (_) => [
            _menuHeader(context, l.exportSectionShare),
            PopupMenuItem(
              height: 36,
              key: const Key('export-pattern_file'),
              value: (null, 'pattern_file'),
              child: Text(l.exportPatternFile),
            ),
            const PopupMenuDivider(),
            _menuHeader(context, l.exportSectionPattern),
            for (final (format, label) in [
              (ExportFormat.pdfA4, l.exportPdfA4),
              (ExportFormat.pdfSingle, l.exportPdfSingle),
              (ExportFormat.svg, l.exportSvg),
              (ExportFormat.dxf, l.exportDxf),
              if (graded) (ExportFormat.dxfRules, l.exportDxfRules),
            ])
              PopupMenuItem(
                height: 36,
                value: (format, ''),
                child: Text(label),
              ),
            const PopupMenuDivider(),
            _menuHeader(context, l.exportSection3d),
            for (final (what, label) in [
              ('model', l.exportModel),
              ('game', l.exportGame),
            ])
              PopupMenuItem(
                height: 36,
                key: Key('export-$what'),
                value: (null, what),
                child: Text(label),
              ),
            const PopupMenuDivider(),
            _menuHeader(context, l.exportSectionProduction),
            for (final (what, label) in [
              ('marker', l.exportMarker),
              ('techpack', l.exportTechpack),
              ('projector', l.exportProjector),
            ])
              PopupMenuItem(
                height: 36,
                key: Key('export-$what'),
                value: (null, what),
                child: Text(label),
              ),
          ],
          child: Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: Space.s,
              vertical: 6,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.ios_share_rounded, size: 18, color: p.accent),
                if (!compact) ...[
                  const SizedBox(width: 6),
                  Text(
                    l.export,
                    style: ts(
                      fontSize: 14,
                      fontWeight: FontWeight.w500,
                      color: p.accent,
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
        const SizedBox(width: Space.s),
        _IconAction(
          icon: Icons.undo_rounded,
          tip: historyAt > 0
              ? context.keys(
                  l.undoStep(context.stepName(history[historyAt - 1])),
                )
              : l.nothingToUndo,
          onTap: historyAt > 0 ? onUndo : null,
        ),
        _IconAction(
          icon: Icons.redo_rounded,
          tip: historyAt < history.length
              ? context.keys(l.redoStep(context.stepName(history[historyAt])))
              : l.nothingToRedo,
          onTap: historyAt < history.length ? onRedo : null,
        ),
        _HistoryButton(steps: history, at: historyAt, onGoTo: onGoTo),
        const SizedBox(width: Space.s),
        LanguageButton(current: language, onChanged: onLanguage),
        _IconAction(
          icon: dark ? Icons.light_mode_outlined : Icons.dark_mode_outlined,
          tip: dark ? l.themeLight : l.themeDark,
          onTap: onToggleTheme,
        ),
      ],
    );
  }
}

/// A button of the top bar: an icon and its name, or the icon alone.
class _BarButton extends StatelessWidget {
  const _BarButton({
    super.key,
    required this.icon,
    required this.label,
    this.tip,
    required this.compact,
    required this.onTap,
  });

  final IconData icon;
  final String label;

  /// What it does, when its name does not say enough.
  final String? tip;
  final bool compact;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    if (compact) {
      return IconButton(
        onPressed: onTap,
        tooltip: tip == null ? label : '$label\n$tip',
        icon: Icon(icon, size: 18, color: Tokens.of(context).accent),
      );
    }
    final button = TextButton.icon(
      onPressed: onTap,
      icon: Icon(icon, size: 18),
      label: Text(label),
    );
    return tip == null ? button : Tooltip(message: tip, child: button);
  }
}

/// Says the body is being fitted to new measurements, over the 3D view
/// (which shows the old body until then).
class _FittingChip extends StatelessWidget {
  const _FittingChip();

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: Space.m, vertical: 6),
      decoration: BoxDecoration(
        color: p.surface.withValues(alpha: 0.92),
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            width: 14,
            height: 14,
            child: CircularProgressIndicator(strokeWidth: 2, color: p.accent),
          ),
          const SizedBox(width: Space.s),
          Text(
            context.l.bodyFitting,
            style: ts(fontSize: 12, color: p.textMuted),
          ),
        ],
      ),
    );
  }
}

/// The undo history as a list: the steps done, then the undone ones
/// (muted); a click goes back or forward to just after that step.
class _HistoryButton extends StatelessWidget {
  const _HistoryButton({
    required this.steps,
    required this.at,
    required this.onGoTo,
  });

  final List<String> steps;
  final int at;
  final ValueChanged<int> onGoTo;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    Widget row(int target, String label, IconData icon) {
      final current = target == at;
      final undone = target > at;
      return MenuItemButton(
        onPressed: current ? null : () => onGoTo(target),
        leadingIcon: Icon(
          current ? Icons.arrow_right_rounded : icon,
          size: 18,
          color: current ? p.accent : p.textMuted,
        ),
        child: Text(
          label,
          style: ts(
            fontSize: 13,
            fontWeight: current ? FontWeight.w600 : FontWeight.w400,
            color: current
                ? p.text
                : undone
                ? p.textMuted.withValues(alpha: 0.6)
                : p.text,
          ),
        ),
      );
    }

    return MenuAnchor(
      menuChildren: [
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.m, Space.s, Space.m, 4),
          child: Text(
            l.historyTitle,
            style: ts(
              fontSize: 12,
              fontWeight: FontWeight.w600,
              color: p.textMuted,
            ),
          ),
        ),
        ConstrainedBox(
          constraints: const BoxConstraints(maxHeight: 420, minWidth: 220),
          child: SingleChildScrollView(
            // The latest steps first: the ones a user goes back to.
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (var i = steps.length; i >= 1; i--)
                  row(i, context.stepName(steps[i - 1]), Icons.circle_outlined),
                row(0, l.historyStart, Icons.folder_open_outlined),
              ],
            ),
          ),
        ),
      ],
      builder: (context, menu, _) => _IconAction(
        icon: Icons.history_rounded,
        tip: l.historyTip,
        onTap: () => menu.isOpen ? menu.close() : menu.open(),
      ),
    );
  }
}

class _IconAction extends StatelessWidget {
  const _IconAction({
    super.key,
    required this.icon,
    required this.tip,
    required this.onTap,
  });

  final IconData icon;
  final String tip;

  /// `null` greys the action out.
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final color = onTap == null
        ? p.textMuted.withValues(alpha: 0.35)
        : p.textMuted;
    return Tooltip(
      message: tip,
      child: IconButton(
        onPressed: onTap,
        icon: Icon(icon, size: 19, color: color),
        style: IconButton.styleFrom(
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(Tokens.radius(context, 0.5)),
          ),
        ),
      ),
    );
  }
}

/// A point of a Curve or Cut path (mm): a corner, or a smooth point whose
/// curve leaves towards [handle] (and arrives from its mirror image).
class _Anchor {
  _Anchor(this.at, {Offset? handle, this.arcIn, this.square, this.parallel})
    : handle = handle == null || (handle - at).distance < 1 ? null : handle;

  final Offset at;

  /// The handle of the curve leaving a smooth point (the one arriving is
  /// its mirror).
  final Offset? handle;
  Offset? get handleIn => handle == null ? null : at * 2 - handle!;

  /// The handles of the arc arriving here, dragged with Line.
  final (Offset, Offset)? arcIn;

  /// The edge arriving here landed square or parallel to the outline's
  /// segment of that index.
  final int? square;
  final int? parallel;

  /// The same point, its handle pulled out to `h`.
  _Anchor withHandle(Offset h) =>
      _Anchor(at, handle: h, arcIn: arcIn, square: square, parallel: parallel);
}

/// A rail tool's tip: to the right of the button, centred on it, kept on
/// screen.
Offset _besideRail(TooltipPositionContext c) {
  final x = c.target.dx + c.targetSize.width / 2 + 8;
  final y = c.target.dy - c.tooltipSize.height / 2;
  final bottom = c.overlaySize.height - c.tooltipSize.height;
  return Offset(x, y.clamp(0, bottom < 0 ? 0 : bottom));
}

/// One rail tool: id, icon, name, key, hint.
typedef _RailTool = (String, IconData, String, String, String);

class _ToolRail extends StatelessWidget {
  const _ToolRail({
    required this.active,
    required this.shown,
    required this.keys,
    required this.onSelect,
  });

  final String active;

  /// The tool shown on each group's button: the last one used.
  final Map<String, String> shown;

  /// Buttons Learn points at, by tool.
  final Map<String, GlobalKey> keys;
  final ValueChanged<String> onSelect;

  /// The groups: one button, a menu of their tools.
  static const groups = [
    ('shapes', ['rectangle', 'ellipse', 'sector']),
    ('curves', ['bend', 'straighten', 'addPoint', 'arc']),
    ('details', ['dart', 'pleat']),
    ('trims', ['button', 'zipper']),
  ];

  static List<_RailTool> _details(L l) => [
    ('dart', Icons.change_history_rounded, l.toolDart, '', l.toolDartHint),
    ('pleat', Icons.view_week_outlined, l.toolPleat, '', l.toolPleatHint),
  ];

  static List<_RailTool> _trims(L l) => [
    (
      'button',
      Icons.radio_button_checked_rounded,
      l.toolButton,
      '',
      l.toolButtonHint,
    ),
    (
      'zipper',
      Icons.vertical_split_outlined,
      l.toolZipper,
      '',
      l.toolZipperHint,
    ),
  ];

  static List<_RailTool> _shapes(L l) => [
    (
      'rectangle',
      Icons.crop_square_rounded,
      l.toolRectangle,
      'R',
      l.toolRectangleHint,
    ),
    ('ellipse', Icons.circle_outlined, l.toolEllipse, 'E', l.toolEllipseHint),
    ('sector', Icons.donut_large_rounded, l.toolSector, '', l.toolSectorHint),
  ];

  static List<_RailTool> _curveEdits(L l) => [
    ('bend', Icons.gesture_rounded, l.toolBend, 'B', l.toolBendHint),
    (
      'straighten',
      Icons.horizontal_rule_rounded,
      l.toolStraighten,
      'L',
      l.toolStraightenHint,
    ),
    (
      'addPoint',
      Icons.add_circle_outline_rounded,
      l.toolAddPoint,
      'A',
      l.toolAddPointHint,
    ),
    ('arc', Icons.looks_rounded, l.toolArc, '', l.toolArcHint),
  ];

  /// The rail, top to bottom, in sections set apart by a line: drawing,
  /// measuring, sewing, trims. In a section, a list is a group (one
  /// button, a menu).
  static List<List<Object>> _sections(L l) => [
    [
      ('select', Icons.near_me_outlined, l.toolSelect, 'V', l.toolSelectHint),
      ('shapes', l.toolShapes, _shapes(l)),
      ('line', Icons.polyline_outlined, l.toolLine, 'P', l.toolLineHint),
      ('curve', Icons.draw_outlined, l.toolCurve, 'C', l.toolCurveHint),
      ('curves', l.toolEditCurve, _curveEdits(l)),
      ('cut', Icons.content_cut_rounded, l.toolCut, 'K', l.toolCutHint),
      (
        'hole',
        Icons.radio_button_unchecked_rounded,
        l.toolHole,
        '',
        l.toolHoleHint,
      ),
      ('draw', Icons.brush_rounded, l.toolDraw, 'D', l.toolDrawHint),
    ],
    [
      ('guide', Icons.linear_scale_rounded, l.toolGuide, 'G', l.toolGuideHint),
      (
        'dimension',
        Icons.square_foot_rounded,
        l.toolDimension,
        'T',
        l.toolDimensionHint,
      ),
      ('tape', Icons.straighten_rounded, l.toolTape, '', l.toolTapeHint),
    ],
    [
      (
        'notch',
        Icons.vertical_align_center_rounded,
        l.toolNotch,
        'N',
        l.toolNotchHint,
      ),
      ('details', l.toolDetails, _details(l)),
      ('sew', Icons.link_rounded, l.toolSew, 'S', l.toolSewHint),
    ],
    [('trims', l.toolTrims, _trims(l))],
  ];

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    TextSpan line(_RailTool t, {bool first = false}) {
      final (_, _, name, key, hint) = t;
      return TextSpan(
        children: [
          TextSpan(
            text: '${first ? '' : '\n\n'}$name  ',
            style: ts(fontWeight: FontWeight.w600),
          ),
          TextSpan(
            text: key,
            style: ts(color: p.surface.withValues(alpha: 0.6)),
          ),
          TextSpan(text: '\n$hint'),
        ],
      );
    }

    Widget button(
      _RailTool shown,
      String tip,
      InlineSpan message, {
      required bool active,
      required VoidCallback? onTap,
      void Function(BuildContext)? onMenu,
    }) {
      final (id, icon, _, _, _) = shown;
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 2),
        child: Tooltip(
          richMessage: message,
          // Beside the rail, not over the next tool: the pointer can go
          // up and down the rail without the tip in the way.
          positionDelegate: _besideRail,
          child: Builder(
            builder: (context) => _RailButton(
              key: keys[id],
              icon: icon,
              label: tip,
              active: active,
              grouped: onMenu != null,
              onTap: onMenu == null ? onTap! : () => onMenu(context),
            ),
          ),
        ),
      );
    }

    return Container(
      width: 52,
      margin: const EdgeInsets.only(right: Space.s),
      padding: const EdgeInsets.symmetric(vertical: Space.s),
      decoration: BoxDecoration(
        color: p.surface,
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
        border: Border.all(color: p.border),
      ),
      // Scrolls in a short window rather than cut its last tools off.
      child: SingleChildScrollView(
        child: Column(
          children: [
            for (final (i, section) in _sections(l).indexed) ...[
              if (i > 0)
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: Space.s,
                    vertical: Space.xs,
                  ),
                  child: Divider(color: p.border, height: 1),
                ),
              for (final t in section)
                if (t is _RailTool)
                  button(
                    t,
                    t.$3,
                    line(t, first: true),
                    active: t.$1 == active,
                    onTap: () => onSelect(t.$1),
                  )
                else if (t case (
                  final String group,
                  final String name,
                  final List<_RailTool> tools,
                ))
                  button(
                    tools.firstWhere(
                      (x) => x.$1 == shown[group],
                      orElse: () => tools.first,
                    ),
                    name,
                    TextSpan(
                      children: [
                        TextSpan(
                          text: '$name\n',
                          style: ts(fontWeight: FontWeight.w700),
                        ),
                        for (final (i, x) in tools.indexed)
                          line(x, first: i == 0),
                      ],
                    ),
                    active: tools.any((x) => x.$1 == active),
                    onTap: null,
                    onMenu: (context) => _openGroup(context, tools),
                  ),
            ],
          ],
        ),
      ),
    );
  }

  /// The group's tools in a menu beside its button.
  Future<void> _openGroup(BuildContext context, List<_RailTool> group) async {
    final box = context.findRenderObject() as RenderBox?;
    final overlay =
        Overlay.of(context).context.findRenderObject() as RenderBox?;
    if (box == null || overlay == null) return;
    final at = box.localToGlobal(
      box.size.topRight(const Offset(6, 0)),
      ancestor: overlay,
    );
    final p = Tokens.of(context);
    final picked = await showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(
        at.dx,
        at.dy,
        overlay.size.width - at.dx,
        overlay.size.height - at.dy,
      ),
      items: [
        for (final (id, icon, name, key, _) in group)
          PopupMenuItem(
            value: id,
            child: Row(
              children: [
                Icon(
                  icon,
                  size: 18,
                  color: id == active ? p.accent : p.textMuted,
                ),
                const SizedBox(width: Space.s),
                Expanded(child: Text(name)),
                const SizedBox(width: Space.m),
                Text(key, style: ts(color: p.textMuted)),
              ],
            ),
          ),
      ],
    );
    if (picked != null) onSelect(picked);
  }
}

class _RailButton extends StatefulWidget {
  const _RailButton({
    super.key,
    required this.icon,
    required this.label,
    required this.active,
    required this.grouped,
    required this.onTap,
  });

  final IconData icon;

  /// For screen readers and tests.
  final String label;
  final bool active;

  /// Opens a menu of tools: marked with a small corner.
  final bool grouped;
  final VoidCallback onTap;

  @override
  State<_RailButton> createState() => _RailButtonState();
}

class _RailButtonState extends State<_RailButton> {
  bool _hover = false;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final bg = widget.active
        ? p.accentSoft
        : (_hover ? p.surfaceMuted : Colors.transparent);
    final color = widget.active ? p.accent : p.textMuted;
    return Semantics(
      button: true,
      label: widget.label,
      child: MouseRegion(
        onEnter: (_) => setState(() => _hover = true),
        onExit: (_) => setState(() => _hover = false),
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          onTap: widget.onTap,
          child: AnimatedContainer(
            duration: Motion.fast,
            curve: Motion.curve,
            width: 38,
            height: 38,
            decoration: BoxDecoration(
              color: bg,
              borderRadius: BorderRadius.circular(Tokens.radius(context, 0.75)),
            ),
            child: Stack(
              alignment: Alignment.center,
              children: [
                Icon(widget.icon, size: 20, color: color),
                if (widget.grouped)
                  Positioned(
                    right: 3,
                    bottom: 3,
                    child: CustomPaint(
                      size: const Size(5, 5),
                      painter: _CornerPainter(color),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// The small corner marking a button that opens more tools.
class _CornerPainter extends CustomPainter {
  const _CornerPainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final path = Path()
      ..moveTo(size.width, 0)
      ..lineTo(size.width, size.height)
      ..lineTo(0, size.height)
      ..close();
    canvas.drawPath(path, Paint()..color = color);
  }

  @override
  bool shouldRepaint(_CornerPainter old) => old.color != color;
}

class _ViewCard extends StatelessWidget {
  const _ViewCard({
    super.key,
    required this.title,
    required this.icon,
    required this.child,
    required this.maximized,
    required this.onToggleSize,
    this.controls = const [],
    this.below,
    this.overlay,
  });

  final String title;
  final IconData icon;
  final Widget child;

  /// Groups of buttons along the top, on as many lines as they need.
  final List<Widget> controls;

  /// Under the title and the buttons, on the left.
  final Widget? below;

  /// The view takes the space of both views; [onToggleSize] switches.
  final bool maximized;
  final VoidCallback onToggleSize;

  /// Shown along the bottom; while it is, the view takes no input.
  final Widget? overlay;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Container(
      decoration: BoxDecoration(
        color: p.surface,
        borderRadius: BorderRadius.circular(Tokens.radius(context)),
        border: Border.all(color: p.border),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(alpha: 0.04),
            blurRadius: 16,
            offset: const Offset(0, 4),
          ),
        ],
      ),
      clipBehavior: Clip.antiAlias,
      child: Stack(
        children: [
          Positioned.fill(
            child: AbsorbPointer(absorbing: overlay != null, child: child),
          ),
          // The size switch in the bottom corner (the top is full on the
          // 3D view), over the overlay when there is one.
          Positioned(
            left: Space.m,
            right: Space.m,
            bottom: Space.m,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                _Pill(
                  child: _IconAction(
                    key: ValueKey(maximized ? 'restoreViews' : 'maximizeView'),
                    icon: maximized
                        ? Icons.close_fullscreen_rounded
                        : Icons.open_in_full_rounded,
                    tip: maximized
                        ? context.l.restoreViewsTip
                        : context.l.maximizeViewTip,
                    onTap: onToggleSize,
                  ),
                ),
                if (overlay != null) ...[
                  const SizedBox(height: Space.s),
                  overlay!,
                ],
              ],
            ),
          ),
          Positioned.fill(
            child: Padding(
              padding: const EdgeInsets.all(Space.m),
              child: CustomMultiChildLayout(
                delegate: _ViewHeaderLayout(controls.length),
                children: [
                  LayoutId(id: _ViewHeaderLayout.title, child: _title(p)),
                  for (final (i, group) in controls.indexed)
                    LayoutId(
                      id: i,
                      // Smaller rather than cut in a view narrower than it.
                      child: FittedBox(fit: BoxFit.scaleDown, child: group),
                    ),
                  if (below != null)
                    LayoutId(id: _ViewHeaderLayout.below, child: below!),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _title(Palette p) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
    decoration: BoxDecoration(
      color: p.surface.withValues(alpha: 0.85),
      borderRadius: BorderRadius.circular(999),
      border: Border.all(color: p.border),
    ),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(icon, size: 14, color: p.textMuted),
        const SizedBox(width: 6),
        Text(
          title,
          style: ts(
            fontSize: 12,
            fontWeight: FontWeight.w600,
            color: p.textMuted,
          ),
        ),
      ],
    ),
  );
}

/// A view's title on the left and its groups of buttons on the right, on
/// as few lines as they fit on. The last line is filled first: the first
/// one shares its width with the title.
class _ViewHeaderLayout extends MultiChildLayoutDelegate {
  _ViewHeaderLayout(this.groups);

  static const title = 'title';
  static const below = 'below';

  /// The number of groups; their ids are their places.
  final int groups;

  @override
  void performLayout(Size size) {
    const gap = Space.s;
    final loose = BoxConstraints.loose(size);
    final titleSize = layoutChild(title, loose);
    positionChild(title, Offset.zero);
    final sizes = [for (var i = 0; i < groups; i++) layoutChild(i, loose)];

    double width(Iterable<int> line) =>
        line.fold(-gap, (sum, i) => sum + gap + sizes[i].width);
    final lines = <List<int>>[];
    var left = [for (var i = 0; i < groups; i++) i];
    while (left.isNotEmpty &&
        width(left) > size.width - titleSize.width - gap) {
      var from = left.length - 1;
      while (from > 0 && width(left.skip(from - 1)) <= size.width) {
        from--;
      }
      lines.insert(0, left.sublist(from));
      left = left.sublist(0, from);
    }
    // Beside the title, or the title alone.
    lines.insert(0, left);

    var y = 0.0;
    for (final (n, line) in lines.indexed) {
      final height = line.fold(
        n == 0 ? titleSize.height : 0.0,
        (h, i) => max(h, sizes[i].height),
      );
      var x = size.width - width(line);
      for (final i in line) {
        positionChild(i, Offset(x, y + (height - sizes[i].height) / 2));
        x += sizes[i].width + gap;
      }
      y += height + gap;
    }
    if (hasChild(below)) {
      layoutChild(
        below,
        BoxConstraints.loose(Size(size.width, max(0, size.height - y))),
      );
      positionChild(below, Offset(0, y));
    }
  }

  @override
  bool shouldRelayout(_ViewHeaderLayout old) => old.groups != groups;
}

/// A turn or a scaling of the selected piece, dragged by a handle of its
/// frame: about `pivot` (its centre to turn, the opposite corner to
/// scale) from where the pointer pressed (`grab`); `corner` is the
/// bounding-box corner grabbed to scale, null to turn. What is applied so
/// far: `angle` (degrees) or `factor` (across, up and down).
class _FrameDrag {
  _FrameDrag(this.panel, this.pivot, this.grab, this.corner);

  final String panel;
  final Offset pivot;
  final Offset grab;
  final Offset? corner;
  double angle = 0;
  Offset factor = const Offset(1, 1);

  /// The pattern refused a step: the rest of the drag does nothing.
  bool refused = false;
}

class _StatusBar extends StatelessWidget {
  const _StatusBar({required this.hint, required this.stats});

  final String hint;
  final String stats;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final style = ts(fontSize: 12, color: p.textMuted);
    return SizedBox(
      height: 34,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: Space.l),
        child: Row(
          children: [
            Icon(Icons.lightbulb_outline_rounded, size: 14, color: p.textMuted),
            const SizedBox(width: 6),
            Expanded(
              child: Text(hint, style: style, overflow: TextOverflow.ellipsis),
            ),
            Text(
              stats,
              style: style.copyWith(
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// A rounded, translucent holder for buttons over a view.
class _Pill extends StatelessWidget {
  const _Pill({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Container(
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: p.surface.withValues(alpha: 0.85),
        borderRadius: BorderRadius.circular(999),
        border: Border.all(color: p.border),
      ),
      child: child,
    );
  }
}

/// Says what went wrong with the drape.
class _DrapeNotice extends StatelessWidget {
  const _DrapeNotice({super.key, required this.icon, required this.text});

  final IconData icon;
  final String text;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Container(
      constraints: const BoxConstraints(maxWidth: 280),
      padding: const EdgeInsets.all(Space.m),
      decoration: BoxDecoration(
        color: p.surface.withValues(alpha: 0.95),
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: p.danger),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(icon, size: 18, color: p.danger),
          const SizedBox(width: Space.s),
          Expanded(child: Text(text)),
        ],
      ),
    );
  }
}

/// Show every piece of the board, or lay them out in a shape.
class _BoardLayoutBar extends StatelessWidget {
  const _BoardLayoutBar({
    required this.onFit,
    required this.onArrange,
    required this.aspect,
    required this.seamNumbers,
    required this.onSeamNumbers,
  });

  final VoidCallback onFit;

  /// The seams' numbers are shown; [onSeamNumbers] shows or hides them.
  final bool seamNumbers;
  final VoidCallback onSeamNumbers;

  /// Called with a `pattern.arrange` shape; null: not now.
  final ValueChanged<Object>? onArrange;

  /// The board's width over its height.
  final double aspect;

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    return _Pill(
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          _IconAction(
            key: const ValueKey('fitBoard'),
            icon: Icons.fit_screen_rounded,
            tip: l.fitBoardTip,
            onTap: onFit,
          ),
          PopupMenuButton<Object>(
            key: const ValueKey('arrangeBoard'),
            tooltip: l.arrangeBoardTip,
            enabled: onArrange != null,
            onSelected: onArrange,
            itemBuilder: (_) => [
              PopupMenuItem(value: 'square', child: Text(l.arrangeSquare)),
              PopupMenuItem(
                value: {'aspect': aspect.clamp(0.1, 10.0)},
                child: Text(l.arrangeWindow),
              ),
              PopupMenuItem(
                value: 'a4_portrait',
                child: Text(l.arrangeA4Portrait),
              ),
              PopupMenuItem(
                value: 'a4_landscape',
                child: Text(l.arrangeA4Landscape),
              ),
            ],
            icon: Icon(Icons.dashboard_rounded, size: 19, color: p.textMuted),
          ),
          Tooltip(
            message: seamNumbers ? l.hideSeamNumbersTip : l.showSeamNumbersTip,
            child: IconButton(
              key: const ValueKey('seamNumbers'),
              onPressed: onSeamNumbers,
              isSelected: seamNumbers,
              icon: Icon(
                Icons.tag_rounded,
                size: 19,
                color: seamNumbers ? p.accent : p.textMuted,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Look at the body from the front, the side, the back, three
/// quarters or above.
class _CameraBar extends StatelessWidget {
  const _CameraBar({super.key, required this.onLook});

  final ValueChanged<CameraSide> onLook;

  static List<(CameraSide, String, String)> _sides(L l) => [
    (CameraSide.front, l.camFront, l.camFrontTip),
    (CameraSide.left, l.camSide, l.camSideTip),
    (CameraSide.back, l.camBack, l.camBackTip),
    (CameraSide.threeQuarter, '¾', l.camThreeQuarterTip),
    (CameraSide.top, l.camTop, l.camTopTip),
  ];

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    return Container(
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: p.surface.withValues(alpha: 0.85),
        borderRadius: BorderRadius.circular(999),
        border: Border.all(color: p.border),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          for (final (side, label, tip) in _sides(context.l))
            Tooltip(
              message: tip,
              child: TextButton(
                onPressed: () => onLook(side),
                style: TextButton.styleFrom(
                  visualDensity: VisualDensity.compact,
                  minimumSize: const Size(36, 32),
                  padding: const EdgeInsets.symmetric(horizontal: 10),
                  foregroundColor: p.textMuted,
                  shape: const StadiumBorder(),
                ),
                child: Text(
                  label,
                  style: ts(fontSize: 12.5, fontWeight: FontWeight.w600),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// Simulate / pause, restart and the avatar's motion, over the 3D view.
class _SimControls extends StatelessWidget {
  const _SimControls({
    super.key,
    required this.status,
    required this.onRun,
    required this.onRestart,
    required this.onUntangle,
    required this.onMotion,
    required this.captured,
    required this.library,
    required this.onLibraryMotion,
    required this.onImportMotion,
    required this.onMotionLibrary,
  });

  final SimStatus? status;
  final ValueChanged<bool> onRun;
  final VoidCallback onRestart;

  /// Untangle the cloth again (greyed out while it is untangled, or with
  /// nothing draped).
  final VoidCallback onUntangle;

  /// A motion's name, or `null` to stand still.
  final ValueChanged<String?> onMotion;

  /// The project's captured motions (their paths in the project), read
  /// when the menu opens.
  final List<String> Function() captured;

  /// The user's library's motions, by name, read when the menu opens.
  final List<String> Function() library;
  final ValueChanged<String> onLibraryMotion;
  final VoidCallback onImportMotion;
  final VoidCallback onMotionLibrary;

  /// The menu's values for importing a motion and for the library (never
  /// a motion's path), and the prefix of a library motion's value.
  static const _import = '*import';
  static const _manage = '*library';
  static const _fromLibrary = '*library:';

  /// A captured motion's label: its file name without `.bvh`.
  static String _label(String path) {
    final name = path.split('/').last;
    return name.toLowerCase().endsWith('.bvh')
        ? name.substring(0, name.length - 4)
        : name;
  }

  static List<(String?, String)> _motions(L l) => [
    (null, l.motionStill),
    ('walk', l.motionWalk),
    ('idle', l.motionIdle),
    ('turn', l.motionTurn),
    ('raise_arms', l.motionRaiseArms),
  ];

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final running = status?.running ?? false;
    return Container(
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: p.surface.withValues(alpha: 0.85),
        borderRadius: BorderRadius.circular(999),
        border: Border.all(color: p.border),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Tooltip(
            message: running ? context.l.pauseTip : context.l.simulateTip,
            child: FilledButton.icon(
              onPressed: () => onRun(!running),
              style: FilledButton.styleFrom(
                visualDensity: VisualDensity.compact,
                padding: const EdgeInsets.symmetric(horizontal: 14),
              ),
              icon: Icon(
                running ? Icons.pause_rounded : Icons.play_arrow_rounded,
                size: 18,
              ),
              label: Text(running ? context.l.pause : context.l.simulate),
            ),
          ),
          const SizedBox(width: 2),
          _IconAction(
            icon: Icons.restart_alt_rounded,
            tip: context.l.restartTip,
            onTap: onRestart,
          ),
          _IconAction(
            key: const ValueKey('untangleButton'),
            icon: Icons.auto_fix_high_rounded,
            tip: context.l.untangleTip,
            onTap: (status?.loaded ?? false) && !(status?.untangling ?? false)
                ? onUntangle
                : null,
          ),
          _motionMenu(context),
        ],
      ),
    );
  }

  Widget _motionMenu(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final current = status?.motion;
    // Menu values cannot be null: '' stands for standing still.
    return PopupMenuButton<String>(
      key: const ValueKey('motionButton'),
      tooltip: l.motionTip,
      onSelected: (choice) {
        if (choice == _import) {
          onImportMotion();
        } else if (choice == _manage) {
          onMotionLibrary();
        } else if (choice.startsWith(_fromLibrary)) {
          onLibraryMotion(choice.substring(_fromLibrary.length));
        } else {
          onMotion(choice.isEmpty ? null : choice);
        }
      },
      itemBuilder: (_) {
        final files = captured();
        // Library motions the project already has a copy of are listed
        // once, as the project's.
        final names = {for (final f in files) _label(f)};
        final library = this.library().where((n) => !names.contains(n));
        return [
          for (final (motion, label) in _motions(l))
            CheckedPopupMenuItem(
              value: motion ?? '',
              checked: motion == current,
              child: Text(label),
            ),
          if (files.isNotEmpty || library.isNotEmpty) const PopupMenuDivider(),
          for (final path in files)
            CheckedPopupMenuItem(
              value: path,
              checked: path == current,
              child: Text(_label(path)),
            ),
          for (final name in library)
            CheckedPopupMenuItem(
              value: '$_fromLibrary$name',
              checked: false,
              child: Text(name),
            ),
          const PopupMenuDivider(),
          PopupMenuItem(
            key: const ValueKey('motionImport'),
            value: _import,
            child: Text(l.motionImport),
          ),
          PopupMenuItem(
            key: const ValueKey('motionLibrary'),
            value: _manage,
            child: Text(l.motionLibraryMenu),
          ),
        ];
      },
      icon: Icon(
        Icons.directions_walk_rounded,
        size: 19,
        color: current == null ? p.textMuted : p.accent,
      ),
    );
  }
}

/// AI agents: let one connect (`r3d mcp --attach`), see whether one is,
/// disconnect it.
class _AgentButton extends StatelessWidget {
  const _AgentButton({
    required this.status,
    required this.compact,
    required this.onOpen,
  });

  final AgentStatus status;

  /// The icon alone; its colour still says the status.
  final bool compact;
  final VoidCallback onOpen;

  static String label(L l, AgentStatus status) => switch (status) {
    AgentStatus.off => l.agents,
    AgentStatus.waiting => l.agentsWaiting,
    AgentStatus.connected => l.agentConnected,
  };

  @override
  Widget build(BuildContext context) {
    final p = Tokens.of(context);
    final l = context.l;
    final connected = status == AgentStatus.connected;
    final label = _AgentButton.label(l, status);
    final color = status == AgentStatus.off ? p.textMuted : p.accent;
    return Tooltip(
      message: compact ? '$label\n${l.agentsTip}' : l.agentsTip,
      child: InkWell(
        key: const ValueKey('agentsButton'),
        onTap: onOpen,
        borderRadius: BorderRadius.circular(999),
        child: AnimatedContainer(
          duration: Motion.fast,
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
          decoration: BoxDecoration(
            color: connected ? p.accentSoft : Colors.transparent,
            borderRadius: BorderRadius.circular(999),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(Icons.smart_toy_outlined, size: 18, color: color),
              if (!compact) ...[
                const SizedBox(width: 6),
                Text(
                  label,
                  style: ts(
                    fontSize: 13,
                    fontWeight: FontWeight.w500,
                    color: color,
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
