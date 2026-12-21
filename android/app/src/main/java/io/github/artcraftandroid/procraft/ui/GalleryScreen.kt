package io.github.artcraftandroid.procraft.ui

import io.github.artcraftandroid.procraft.tr
import androidx.compose.animation.togetherWith
import kotlinx.coroutines.launch
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.activity.compose.BackHandler
import android.graphics.BitmapFactory
import android.graphics.BlurMaskFilter
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Checkbox
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewModelScope
import io.github.artcraftandroid.procraft.canvas.CanvasViewModel
import io.github.artcraftandroid.procraft.gallery.Artwork
import io.github.artcraftandroid.procraft.gallery.GalleryEntry
import io.github.artcraftandroid.procraft.gallery.CanvasPreset
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import io.github.artcraftandroid.procraft.core.GalleryAction

/**
 * A gallery cell's sizes: its pitch both ways (the screen's width over the columns, three upright
 * and four on its side, two on a phone: [galleryColumns]), the content's width (40 less) and the
 * thumbnail box's height (82 less).
 */
private data class CellSize(val pitch: Dp, val width: Dp, val thumb: Dp, val height: Dp = pitch, val top: Dp = 39.dp)

private fun cellSize(screenWidth: Dp, columns: Int): CellSize {
    val pitch = screenWidth / columns
    return CellSize(pitch, pitch - 40.dp, pitch - 82.dp)
}

private val LocalCell = androidx.compose.runtime.staticCompositionLocalOf { cellSize(747.dp, 3) }
private val NewCanvasWidth = 347.dp

/** How long an artwork can take to open before the gallery says it is opening. */
private const val SLOW_OPENING_MS = 500L

/**
 * An artwork opening: a turning ring and "Opening…" over everything, nothing under it touched.
 * Over the gallery it dims it ([opaque] false); on the canvas screen, where the surface is
 * still black until the first frame is drawn, it is the surround's own colour instead, so the
 * wait never shows as a black, frozen screen. It turns on the main thread, which opening now
 * leaves free (see CanvasViewModel.start).
 */
@Composable
internal fun OpeningOverlay(opaque: Boolean) {
    val turn = androidx.compose.animation.core.rememberInfiniteTransition(label = "opening")
    val angle by turn.animateFloat(
        0f,
        360f,
        androidx.compose.animation.core.infiniteRepeatable(
            androidx.compose.animation.core.tween(900, easing = androidx.compose.animation.core.LinearEasing),
        ),
        label = "opening ring",
    )
    val ink = if (opaque) Color.White else Pc.Text
    Box(
        Modifier.fillMaxSize()
            .background(if (opaque) Pc.Surround else Color(0x66000000))
            .pointerInput(Unit) { awaitEachGesture { awaitFirstDown().consume() } },
        contentAlignment = Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Canvas(Modifier.size(44.dp)) {
                val ring = 4.dp.toPx()
                drawCircle(ink.copy(alpha = 0.25f), size.minDimension / 2f - ring / 2f, style = androidx.compose.ui.graphics.drawscope.Stroke(ring))
                drawArc(
                    ink,
                    angle - 90f,
                    100f,
                    useCenter = false,
                    style = androidx.compose.ui.graphics.drawscope.Stroke(ring, cap = androidx.compose.ui.graphics.StrokeCap.Round),
                )
            }
            Spacer(Modifier.height(16.dp))
            Text(tr("Opening…"), color = ink, fontSize = 17.sp)
        }
    }
}

/** The gallery: every artwork as a thumbnail; + makes a new canvas. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun GalleryScreen(vm: CanvasViewModel) {
    var newCanvas by remember { mutableStateOf(false) }
    // where each stack's cell is (window pixels), for its artworks to fly out of as it opens
    val stackCellAt = remember { mutableMapOf<String, androidx.compose.ui.geometry.Rect>() }
    var renaming by remember { mutableStateOf<Artwork?>(null) }
    // a stack renamed as an artwork is: its name tapped
    var renamingStack by remember { mutableStateOf<io.github.artcraftandroid.procraft.gallery.Stack?>(null) }
    // the app's name tapped: what it is and its version, over the gallery
    var about by remember { mutableStateOf(false) }
    // every opening: this is a modified, unofficial, AI-assisted build — until told not to show it
    val noticeContext = androidx.compose.ui.platform.LocalContext.current
    val noticePrefs = remember { noticeContext.getSharedPreferences("interface", android.content.Context.MODE_PRIVATE) }
    var notice by remember { mutableStateOf(!noticePrefs.getBoolean("hide_modified_notice", false)) }
    var noticeHide by remember { mutableStateOf(false) }
    if (notice) {
        AlertDialog(
            onDismissRequest = { notice = false },
            containerColor = Pc.Panel,
            titleContentColor = Pc.Text,
            textContentColor = Pc.Text,
            title = { Text(tr("About ProShop C")) },
            text = {
                Column {
                    Text(tr("ProShop C is a modified version based on the official ProCraft 0.0.9-beta release. It is not an official ProCraft release, and it was made with AI assistance."))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(noticeHide, onCheckedChange = { noticeHide = it })
                        Text(tr("Don't show again"))
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = {
                    if (noticeHide) noticePrefs.edit().putBoolean("hide_modified_notice", true).apply()
                    notice = false
                }) { Text(tr("OK")) }
            },
        )
    }
    var backupOpen by remember { mutableStateOf(false) }
    // ProShop gallery (mockup gallery-ps): left nav tab, search text, sort chip
    var navTab by remember { mutableIntStateOf(0) }
    var galleryQuery by remember { mutableStateOf("") }
    var sortMode by remember { mutableIntStateOf(1) }
    // Gallery Recovery's card: how far its pie has come while it shows, and whether it is done
    var recovery by remember { mutableStateOf<Float?>(null) }
    var recovered by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf<Artwork?>(null) }
    // the artwork (by folder) whose actions a swipe left is showing
    var swiped by remember { mutableStateOf<String?>(null) }
    // a drag in the gallery: the artwork dragged, and the cell it would be stacked onto (by folder);
    // where it can go, and the way back out of a stack lit while it rests there
    var dragging by remember { mutableStateOf<String?>(null) }
    var dropOnto by remember { mutableStateOf<String?>(null) }
    val dropPlaces = remember { DropPlaces() }
    var backLit by remember { mutableStateOf(false) }
    // Select: the artworks and stacks picked, by folder
    var selecting by remember { mutableStateOf(false) }
    val selected = remember { mutableStateListOf<String>() }
    var moreOpen by remember { mutableStateOf(false) }
    // Share's formats, open for these artworks
    var sharing by remember { mutableStateOf<GalleryShare?>(null) }
    // artworks waiting for their PDF's quality (several go into one, named as the share says)
    var pdfFor by remember { mutableStateOf<GalleryShare?>(null) }
    // a stack swiped to, asked about deleting
    var deletingStack by remember { mutableStateOf<io.github.artcraftandroid.procraft.gallery.Stack?>(null) }
    // what Select's Delete is asking about
    var deletingSelected by remember { mutableStateOf<io.github.artcraftandroid.procraft.gallery.Pick?>(null) }
    var previewing by remember { mutableStateOf<List<Artwork>?>(null) }
    // which of them Preview starts on
    var previewFrom by remember { mutableIntStateOf(0) }
    // an artwork two fingers are spreading open into Preview
    var opening by remember { mutableStateOf<PinchOpening?>(null) }
    val context = androidx.compose.ui.platform.LocalContext.current
    val scope = rememberCoroutineScope()
    // local auto-backup to the chosen folder, as the gallery opens (throttled)
    LaunchedEffect(Unit) {
        withContext(Dispatchers.IO) {
            io.github.artcraftandroid.procraft.cloud.QuickSettings.autoBackupIfDue(
                context, java.io.File(context.filesDir, "artworks"),
            )
        }
    }
    // what Select's actions act on now (the shared core's rules)
    fun picked() = vm.store.pick(vm.galleryEntries, selected, vm.openStack != null)

    // several shared as one PDF are named after the stack open, or the one stack picked alone
    fun shareName(p: io.github.artcraftandroid.procraft.gallery.Pick) =
        (p.entries.singleOrNull() as? io.github.artcraftandroid.procraft.gallery.Stack)?.name ?: galleryShareName(vm.openStack?.name)
    fun endSelecting() {
        selecting = false
        selected.clear()
        moreOpen = false
    }
    // several at once, as a model's material file and images come with it
    val importFile = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) vm.importFiles(uris)
    }
    val photo = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia()) { uri ->
        uri?.let(vm::newFromPicture)
    }
    if (vm.openStack != null && !selecting) BackHandler { vm.showStack(null) }
    // the band kept clear of the status bar and camera in the gallery's own colour
    ClearBandShows(Pc.GalleryBackground)
    BoxWithConstraints(
        Modifier.fillMaxSize().then(
            // ProShop's gallery sits on a deep-navy wash, lighter at the top, so it reads as
            // its own place and not the original flat grey; the original style keeps its flat fill
            if (Pc.proShop && !Pc.light) Modifier.background(
                androidx.compose.ui.graphics.Brush.verticalGradient(
                    listOf(Color(0xFF262E3A), Color(0xFF1A212C), Color(0xFF12171F)),
                ),
            ) else Modifier.background(Pc.GalleryBackground),
        ),
    ) {
        val (screenWidth, screenHeight) = maxWidth to maxHeight
        vm.windowPx = androidx.compose.ui.unit.IntSize(constraints.maxWidth, constraints.maxHeight)
        // out of focus while an artwork is being renamed
        val blur by androidx.compose.animation.core.animateDpAsState(
            if (renaming != null || renamingStack != null || about) RenameBlur else 0.dp,
            if (renaming != null || renamingStack != null || about) tween(300) else tween(150),
            label = "blur",
        )
        // the shared core's columns: by the way the screen is turned, or in a narrow window by its width
        val proShopGallery = Pc.proShop && !Pc.light
        val navWidth = if (proShopGallery) 84.dp else 0.dp
        val contentWidth = screenWidth - navWidth
        val columns = if (proShopGallery) (if (screenWidth > screenHeight) 3 else 2)
            else io.github.artcraftandroid.procraft.core.galleryColumns(screenWidth.value, screenWidth > screenHeight).toInt()
        val dropCell = if (proShopGallery) {
            val pitch = contentWidth / columns
            CellSize(pitch, pitch - 28.dp, pitch - 28.dp, pitch + 84.dp, 14.dp)
        } else cellSize(screenWidth, columns)
        // what the ProShop gallery shows: nav tab, then search, then the sort chip
        val displayedEntries = if (!proShopGallery) vm.galleryEntries else {
            var list = when {
                vm.openStack != null -> vm.galleryEntries
                navTab == 2 -> vm.galleryEntries.filterIsInstance<io.github.artcraftandroid.procraft.gallery.Stack>()
                else -> vm.galleryEntries
            }
            if (galleryQuery.isNotBlank()) list = list.filter { it.name.contains(galleryQuery.trim(), ignoreCase = true) }
            when (sortMode) {
                1 -> list.sortedByDescending { it.modified }
                2 -> list.sortedBy { it.name.lowercase() }
                else -> list
            }
        }
        // the title row laid out for the window (the shared core's rules): the buttons that fit,
        // the rest under More, and the title on one line, shrunk to fit beside them
        val titleText = vm.openStack?.name ?: tr("ProShop C")
        val titleStyle = androidx.compose.material3.LocalTextStyle.current.merge(androidx.compose.ui.text.TextStyle(fontSize = 36.sp, fontWeight = FontWeight.Bold))
        val titleMeasurer = androidx.compose.ui.text.rememberTextMeasurer()
        val titleSize = remember(titleText, titleStyle) { titleMeasurer.measure(titleText, titleStyle, softWrap = false, maxLines = 1).size }
        val headerDensity = LocalDensity.current
        val headerConfig = androidx.compose.ui.platform.LocalConfiguration.current
        val fit = io.github.artcraftandroid.procraft.core.galleryHeaderFit(
            // the ProShop layout's header lives beside the left nav; the original style's
            // title row also carries the theme button left of the capsule, so its title
            // room is measured without that button's width (a long stack name used to
            // run under it)
            if (proShopGallery) contentWidth.value else if (selecting) screenWidth.value else screenWidth.value - 57f,
            // in a stack the name follows the way back; selecting, it stands alone
            if (vm.openStack != null && !selecting) 60f else 32f,
            with(headerDensity) { titleSize.width.toDp().value },
            selecting,
            headerConfig.screenWidthDp > headerConfig.screenHeightDp,
            vm.openStack != null,
        )
        val titleHeight = with(headerDensity) { titleSize.height.toDp() }
        // a cutout over the title or the buttons (a camera's, on an upright phone): the title row and all
        // under it go down below it, the menus hanging from the row with it
        val cutouts = rememberCutouts(LocalClearance.current)
        val headerDrop = galleryHeaderDrop(
            cutouts,
            if (vm.openStack != null && !selecting) 60f else 32f,
            minOf(with(headerDensity) { titleSize.width.toDp().value } * fit.titleScale, fit.titleRoom),
            fit.capsuleLeft,
            fit.capsuleWidth,
        ).dp
        // the middle of More in the title row, for its list to hang from
        val moreCentre = (if (proShopGallery) navWidth else 0.dp) + fit.capsuleLeft.dp + fit.buttons.takeWhile { it.action != GalleryAction.MORE }.sumOf { it.width.toDouble() }.toFloat().dp +
            (fit.buttons.firstOrNull { it.action == GalleryAction.MORE }?.width ?: 0f).dp / 2
        Row(
            Modifier.fillMaxSize().then(if (blur > 0.dp) Modifier.blur(blur) else Modifier).then(
                galleryDrop(
                    dropPlaces, displayedEntries, dropCell, stacking = vm.openStack == null,
                    onBack = { vm.showStack(null) },
                    onOpen = vm::showStack,
                    onBackLit = { backLit = it },
                    onOver = { dropOnto = it },
                    onEnded = {
                        dragging = null
                        dropOnto = null
                    },
                    onMove = { entry, slot ->
                        // the slot counts in what is shown; moveInGallery counts in the whole gallery
                        val full = vm.galleryEntries
                        val target = displayedEntries.getOrNull(slot)
                        vm.moveInGallery(entry, if (target == null) full.size else full.indexOfFirst { it.dir.name == target.dir.name }.coerceAtLeast(0))
                    },
                    onTakeOut = vm::takeOutOfStack,
                    onStack = vm::dropOnto,
                    onFiles = vm::importFiles,
                ),
            ).padding(top = headerDrop),
        ) {
          if (proShopGallery) {
            ProShopGalleryNav(
                tab = navTab,
                onTab = { if (vm.openStack != null) vm.showStack(null); navTab = it; sortMode = if (it == 0) 1 else 0 },
                onBackup = { backupOpen = true },
                onSettings = {
                    runCatching { context.startActivity(android.content.Intent(context, io.github.artcraftandroid.procraft.SettingsActivity::class.java)) }
                },
                onTheme = { vm.changeProShopUi(!vm.proShopUi) },
                onAbout = { about = true },
            )
          }
          Column(Modifier.weight(1f).fillMaxHeight()) {
            if (selecting) {
                val pick = picked()
                SelectHeader(
                    title = vm.openStack?.name ?: "ProShop C",
                    fit = fit,
                    titleHeight = titleHeight,
                    count = pick.entries.size,
                    canStack = pick.canStack,
                    onStack = {
                        vm.stackPicked(picked().entries)
                        endSelecting()
                    },
                    onPreview = {
                        previewFrom = 0
                        previewing = picked().artworks
                    },
                    onShare = { picked().let { p -> sharing = GalleryShare(p.artworks, null, shareName(p)) } },
                    onDuplicate = {
                        vm.duplicateEntries(picked().entries)
                        endSelecting()
                    },
                    onDelete = { deletingSelected = picked() },
                    onMore = { moreOpen = !moreOpen },
                    onDone = ::endSelecting,
                )
            } else if (proShopGallery) {
                ProShopGalleryHeader(
                    tab = navTab,
                    stackName = vm.openStack?.name,
                    stackCount = vm.galleryEntries.size,
                    backLit = backLit,
                    onBack = { vm.showStack(null) },
                    onBackPlaced = { dropPlaces.back = it },
                    onImport = { importFile.launch(arrayOf("*/*")) },
                    onPhoto = { photo.launch(androidx.activity.result.PickVisualMediaRequest(androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly)) },
                    onNew = { newCanvas = !newCanvas },
                )
                ProShopGallerySearch(
                    query = galleryQuery, onQuery = { galleryQuery = it },
                    sortMode = sortMode, onSort = { sortMode = it },
                    onSelect = { selecting = true },
                )
            } else {
                GalleryHeader(
                    stack = vm.openStack?.name,
                    fit = fit,
                    titleHeight = titleHeight,
                    onMore = { moreOpen = !moreOpen },
                    backLit = backLit,
                    onBackPlaced = { dropPlaces.back = it },
                    onBack = { vm.showStack(null) },
                    onAbout = { about = true },
                    onSelect = { selecting = true },
                    onNew = { newCanvas = !newCanvas },
                    onImport = { importFile.launch(arrayOf("*/*")) },
                    onPhoto = { photo.launch(androidx.activity.result.PickVisualMediaRequest(androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly)) },
                    onTheme = { vm.changeProShopUi(!vm.proShopUi) },
                )
            }
            // local backup entry, under the title row where it is seen at once
            // (the ProShop gallery carries it in the left nav instead)
            if (!proShopGallery) Row(
                Modifier.padding(horizontal = 32.dp, vertical = 6.dp)
                    .then(
                        if (Pc.proShop && !Pc.light) Modifier.clip(RoundedCornerShape(14.dp))
                            .background(Pc.ProGlass).border(1.dp, Pc.ProEdge, RoundedCornerShape(14.dp))
                        else Modifier,
                    )
                    .clickable { backupOpen = true }
                    .padding(horizontal = if (Pc.proShop && !Pc.light) 14.dp else 0.dp, vertical = if (Pc.proShop && !Pc.light) 10.dp else 0.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    io.github.artcraftandroid.procraft.cloud.qtr("Local backup", "本地備份", "本地备份"),
                    color = if (Pc.proShop && !Pc.light) Color(0xFFD7E1EF) else Pc.GalleryText, fontSize = 15.sp,
                )
                if (Pc.proShop && !Pc.light) {
                    Spacer(Modifier.width(6.dp))
                    Icon(PcIcons.ChevronRight, contentDescription = null, tint = Pc.ProAccent, modifier = Modifier.size(16.dp))
                }
            }
            if (backupOpen) {
                LocalBackupDialog(
                    artworksDir = java.io.File(context.filesDir, "artworks"),
                    onRestored = { vm.refreshGallery() },
                    onDismiss = { backupOpen = false },
                )
            }
            // into a stack the gallery goes at once and the stack's artworks fly out of its cell to
            // their places; back out, they fly back into it as the gallery grows back into place
            // under them, fading in
            androidx.compose.animation.AnimatedContent(
                targetState = vm.openStack to displayedEntries,
                contentKey = { it.first?.dir?.path },
                transitionSpec = {
                    if (targetState.first != null && initialState.first == null) {
                        androidx.compose.animation.EnterTransition.None togetherWith androidx.compose.animation.fadeOut(snap())
                    } else {
                        // the stack's artworks fly over the gallery coming back
                        androidx.compose.animation.ContentTransform(
                            androidx.compose.animation.fadeIn(Motion.stackPop()) +
                                androidx.compose.animation.scaleIn(Motion.stackPop(), initialScale = Motion.STACK_POP_SCALE),
                            androidx.compose.animation.ExitTransition.KeepUntilTransitionsFinished,
                            targetContentZIndex = -1f,
                            sizeTransform = null,
                        )
                    }
                },
                label = "stack",
            ) { (stack, entries) ->
                // where the stack's cell was, for its artworks to fly out of (and back into)
                val stackFrom = remember(stack) { stack?.let { stackCellAt[it.dir.name] } }
                val leaving = transition.targetState == androidx.compose.animation.EnterExitState.PostExit
                if (entries.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(if (proShopGallery && galleryQuery.isNotBlank()) io.github.artcraftandroid.procraft.cloud.qtr("No artwork matches", "沒有符合的作品", "没有符合的作品") else tr("Tap + to start a new canvas"), color = Pc.GalleryText, fontSize = 17.sp)
                    }
                } else {
                    val cell = dropCell
                    androidx.compose.runtime.CompositionLocalProvider(LocalCell provides cell) {
                    // the whole screen under the header, so artworks flying in from a stack lower down
                    // aren't clipped by a grid of one short row
                    val grid = if (stack == null) vm.galleryGrid else androidx.compose.foundation.lazy.grid.rememberLazyGridState()
                    LazyVerticalGrid(
                        // the grid showing (not one going) is where drags land
                        modifier = Modifier.fillMaxSize().onGloballyPositioned {
                            if (stack?.dir == vm.openStack?.dir) {
                                dropPlaces.grid = grid
                                dropPlaces.gridAt = it.positionInRoot()
                                dropPlaces.gridHeight = it.size.height.toFloat()
                            }
                        },
                        state = grid,
                        columns = GridCells.Fixed(columns),
                        contentPadding = PaddingValues(bottom = 24.dp),
                        flingBehavior = rememberScrollFling(),
                        overscrollEffect = rememberScrollEdges(),
                    ) {
                        items(entries, key = { it.dir.name }) { entry ->
                            if (entry is io.github.artcraftandroid.procraft.gallery.Stack) {
                                val faint = androidx.compose.animation.core.animateFloatAsState(
                                    if (dragging == entry.dir.name) DRAGGED_ALPHA else 1f, Motion.artworkLift(), label = "dragged",
                                )
                                val view = LocalView.current
                                val density = androidx.compose.ui.platform.LocalDensity.current
                                // swiped open, it fades back and its actions grow in over it, as an artwork's
                                val open = androidx.compose.animation.core.animateFloatAsState(
                                    if (swiped == entry.dir.name) 1f else 0f, Motion.swipeActions(), label = "swipe",
                                ).value
                                // selecting, a tap picks it (or lets it go), as an artwork's
                                val stackChosen = entry.dir.name in selected
                                Box(Modifier.animateItem(fadeInSpec = null, fadeOutSpec = null)) {
                                    StackCell(
                                        entry, vm.galleryVersion, chosen = if (selecting) stackChosen else null, wash = dropOnto == entry.dir.name,
                                        modifier = Modifier.fillMaxWidth().graphicsLayer { alpha = faint.value * (1f - SWIPED_FADE * open.coerceIn(0f, 1f)) },
                                        onPlaced = { stackCellAt[entry.dir.name] = it },
                                        onSwipe = { dx, dy -> swipeOpens(dx, dy, selecting)?.let { opens -> swiped = if (opens) entry.dir.name else null } },
                                        onDrag = { touch ->
                                            // its top artwork's picture, lifted, held where the finger is on it
                                            val placed = stackCellAt[entry.dir.name]
                                            val top = entry.artworks.firstOrNull()
                                            if (!selecting && placed != null && top != null) {
                                                val box = with(density) {
                                                    androidx.compose.ui.geometry.Rect(
                                                        placed.center.x - cell.width.toPx() / 2f, placed.top + cell.top.toPx(),
                                                        placed.center.x + cell.width.toPx() / 2f, placed.top + cell.top.toPx() + cell.thumb.toPx(),
                                                    )
                                                }
                                                val picture = fitted(box, top)
                                                val held = (touch - picture.topLeft) * Motion.ARTWORK_LIFTED
                                                val w = (picture.width * Motion.ARTWORK_LIFTED).toInt()
                                                val h = (picture.height * Motion.ARTWORK_LIFTED).toInt()
                                                if (io.github.artcraftandroid.procraft.gallery.startStackDrag(view, entry, w, h, android.graphics.Point(held.x.toInt(), held.y.toInt()))) {
                                                    dragging = entry.dir.name
                                                }
                                            }
                                        },
                                        onRename = {
                                            // a tap puts away the actions showing; selecting, it picks the stack
                                            when {
                                                swiped != null -> swiped = null
                                                !selecting -> renamingStack = entry
                                                stackChosen -> selected.remove(entry.dir.name)
                                                else -> selected.add(entry.dir.name)
                                            }
                                        },
                                    ) {
                                        when {
                                            swiped != null -> swiped = null
                                            !selecting -> vm.showStack(entry)
                                            stackChosen -> selected.remove(entry.dir.name)
                                            else -> selected.add(entry.dir.name)
                                        }
                                    }
                                    if (open > 0f) {
                                        // a stack's act on every artwork in it
                                        SwipeActions(
                                            open,
                                            Modifier.align(Alignment.TopCenter).padding(top = cell.top + cell.thumb / 2 - SwipeActionsHeight / 2),
                                            onShare = { at -> sharing = GalleryShare(entry.artworks, at, entry.name) },
                                            onDuplicate = {
                                                swiped = null
                                                vm.duplicateStack(entry)
                                            },
                                            onDelete = {
                                                swiped = null
                                                deletingStack = entry
                                            },
                                        )
                                    }
                                }
                                return@items
                            }
                            val a = entry as Artwork
                            val chosen = a.dir.name in selected
                            val view = LocalView.current
                            // swiped open, it fades back and its actions grow in over it
                            val open = androidx.compose.animation.core.animateFloatAsState(
                                if (swiped == a.dir.name) 1f else 0f, Motion.swipeActions(), label = "swipe",
                            ).value
                            // held, its thumbnail shrinks, then lifts (to be dragged), and settles when let go
                            val lift = remember { androidx.compose.animation.core.Animatable(1f) }
                            val cellScope = rememberCoroutineScope()
                            // dragged, it stays behind faint
                            val faint = androidx.compose.animation.core.animateFloatAsState(
                                if (dragging == a.dir.name) DRAGGED_ALPHA else 1f, Motion.artworkLift(), label = "dragged",
                            )
                            // where the cell is in the window, for where the drag picture is held
                            val cellAt = remember { arrayOf(Offset.Zero) }
                            Box(Modifier.animateItem(fadeInSpec = null, fadeOutSpec = null).flyIn(stackFrom, Motion.stackPushMove()).flyOut(stackFrom, leaving, Motion.stackPop())) {
                                // across the whole column, so the thumbnail sits in its middle as a stack's does
                                Column(
                                    Modifier.fillMaxWidth().height(cell.height).then(
                                        // a PS-style file card: a grey-blue panel plate behind the
                                        // thumbnail and its name, drawn only, layout untouched
                                        if (Pc.proShop && !Pc.light) Modifier.drawBehind {
                                            val inset = 8.dp.toPx()
                                            val top = (cell.top - 6.dp).coerceAtLeast(4.dp).toPx()
                                            drawRoundRect(
                                                Color(0xFF222B38),
                                                topLeft = Offset(inset, top),
                                                size = androidx.compose.ui.geometry.Size(size.width - inset * 2, size.height - top - 8.dp.toPx()),
                                                cornerRadius = CornerRadius(16.dp.toPx()),
                                            )
                                            drawRoundRect(
                                                Color(0x2EFFFFFF),
                                                topLeft = Offset(inset, top),
                                                size = androidx.compose.ui.geometry.Size(size.width - inset * 2, size.height - top - 8.dp.toPx()),
                                                cornerRadius = CornerRadius(16.dp.toPx()),
                                                style = androidx.compose.ui.graphics.drawscope.Stroke(1.dp.toPx()),
                                            )
                                        } else Modifier,
                                    ).onGloballyPositioned { cellAt[0] = it.positionInWindow() }.graphicsLayer {
                                        alpha = (1f - SWIPED_FADE * open.coerceIn(0f, 1f)) * faint.value *
                                            (if (opening?.artwork?.dir?.name == a.dir.name) 0f else 1f)
                                    }.pointerInput(a, selecting, chosen) {
                                        // a tap opens it (or picks it), and on its name renames it; swiped left, its
                                        // actions show (right, they go); held and moved, it is dragged: within the
                                        // gallery to move it or stack it, or out to other apps; two fingers spread
                                        // on it open it in Preview
                                        awaitEachGesture {
                                            val down = awaitFirstDown()
                                            // a moment held before it shrinks, so a scroll starting on it leaves it be
                                            val press = cellScope.launch {
                                                kotlinx.coroutines.delay(Motion.ARTWORK_PRESS_DELAY_MS)
                                                lift.animateTo(Motion.ARTWORK_PRESSED, Motion.artworkPress())
                                            }
                                            try {
                                                var up: androidx.compose.ui.input.pointer.PointerInputChange? = null
                                                var moved: Offset? = null
                                                var pinched = false
                                                val held = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                                                    while (up == null && moved == null) {
                                                        val e = awaitPointerEvent()
                                                        if (e.changes.count { it.pressed } >= 2) {
                                                            pinched = true
                                                            break
                                                        }
                                                        val c = e.changes.firstOrNull { it.id == down.id } ?: break
                                                        val d = c.position - down.position
                                                        if (!c.pressed) up = c else if (d.getDistance() > viewConfiguration.touchSlop) moved = d
                                                    }
                                                    false
                                                } ?: true
                                                if (pinched) {
                                                    // the picture comes out of its place and follows the fingers, the
                                                    // gallery darkening behind it; let go, it opens or goes back
                                                    press.cancel()
                                                    val shown = vm.thumbAt[a.dir.name]
                                                    if (selecting || shown == null) return@awaitEachGesture
                                                    val o = PinchOpening(a, shown).also { opening = it }
                                                    var from: Float? = null
                                                    var middle: Offset? = null
                                                    while (true) {
                                                        val e = awaitPointerEvent()
                                                        val fingers = e.changes.filter { it.pressed }
                                                        if (fingers.size < 2) break
                                                        e.changes.forEach { it.consume() }
                                                        val apart = (fingers[0].position - fingers[1].position).getDistance()
                                                        val between = (fingers[0].position + fingers[1].position) / 2f
                                                        val start = from ?: apart.also { from = it }
                                                        val first = middle ?: between.also { middle = it }
                                                        o.scale = (apart / start.coerceAtLeast(1f)).coerceAtLeast(PINCH_LEAST)
                                                        o.moved = between - first
                                                    }
                                                    o.letGo = true
                                                    return@awaitEachGesture
                                                }
                                                val d = moved
                                                if (d != null) {
                                                    swipeOpens(d.x, d.y, selecting)?.let { opens -> swiped = if (opens) a.dir.name else null }
                                                    return@awaitEachGesture
                                                }
                                                if (!held) {
                                                    up?.let {
                                                        it.consume()
                                                        when {
                                                            // a tap puts away the actions showing
                                                            swiped != null -> swiped = null
                                                            !selecting && it.position.y > (cell.top + cell.thumb + 8.dp).toPx() -> renaming = a
                                                            !selecting -> vm.openArtwork(a)
                                                            chosen -> selected.remove(a.dir.name)
                                                            else -> selected.add(a.dir.name)
                                                        }
                                                    }
                                                    return@awaitEachGesture
                                                }
                                                if (selecting) return@awaitEachGesture
                                                view.performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
                                                cellScope.launch { lift.animateTo(Motion.ARTWORK_LIFTED, Motion.artworkLift()) }
                                                while (true) {
                                                    val c = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                                                    c.consume()
                                                    if (!c.pressed) break
                                                    if ((c.position - down.position).getDistance() > viewConfiguration.touchSlop) {
                                                        // the picture as big as the lifted thumbnail, held where the finger is on it
                                                        val shown = vm.thumbAt[a.dir.name]
                                                        val scale = Motion.ARTWORK_LIFTED / lift.value
                                                        val w = ((shown?.width ?: cell.width.toPx()) * scale).toInt()
                                                        val h = ((shown?.height ?: cell.thumb.toPx()) * scale).toInt()
                                                        val touch = cellAt[0] + c.position - (shown?.topLeft ?: cellAt[0])
                                                        val held = android.graphics.Point((touch.x * scale).toInt(), (touch.y * scale).toInt())
                                                        if (io.github.artcraftandroid.procraft.gallery.startArtworkDrag(view, a, vm.store.root, w, h, held)) dragging = a.dir.name
                                                        break
                                                    }
                                                }
                                            } finally {
                                                press.cancel()
                                                cellScope.launch { lift.animateTo(1f, Motion.artworkDrop()) }
                                            }
                                        }
                                    },
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Box(
                                        Modifier.padding(top = cell.top).size(cell.width, cell.thumb)
                                            // the box it is fitted in, for the cell it will be once its canvas is turned
                                            .onGloballyPositioned { if (vm.galleryZoom == null) vm.thumbBoxAt[a.dir.name] = it.boundsInWindow() }
                                            .graphicsLayer {
                                                scaleX = lift.value
                                                scaleY = lift.value
                                            },
                                        contentAlignment = Alignment.BottomCenter,
                                    ) {
                                        // where it is, for zooming into it, unless the gallery is zooming itself
                                        Thumbnail(a, vm.galleryVersion, if (selecting) chosen else null, wash = dropOnto == a.dir.name) {
                                            if (vm.galleryZoom == null) vm.thumbAt[a.dir.name] = it
                                        }
                                    }
                                    if (Pc.proShop && !Pc.light) {
                                        // the mockup's info column: name + …, size, date + backed-up
                                        Row(
                                            Modifier.fillMaxWidth().padding(start = 16.dp, end = 10.dp, top = 10.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Text(
                                                a.name, color = Color(0xFFE8EEF6), fontSize = 14.sp, lineHeight = 18.sp,
                                                fontWeight = FontWeight.SemiBold, maxLines = 1,
                                                overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f),
                                            )
                                            Text(
                                                "···", color = Pc.GallerySize, fontSize = 14.sp,
                                                modifier = Modifier.clickable { swiped = a.dir.name }.padding(horizontal = 6.dp),
                                            )
                                        }
                                        Text(
                                            "${a.width} × ${a.height}",
                                            color = Pc.GallerySize, fontSize = 11.sp, lineHeight = 14.sp,
                                            modifier = Modifier.fillMaxWidth().padding(start = 16.dp, top = 2.dp),
                                        )
                                        Row(
                                            Modifier.fillMaxWidth().padding(start = 16.dp, end = 14.dp, top = 2.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Text(galleryDateLabel(a.modified), color = Pc.GallerySize, fontSize = 11.sp, lineHeight = 14.sp, modifier = Modifier.weight(1f))
                                            if (io.github.artcraftandroid.procraft.cloud.QuickSettings.backupFolder != null) {
                                                Box(Modifier.size(7.dp).clip(CircleShape).background(Color(0xFF3ECF8E)))
                                                Spacer(Modifier.width(4.dp))
                                                Text(io.github.artcraftandroid.procraft.cloud.qtr("Backed up", "已備份", "已备份"), color = Pc.GallerySize, fontSize = 11.sp)
                                            }
                                        }
                                    } else {
                                        Text(
                                            a.name,
                                            color = if (selecting && chosen) Color.White else if (Pc.proShop && !Pc.light) Color(0xFFE8EEF6) else Pc.GalleryText,
                                            fontSize = 13.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.padding(top = 12.dp),
                                        )
                                        Text(tr("{0} × {1}px", a.width, a.height), color = Pc.GallerySize, fontSize = 10.sp)
                                    }
                                }
                                if (open > 0f) {
                                    SwipeActions(
                                        open,
                                        // centred on the thumbnail's frame
                                        Modifier.align(Alignment.TopCenter).padding(top = cell.top + cell.thumb / 2 - SwipeActionsHeight / 2),
                                        onShare = { at -> sharing = GalleryShare(listOf(a), at, a.name) },
                                        onDuplicate = {
                                            swiped = null
                                            vm.duplicateArtwork(a)
                                        },
                                        onDelete = {
                                            swiped = null
                                            deleting = a
                                        },
                                    )
                                }
                            }
                        }
                    }
                    }
                }
            }
          }
        }

        if (newCanvas) Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { newCanvas = false } })
        // its Clipboard row follows the system's clipboard while it is open
        LaunchedEffect(newCanvas) { vm.newCanvasListShown(newCanvas) }
        // hangs from the + button, 2 dp from the screen's edge, and grows out of its arrow
        val newLeft = maxWidth - 2.dp - NewCanvasWidth
        val newArrow = maxWidth - 49.dp - newLeft
        MenuPresence(newCanvas, androidx.compose.ui.graphics.TransformOrigin(newArrow / NewCanvasWidth, 0f)) { look ->
            NewCanvasPanel(
                // (no taller than the screen leaves it under its top, 4 above the foot: a phone on its side cut its foot off)
                Modifier.offset(x = newLeft, y = 56.5.dp + headerDrop).heightIn(max = (maxHeight - 56.5.dp - headerDrop - 4.dp).coerceAtLeast(120.dp)).then(look),
                arrowX = newArrow, presets = vm.canvasPresets,
                // Custom Canvas opens over the list, which is still there when it closes
                onCustom = { vm.openCustomCanvas() },
                onEdit = { vm.openCustomCanvas(it) },
                onDelete = vm::deletePreset,
                onPick = {
                    newCanvas = false
                    vm.newPresetArtwork(it)
                },
                kinds = vm.plugins.kinds(),
                onKind = { kind, w, h ->
                    newCanvas = false
                    vm.newArtwork(w, h, kind.key)
                },
                clipboard = vm.clipboardPicture,
                onClipboard = {
                    newCanvas = false
                    vm.newFromClipboard()
                },
            ) { w, h ->
                newCanvas = false
                vm.newArtwork(w, h)
            }
        }
        if (moreOpen) Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { moreOpen = false } })
        // under More, kept 4 from the screen's edge: what the title row has no room for
        val morePlace = popoverPlace(250.dp, moreCentre, maxWidth, minRight = 4.dp)
        // Share's formats under Select's Share, or under More when Share is in its list
        val shareCentre = if (fit.buttons.any { it.action == GalleryAction.SHARE }) selectShareCentre(maxWidth) else moreCentre
        MenuPresence(moreOpen && fit.more.isNotEmpty(), androidx.compose.ui.graphics.TransformOrigin(morePlace.arrowX / 250.dp, 0f)) { look ->
            val place = morePlace
            val pick = picked()
            val any = pick.entries.isNotEmpty()
            val rows = fit.more.map { action ->
                val label = when (action) {
                    GalleryAction.SELECT -> tr("Select")
                    GalleryAction.IMPORT -> tr("Import")
                    GalleryAction.PHOTO -> tr("Photo")
                    GalleryAction.STACK -> tr("Stack")
                    GalleryAction.PREVIEW -> tr("Preview")
                    GalleryAction.SHARE -> tr("Share")
                    GalleryAction.DUPLICATE -> tr("Duplicate")
                    GalleryAction.DELETE -> tr("Delete")
                    GalleryAction.MORE -> tr("More")
                }
                val enabled = when (action) {
                    GalleryAction.SELECT, GalleryAction.IMPORT, GalleryAction.PHOTO -> true
                    GalleryAction.STACK -> pick.canStack
                    else -> any
                }
                MoreRow(label, enabled) {
                    moreOpen = false
                    when (action) {
                        GalleryAction.SELECT -> selecting = true
                        GalleryAction.IMPORT -> importFile.launch(arrayOf("*/*"))
                        GalleryAction.PHOTO -> photo.launch(androidx.activity.result.PickVisualMediaRequest(androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia.ImageOnly))
                        GalleryAction.STACK -> {
                            vm.stackPicked(picked().entries)
                            endSelecting()
                        }
                        GalleryAction.PREVIEW -> {
                            previewFrom = 0
                            previewing = picked().artworks
                        }
                        GalleryAction.SHARE -> picked().let { p -> sharing = GalleryShare(p.artworks, null, shareName(p)) }
                        GalleryAction.DUPLICATE -> {
                            vm.duplicateEntries(picked().entries)
                            endSelecting()
                        }
                        GalleryAction.DELETE -> deletingSelected = picked()
                        GalleryAction.MORE -> {}
                    }
                }
            }
            MoreOptions(Modifier.offset(x = place.left, y = 60.dp + headerDrop).then(look), place.arrowX, rows)
        }
        // Share's formats: beside a swiped artwork's Share, or under Select's
        var shown by remember { mutableStateOf<GalleryShare?>(null) }
        sharing?.let { shown = it }
        if (sharing != null) Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { sharing = null } })
        shown?.let { share ->
            val density = LocalDensity.current.density
            val from = share.from?.let { r -> androidx.compose.ui.geometry.Rect(r.left / density, r.top / density, r.right / density, r.bottom / density) }
            val place = formatsPlace(from, maxWidth, maxHeight, shareCentre)
            MenuPresence(sharing != null, place.origin) { look ->
                // (under Select's Share, down with the title row; beside a swiped artwork, where it is)
                val down = if (from == null) headerDrop else 0.dp
                ImageFormats(Modifier.offset(x = place.left, y = place.top + down).heightIn(max = formatsMost(maxHeight, place.top + down)).then(look), place.side, place.arrowAt) { format ->
                    sharing = null
                    swiped = null
                    val animated = CanvasViewModel.Animated.entries.firstOrNull { it.title == format }
                    if (animated != null) {
                        share.artworks.firstOrNull()?.let { vm.openForAnimatedExport(it, animated) }
                        if (selecting) endSelecting()
                    } else if (format == "PDF") {
                        pdfFor = share
                    } else {
                        // with the export card; a failure is told, a cancel shares nothing
                        vm.viewModelScope.launch {
                            vm.shareFromGallery(share.artworks, format)?.let { (files, mime) -> offerToShare(vm, context, files, mime) }
                        }
                    }
                }
            }
        }
        PdfQualityAlert(pdfFor != null, onCancel = { pdfFor = null }) { quality ->
            val share = pdfFor ?: return@PdfQualityAlert
            pdfFor = null
            vm.viewModelScope.launch {
                vm.shareFromGallery(share.artworks, "PDF", quality.jpeg, share.group)?.let { (files, mime) -> offerToShare(vm, context, files, mime) }
            }
        }
        opening?.let { o ->
            PinchOpeningOverlay(o, vm.galleryVersion) { opened ->
                if (opened) {
                    val all = vm.artworks
                    previewFrom = all.indexOfFirst { it.dir.name == o.artwork.dir.name }.coerceAtLeast(0)
                    previewing = all
                }
                opening = null
            }
        }
        previewing?.let { list -> ArtworkPreview(list, vm.galleryVersion, previewFrom, playing = vm.inFront) { previewing = null } }
        // a sheet sliding up over the gallery, and back down
        androidx.compose.animation.AnimatedVisibility(
            vm.customCanvasOpen,
            enter = androidx.compose.animation.slideInVertically(Motion.studioIn()) { it },
            exit = androidx.compose.animation.slideOutVertically(Motion.studioOut()) { it },
        ) { CustomCanvasScreen(vm) { newCanvas = false } }
        // only a slow artwork (a big one) shows it is being opened; a quick one just zooms in
        var slowOpening by remember { mutableStateOf(false) }
        LaunchedEffect(vm.opening) {
            slowOpening = false
            if (vm.opening) {
                delay(SLOW_OPENING_MS)
                slowOpening = true
            }
        }
        if (vm.opening && slowOpening) OpeningOverlay(opaque = false)
        vm.message?.let { text ->
            LaunchedEffect(text) {
                delay(3000)
                vm.message = null
            }
        }
        FadingValue(renaming, Motion.renameFade()) { a, shown ->
            RenameArtwork(a, vm.galleryVersion, vm.thumbAt[a.dir.name], closing = renaming == null, shown = shown) { name ->
                if (name != a.name) vm.renameArtwork(a, name)
                renaming = null
            }
        }
        // a stack: its top artwork shown, under the stack's name
        FadingValue(renamingStack, Motion.renameFade()) { st, shown ->
            val top = st.artworks.firstOrNull()
            if (top == null) {
                renamingStack = null
                return@FadingValue
            }
            RenameArtwork(top.copy(name = st.name), vm.galleryVersion, vm.thumbAt[top.dir.name], closing = renamingStack == null, shown = shown) { name ->
                if (name != st.name) vm.renameStack(st, name)
                renamingStack = null
            }
        }
        FadingValue(vm.message, Motion.message()) { text, shown ->
            Text(
                text,
                color = Pc.Text,
                modifier = Modifier.align(Alignment.BottomCenter).graphicsLayer { alpha = shown }.padding(32.dp).clip(RoundedCornerShape(10.dp))
                    .background(Pc.Panel).padding(horizontal = 18.dp, vertical = 12.dp),
            )
        }
        androidx.compose.animation.AnimatedVisibility(
            about,
            enter = androidx.compose.animation.fadeIn(tween(300)),
            exit = androidx.compose.animation.fadeOut(tween(150)),
        ) {
            AboutApp(
                onRecover = {
                    if (recovery == null) {
                        scope.launch {
                            // the card shows long enough to be read, however quick the search
                            recovery = 0f
                            val pie = launch { androidx.compose.animation.core.animate(0f, 0.95f, animationSpec = tween(RECOVERY_SEARCH_MS)) { v, _ -> recovery = v } }
                            vm.recoverLostArtworks()
                            pie.join()
                            recovered = true
                            kotlinx.coroutines.delay(RECOVERY_DONE_MS)
                            recovery = null
                            recovered = false
                            about = false
                        }
                    }
                },
                onShareLog = { shareLog(context, vm.viewModelScope) { vm.message = LOG_NOT_READY } },
            ) { about = false }
        }
        RecoveryProgress(recovery, recovered)
    }

    // deleting what Select picked (a stack with its artworks), or one swiped to
    Alert(
        deletingSelected,
        title = { p -> p.deleteTitle },
        message = { p -> p.deleteMessage },
        action = tr("Delete"),
        icon = PcIcons.Trash,
        onCancel = { deletingSelected = null },
        onAction = { p ->
            vm.deleteEntries(p.entries)
            deletingSelected = null
            endSelecting()
        },
    )
    Alert(
        deletingStack,
        title = { st -> tr("Delete “{0}”?", st.name) },
        message = { st -> tr("Its {0} artworks go with it. This can't be undone.", st.artworks.size) },
        action = tr("Delete"),
        icon = PcIcons.Trash,
        onCancel = { deletingStack = null },
        onAction = { st ->
            vm.deleteStack(st)
            deletingStack = null
        },
    )
    Alert(
        deleting,
        title = { a -> tr("Delete “{0}”?", a.name) },
        message = { tr("This can't be undone.") },
        action = tr("Delete"),
        icon = PcIcons.Trash,
        onCancel = { deleting = null },
        onAction = { a ->
            vm.deleteArtwork(a)
            deleting = null
        },
    )
    // an artwork whose opening closed the app last time: opened again only when asked to (it can
    // be shared, duplicated or deleted from the gallery meanwhile); its log (that run's, kept for
    // it) shared from here, with no canvas to open for Help's
    Alert(
        vm.openingEndedApp,
        title = { io.github.artcraftandroid.procraft.core.openingEndedAppTitle() },
        // how that run ended, where Android kept it: short of memory, a crash (the log asked for), or
        // not known (the log asked for too)
        message = { o -> io.github.artcraftandroid.procraft.core.openingEndedAppSaidAfter(o.end) },
        action = tr("Open Anyway"),
        destructive = false,
        extra = tr("Share Log"),
        onExtra = { shareLog(context, vm.viewModelScope) { vm.message = LOG_NOT_READY } },
        onCancel = { vm.openingEndedApp = null },
        onAction = { o ->
            vm.openingEndedApp = null
            vm.openArtwork(o.artwork, anyway = true, then = o.then)
        },
    )
}


/** A gallery date as the mockup writes it: today/yesterday with the time, else month and day. */
private fun galleryDateLabel(modified: Long): String {
    val qtr: (String, String, String) -> String = { en, hant, hans -> io.github.artcraftandroid.procraft.cloud.qtr(en, hant, hans) }
    val cal = java.util.Calendar.getInstance()
    val day = java.util.Calendar.getInstance().apply { timeInMillis = modified }
    fun sameDay(a: java.util.Calendar, b: java.util.Calendar) =
        a.get(java.util.Calendar.YEAR) == b.get(java.util.Calendar.YEAR) &&
            a.get(java.util.Calendar.DAY_OF_YEAR) == b.get(java.util.Calendar.DAY_OF_YEAR)
    val time = java.text.SimpleDateFormat("HH:mm", java.util.Locale.getDefault()).format(java.util.Date(modified))
    val yesterday = (cal.clone() as java.util.Calendar).apply { add(java.util.Calendar.DAY_OF_YEAR, -1) }
    return when {
        sameDay(cal, day) -> qtr("Today $time", "今天 $time", "今天 $time")
        sameDay(yesterday, day) -> qtr("Yesterday $time", "昨天 $time", "昨天 $time")
        else -> java.text.SimpleDateFormat(qtr("MMM d", "M月d日", "M月d日"), java.util.Locale.getDefault()).format(java.util.Date(modified))
    }
}

@Composable
private fun rememberVersionName(): String {
    val context = androidx.compose.ui.platform.LocalContext.current
    return remember {
        io.github.artcraftandroid.procraft.shownVersion(runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull())
    }
}

/**
 * The ProShop gallery's left nav (mockup gallery-ps): the gradient C over ProShop, then
 * Recent / All artwork / Stacks filtering the grid, Local backup and Settings; the version
 * at the foot. The original style has none of this.
 */
@Composable
private fun ProShopGalleryNav(tab: Int, onTab: (Int) -> Unit, onBackup: () -> Unit, onSettings: () -> Unit, onTheme: () -> Unit, onAbout: () -> Unit) {
    val qtr: (String, String, String) -> String = { en, hant, hans -> io.github.artcraftandroid.procraft.cloud.qtr(en, hant, hans) }
    Column(
        Modifier.width(84.dp).fillMaxHeight().padding(start = 8.dp, top = 10.dp, bottom = 10.dp)
            .clip(RoundedCornerShape(20.dp)).background(Pc.ProGlass).border(1.dp, Pc.ProEdge, RoundedCornerShape(20.dp))
            .padding(vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            "C",
            style = androidx.compose.ui.text.TextStyle(
                brush = androidx.compose.ui.graphics.Brush.linearGradient(
                    listOf(Color(0xFFF0A868), Color(0xFFE87FA1), Color(0xFF9A7BD8), Color(0xFF5B8DEF)),
                ),
                fontSize = 34.sp, fontWeight = FontWeight.ExtraBold,
            ),
            modifier = Modifier.clickable { onAbout() },
        )
        Text("ProShop", color = Color(0xFFE8EEF6), fontSize = 12.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(18.dp))
        val items = listOf(
            Triple(PcIcons.Clock, qtr("Recent", "最近", "最近"), 0),
            Triple(PcIcons.MenuGrid, qtr("All artwork", "全部作品", "全部作品"), 1),
            Triple(PcIcons.CardStack, qtr("Stacks", "堆疊", "堆叠"), 2),
        )
        for ((icon, label, index) in items) {
            val selected = tab == index
            Column(
                Modifier.fillMaxWidth().padding(horizontal = 6.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (selected) Color(0xFF2E4A73) else Color.Transparent)
                    .border(1.dp, if (selected) Color(0xFF4A74B8) else Color.Transparent, RoundedCornerShape(14.dp))
                    .clickable { onTab(index) }.padding(vertical = 9.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Icon(icon, contentDescription = label, tint = if (selected) Color.White else Color(0xFFB9C6D8), modifier = Modifier.size(22.dp))
                Text(label, color = if (selected) Color.White else Color(0xFFB9C6D8), fontSize = 11.sp, maxLines = 1)
            }
            Spacer(Modifier.height(8.dp))
        }
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 6.dp).clip(RoundedCornerShape(14.dp))
                .clickable { onBackup() }.padding(vertical = 9.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Icon(PcIcons.TabImport, contentDescription = null, tint = Color(0xFFB9C6D8), modifier = Modifier.size(22.dp))
            Text(qtr("Local backup", "本地備份", "本地备份"), color = Color(0xFFB9C6D8), fontSize = 11.sp, maxLines = 1)
        }
        Spacer(Modifier.height(8.dp))
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 6.dp).clip(RoundedCornerShape(14.dp))
                .clickable { onSettings() }.padding(vertical = 9.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Icon(PcIcons.TabPrefs, contentDescription = null, tint = Color(0xFFB9C6D8), modifier = Modifier.size(22.dp))
            Text(qtr("Settings", "設定", "设置"), color = Color(0xFFB9C6D8), fontSize = 11.sp, maxLines = 1)
        }
        Spacer(Modifier.height(8.dp))
        // the interface theme (ProShop / Original Procreate) switched here beside Settings,
        // one tap, instead of a trip into the canvas preferences
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 6.dp).clip(RoundedCornerShape(14.dp))
                .clickable { onTheme() }.padding(vertical = 9.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Icon(PcIcons.Theme, contentDescription = null, tint = Color(0xFFB9C6D8), modifier = Modifier.size(22.dp))
            Text(qtr("Theme", "主題", "主题"), color = Color(0xFFB9C6D8), fontSize = 11.sp, maxLines = 1)
        }
        Spacer(Modifier.weight(1f))
        Text(
            (rememberVersionName()).replace("+", "\n+"),
            color = Pc.GallerySize, fontSize = 9.sp, lineHeight = 12.sp,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
        )
    }
}

/** The ProShop gallery's head: the tab's title and subtitle, Import / Photo / new on the right. */
@Composable
private fun ProShopGalleryHeader(
    tab: Int,
    stackName: String? = null,
    stackCount: Int = 0,
    backLit: Boolean = false,
    onBack: () -> Unit = {},
    onBackPlaced: (androidx.compose.ui.geometry.Rect) -> Unit = {},
    onImport: () -> Unit, onPhoto: () -> Unit, onNew: () -> Unit,
) {
    val qtr: (String, String, String) -> String = { en, hant, hans -> io.github.artcraftandroid.procraft.cloud.qtr(en, hant, hans) }
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 14.dp, top = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (stackName != null) {
            // inside a stack the same ProShop head, with the way back where the title
            // starts; the name takes the room left and ellipsises, never running under
            // the buttons on the right
            val density = LocalDensity.current
            Box(
                Modifier.size(40.dp).clip(CircleShape)
                    .background(if (backLit) Pc.ProAccentFill else Pc.ProGlass)
                    .border(1.dp, Pc.ProEdge, CircleShape)
                    .onGloballyPositioned {
                        val b = it.boundsInRoot()
                        onBackPlaced(androidx.compose.ui.geometry.Rect(b.left - with(density) { 16.dp.toPx() }, b.top - with(density) { 12.dp.toPx() }, b.right + with(density) { 8.dp.toPx() }, b.bottom + with(density) { 12.dp.toPx() }))
                    }
                    .clickable { onBack() },
                contentAlignment = Alignment.Center,
            ) {
                Icon(PcIcons.ChevronLeft, contentDescription = tr("Back"), tint = Color.White, modifier = Modifier.size(24.dp))
            }
            Spacer(Modifier.width(10.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(
                stackName ?: when (tab) {
                    1 -> qtr("All artwork", "全部作品", "全部作品")
                    2 -> qtr("Stacks", "堆疊", "堆叠")
                    else -> qtr("Recent files", "最近檔案", "最近文件")
                },
                color = Color.White, fontSize = 24.sp, fontWeight = FontWeight.Bold, maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                if (stackName != null) qtr("Stack · $stackCount artwork", "堆疊 · $stackCount 件作品", "堆叠 · $stackCount 件作品")
                else when (tab) {
                    1 -> qtr("Everything in the gallery", "作品庫裏的全部", "作品库里的全部")
                    2 -> qtr("Artwork kept together", "放在一起的作品", "放在一起的作品")
                    else -> qtr("Pick up where you left off", "繼續上次的作品", "继续上次的作品")
                },
                color = Pc.GallerySize, fontSize = 12.sp, maxLines = 1,
            )
        }
        for ((label, action) in listOf(qtr("Import", "匯入", "导入") to onImport, qtr("Photo", "照片", "照片") to onPhoto)) {
            Box(
                Modifier.clip(CircleShape).background(Pc.ProGlass).border(1.dp, Pc.ProEdge, CircleShape)
                    .clickable { action() }.padding(horizontal = 14.dp, vertical = 9.dp),
            ) { Text(label, color = Color(0xFFD7E1EF), fontSize = 14.sp) }
            Spacer(Modifier.width(8.dp))
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Box(
                Modifier.size(40.dp).clip(CircleShape).background(Pc.ProAccentFill).clickable { onNew() },
                contentAlignment = Alignment.Center,
            ) { Icon(PcIcons.Add, contentDescription = tr("New canvas"), tint = Color.White, modifier = Modifier.requiredSize(34.dp)) }
            Text(qtr("New", "新建", "新建"), color = Pc.GallerySize, fontSize = 10.sp)
        }
    }
}

/** Search over artwork names, the sort chips, and Select, as the mockup lays them out. */
@Composable
private fun ProShopGallerySearch(query: String, onQuery: (String) -> Unit, sortMode: Int, onSort: (Int) -> Unit, onSelect: () -> Unit) {
    val qtr: (String, String, String) -> String = { en, hant, hans -> io.github.artcraftandroid.procraft.cloud.qtr(en, hant, hans) }
    Column(Modifier.padding(start = 16.dp, end = 14.dp, top = 12.dp)) {
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(Pc.ProGlass)
                .border(1.dp, Pc.ProEdge, RoundedCornerShape(14.dp)).padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(PcIcons.SwipeFind, contentDescription = null, tint = Pc.GallerySize, modifier = Modifier.size(18.dp))
            androidx.compose.foundation.text.BasicTextField(
                value = query, onValueChange = onQuery, singleLine = true,
                textStyle = androidx.compose.ui.text.TextStyle(color = Color.White, fontSize = 14.sp),
                cursorBrush = androidx.compose.ui.graphics.SolidColor(Pc.ProAccent),
                modifier = Modifier.weight(1f).padding(horizontal = 8.dp, vertical = 11.dp),
                decorationBox = { inner ->
                    if (query.isEmpty()) Text(qtr("Search artwork", "搜尋作品", "搜索作品"), color = Pc.GallerySize, fontSize = 14.sp)
                    inner()
                },
            )
            if (query.isNotEmpty()) {
                Icon(PcIcons.Cross, contentDescription = tr("Clear"), tint = Pc.GallerySize,
                    modifier = Modifier.size(16.dp).clickable { onQuery("") })
            }
        }
        Row(Modifier.padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            val chips = listOf(
                qtr("All", "全部", "全部") to 0,
                qtr("Recently opened", "最近開啟", "最近打开") to 1,
                qtr("By name", "依名稱", "按名称") to 2,
            )
            for ((label, mode) in chips) {
                val selected = sortMode == mode
                Box(
                    Modifier.clip(CircleShape)
                        .background(if (selected) Color(0xFF2E4A73) else Pc.ProGlass)
                        .border(1.dp, if (selected) Color(0xFF4A74B8) else Pc.ProEdge, CircleShape)
                        .clickable { onSort(mode) }.padding(horizontal = 13.dp, vertical = 7.dp),
                ) { Text(label, color = if (selected) Color.White else Color(0xFFD7E1EF), fontSize = 13.sp, maxLines = 1) }
                Spacer(Modifier.width(8.dp))
            }
            Spacer(Modifier.weight(1f))
            Box(
                Modifier.clip(CircleShape).background(Pc.ProGlass).border(1.dp, Pc.ProEdge, CircleShape)
                    .clickable { onSelect() }.padding(horizontal = 13.dp, vertical = 7.dp),
            ) { Text(tr("Select"), color = Color(0xFFD7E1EF), fontSize = 13.sp) }
        }
    }
}

/**
 * The title row: the app's name (in a stack, the way back and its name), the capsule of Select,
 * Import and Photo and the new-canvas button, laid out by [fit]: in a narrow window some or all of
 * the buttons go under More ([onMore]) and the title shrinks to fit ([titleHeight] its height at
 * its own size), never wrapping.
 */
@Composable
private fun GalleryHeader(
    stack: String?,
    fit: io.github.artcraftandroid.procraft.core.GalleryHeaderFit,
    titleHeight: Dp,
    onMore: () -> Unit,
    backLit: Boolean,
    onBackPlaced: (androidx.compose.ui.geometry.Rect) -> Unit,
    onBack: () -> Unit,
    onAbout: () -> Unit,
    onSelect: () -> Unit,
    onNew: () -> Unit,
    onImport: () -> Unit,
    onPhoto: () -> Unit,
    onTheme: () -> Unit,
) {
    Box(Modifier.fillMaxWidth().height(55.dp)) {
        // into a stack the title changes at once; back out, the stack's name fades out as the
        // gallery's fades in
        androidx.compose.animation.AnimatedContent(
            stack,
            transitionSpec = {
                if (targetState == null) {
                    androidx.compose.animation.ContentTransform(
                        androidx.compose.animation.fadeIn(Motion.titleIn()),
                        androidx.compose.animation.fadeOut(Motion.titleOut()),
                        sizeTransform = null,
                    )
                } else {
                    androidx.compose.animation.ContentTransform(
                        androidx.compose.animation.EnterTransition.None,
                        androidx.compose.animation.ExitTransition.None,
                        sizeTransform = null,
                    )
                }
            },
            label = "title",
        ) { name ->
            if (name != null) {
                // in a stack: back to the gallery (blue while touched, or while an artwork dragged
                // rests on it to go back), and the stack's name
                val touch = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
                val density = LocalDensity.current
                val ink = if (heldOf(touch) || backLit) Pc.Accent else Pc.GalleryTitle
                Row(
                    Modifier.padding(start = 20.dp, top = 12.dp).height(41.dp).onGloballyPositioned {
                        // a drag takes the way back as the title row's whole height there, from the edge
                        val b = it.boundsInRoot()
                        val pad = with(density) { 12.dp.toPx() to 20.dp.toPx() }
                        onBackPlaced(androidx.compose.ui.geometry.Rect(b.left - pad.second, b.top - pad.first, b.right, b.top - pad.first + with(density) { 55.dp.toPx() }))
                    }
                        .clickable(touch, indication = null, onClick = onBack),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(Modifier.width(40.dp), contentAlignment = Alignment.Center) {
                        Icon(PcIcons.ChevronLeft, contentDescription = tr("Back"), tint = ink, modifier = Modifier.size(28.dp))
                    }
                    GalleryTitle(name, ink, fit, Modifier)
                }
            } else {
                // as wide as there is room beside the capsule, the name on one line in it
                Box(Modifier.padding(start = 32.dp, top = 11.dp).size(fit.titleRoom.dp, titleHeight), contentAlignment = Alignment.CenterStart) {
                    if (Pc.proShop) {
                        // the wordmark itself, Pro white / Shop blue / C in the brush gradient,
                        // where the original style has a plain name
                        ProShopWordmark(
                            fontSize = 36.sp * fit.titleScale,
                            modifier = Modifier.clickable(remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null, onClick = onAbout),
                        )
                    } else {
                        GalleryTitle(
                            "ProShop C",
                            Pc.GalleryTitle,
                            fit,
                            Modifier.clickable(remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, indication = null, onClick = onAbout),
                        )
                    }
                }
            }
        }
        Row(Modifier.align(Alignment.TopEnd).padding(top = 10.dp, end = 20.dp), verticalAlignment = Alignment.CenterVertically) {
            // the interface theme switched here too, so the original style can switch back
            // from the gallery without opening an artwork's preferences
            Box(
                Modifier.padding(end = 12.dp).size(45.dp).clip(CircleShape)
                    .background(if (Pc.proShop && !Pc.light) Pc.ProGlass else Pc.Capsule)
                    .border(1.dp, if (Pc.proShop && !Pc.light) Pc.ProEdge else Pc.CapsuleEdge, CircleShape)
                    .clickable(onClick = onTheme),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    PcIcons.Theme,
                    contentDescription = io.github.artcraftandroid.procraft.cloud.qtr("Theme", "主題", "主题"),
                    tint = if (Pc.proShop && !Pc.light) Color(0xFFD7E1EF) else Pc.GalleryText,
                    modifier = Modifier.size(24.dp),
                )
            }
            Row(
                Modifier.height(45.dp).clip(CircleShape)
                    .background(if (Pc.proShop && !Pc.light) Pc.ProGlass else Pc.Capsule)
                    .border(1.dp, if (Pc.proShop && !Pc.light) Pc.ProEdge else Pc.CapsuleEdge, CircleShape),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                for (b in fit.buttons) {
                    val action: () -> Unit = when (b.action) {
                        GalleryAction.IMPORT -> onImport
                        GalleryAction.PHOTO -> onPhoto
                        GalleryAction.MORE -> onMore
                        else -> onSelect
                    }
                    Box(Modifier.width(b.width.dp).height(45.dp).clickable(onClick = action), contentAlignment = Alignment.Center) {
                        CapsuleLabel(b, fit, if (Pc.proShop && !Pc.light) Color(0xFFD7E1EF) else Pc.GalleryText)
                    }
                }
            }
            Box(Modifier.padding(start = 12.dp).size(44.dp, 45.dp).clickable(onClick = onNew), contentAlignment = Alignment.Center) {
                Box(
                    Modifier.size(42.dp).clip(CircleShape)
                        .background(if (Pc.proShop && !Pc.light) Pc.ProAccentFill else Pc.Capsule)
                        .border(1.dp, if (Pc.proShop && !Pc.light) Pc.ProEdge else Pc.CapsuleEdge, CircleShape),
                )
                Icon(PcIcons.Add, contentDescription = tr("New canvas"), tint = if (Pc.proShop && !Pc.light) Color.White else Pc.GalleryText, modifier = Modifier.requiredSize(40.dp))
            }
        }
    }
}

/** The title's name ([text]), on one line at its size shrunk as [fit] says, cut short if even then too long. */
@Composable
private fun GalleryTitle(text: String, ink: Color, fit: io.github.artcraftandroid.procraft.core.GalleryHeaderFit, modifier: Modifier) {
    Text(
        text,
        color = ink,
        fontSize = 36.sp * fit.titleScale,
        fontWeight = FontWeight.Bold,
        maxLines = 1,
        softWrap = false,
        overflow = TextOverflow.Ellipsis,
        modifier = Modifier.widthIn(max = fit.titleRoom.dp).then(modifier),
    )
}

/** A capsule button's face: its name, or, More alone in the capsule, its glyph. */
@Composable
private fun CapsuleLabel(b: io.github.artcraftandroid.procraft.core.GalleryButton, fit: io.github.artcraftandroid.procraft.core.GalleryHeaderFit, ink: Color) {
    if (b.action == GalleryAction.MORE && fit.buttons.size == 1) {
        Icon(PcIcons.More, contentDescription = b.label, tint = ink, modifier = Modifier.size(24.dp))
    } else {
        Text(b.label, color = ink, fontSize = 16.sp)
    }
}

/**
 * Select's title row: upright, Share, Delete and More; on a wide screen Stack, Preview, Share,
 * Duplicate and Delete side by side (in a stack no Stack); in a narrow window More alone, as [fit]
 * lays it out. Each is dimmed until it can act on the [count] picked artworks and stacks (Stack on
 * two or more, [canStack]; More always opens, its rows greyed). Then the blue round button that
 * ends selecting.
 */
@Composable
private fun SelectHeader(
    title: String,
    fit: io.github.artcraftandroid.procraft.core.GalleryHeaderFit,
    titleHeight: Dp,
    count: Int,
    canStack: Boolean,
    onStack: () -> Unit,
    onPreview: () -> Unit,
    onShare: () -> Unit,
    onDuplicate: () -> Unit,
    onDelete: () -> Unit,
    onMore: () -> Unit,
    onDone: () -> Unit,
) {
    val any = count > 0
    Box(Modifier.fillMaxWidth().height(55.dp)) {
        Box(Modifier.padding(start = 32.dp, top = 11.dp).size(fit.titleRoom.dp, titleHeight), contentAlignment = Alignment.CenterStart) {
            GalleryTitle(title, Pc.GalleryTitle, fit, Modifier)
        }
        Row(Modifier.align(Alignment.TopEnd).padding(top = 10.dp, end = 20.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.height(45.dp).clip(CircleShape)
                    .background(if (Pc.proShop && !Pc.light) Pc.ProGlass else Pc.Capsule)
                    .border(1.dp, if (Pc.proShop && !Pc.light) Pc.ProEdge else Pc.CapsuleEdge, CircleShape),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                for (b in fit.buttons) {
                    val (enabled, action) = when (b.action) {
                        GalleryAction.STACK -> canStack to onStack
                        GalleryAction.PREVIEW -> any to onPreview
                        GalleryAction.SHARE -> any to onShare
                        GalleryAction.DUPLICATE -> any to onDuplicate
                        GalleryAction.DELETE -> any to onDelete
                        else -> true to onMore
                    }
                    Box(Modifier.width(b.width.dp).height(45.dp).clickable(enabled = enabled, onClick = action), contentAlignment = Alignment.Center) {
                        CapsuleLabel(b, fit, if (enabled) Pc.GalleryTitle else Pc.GallerySize)
                    }
                }
            }
            Box(Modifier.padding(start = 13.dp).size(44.dp, 45.dp).clip(CircleShape).background(Pc.tinted(Color(0xFF0190FF))).clickable(onClick = onDone), contentAlignment = Alignment.Center) {
                Icon(PcIcons.DoneTick, contentDescription = tr("Done"), tint = Color.White, modifier = Modifier.requiredSize(40.dp))
            }
        }
    }
}

private val RenameBlur = 20.dp

/** Where a renamed artwork rises to: fitted in a 281 x 280 frame 20 from the top, the field 20 under it. */
private val RenameFrameWidth = 281.dp
private val RenameFrameHeight = 280.dp
private val RenameTop = 20.dp
private val RenameArtMargin = 12.dp
private val RenameFieldGap = 20.dp
private val RenameFieldWidth = 262.dp
private val RenameFieldHeight = 38.dp
private val RenameFieldFill = Color(0x14FFFFFF)

/**
 * Renaming an artwork: it rises from its cell ([from], window pixels) to the top middle, enlarged,
 * with its name in a field under it and the keyboard up. Done, or tapped away, it calls [onDone]
 * with the name and fades away ([closing], [shown]).
 */
@Composable
private fun RenameArtwork(a: Artwork, version: Int, from: androidx.compose.ui.geometry.Rect?, closing: Boolean, shown: Float, onDone: (String) -> Unit) {
    // the last one decoded shows while it loads again (an artwork opened or closed, saved meanwhile),
    // so a canvas of another colour never flashes white
    val image by produceState(ThumbnailsShown.get(a.thumbnail.path), a.dir.path, a.modified, version) {
        val decoded = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(a.thumbnail.path)?.asImageBitmap() }
        if (decoded != null) ThumbnailsShown.put(a.thumbnail.path, decoded)
        value = decoded ?: value
    }
    var text by remember(a) { mutableStateOf(androidx.compose.ui.text.input.TextFieldValue(a.name, androidx.compose.ui.text.TextRange(0, a.name.length))) }
    val rise = remember(a) { androidx.compose.animation.core.Animatable(if (from == null) 1f else 0f) }
    LaunchedEffect(a) { rise.animateTo(1f, Motion.renameRise()) }
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(a) { focus.requestFocus() }
    var done by remember(a) { mutableStateOf(false) }
    // losing the focus it had (not the lack of it before it is first given) ends the renaming
    var focused by remember(a) { mutableStateOf(false) }
    fun finish() {
        if (done) return
        done = true
        onDone(text.text.trim().ifEmpty { a.name })
    }
    BackHandler(enabled = !closing) { finish() }
    val ratio = a.ratio
    BoxWithConstraints(
        Modifier.fillMaxSize().graphicsLayer { alpha = if (closing) shown else 1f }
            .pointerInput(a) { detectTapGestures { finish() } },
    ) {
        val density = LocalDensity.current
        var origin by remember { mutableStateOf(Offset.Zero) }
        // the art fitted in its frame, centred across the screen
        val (fw, fh) = (RenameFrameWidth - RenameArtMargin * 2) to (RenameFrameHeight - RenameArtMargin * 2)
        val (aw, ah) = if (ratio > fw / fh) fw to fw / ratio else fh * ratio to fh
        val to = with(density) {
            val left = (maxWidth - aw).toPx() / 2f
            val top = (RenameTop + (RenameFrameHeight - ah) / 2).toPx()
            androidx.compose.ui.geometry.Rect(left, top, left + aw.toPx(), top + ah.toPx())
        }
        val start = from?.translate(-origin) ?: to
        Canvas(Modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInWindow() }) {
            val at = androidx.compose.ui.geometry.lerp(start, to, rise.value)
            val corner = 8.dp.toPx()
            val outline = androidx.compose.ui.graphics.Path().apply {
                addRoundRect(androidx.compose.ui.geometry.RoundRect(at, androidx.compose.ui.geometry.CornerRadius(corner)))
            }
            drawPath(outline, Color.White)
            image?.let { img ->
                clipPath(outline) {
                    drawImage(
                        img,
                        dstOffset = IntOffset(at.left.toInt(), at.top.toInt()),
                        dstSize = IntSize(at.width.toInt().coerceAtLeast(1), at.height.toInt().coerceAtLeast(1)),
                        filterQuality = thumbnailFilter(img, at.width, density.density),
                    )
                }
            }
        }
        androidx.compose.foundation.text.BasicTextField(
            value = text,
            onValueChange = { text = it },
            singleLine = true,
            textStyle = androidx.compose.material3.LocalTextStyle.current.copy(color = Pc.Text, fontSize = 17.sp, textAlign = androidx.compose.ui.text.style.TextAlign.Center),
            cursorBrush = androidx.compose.ui.graphics.SolidColor(Pc.Accent),
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(imeAction = androidx.compose.ui.text.input.ImeAction.Done),
            keyboardActions = androidx.compose.foundation.text.KeyboardActions(onDone = { finish() }),
            modifier = Modifier.align(Alignment.TopCenter).padding(top = RenameTop + RenameFrameHeight + RenameFieldGap)
                .size(RenameFieldWidth, RenameFieldHeight).graphicsLayer { alpha = rise.value }
                .clip(RoundedCornerShape(10.dp)).background(RenameFieldFill).focusRequester(focus)
                .onFocusChanged {
                    if (it.isFocused) focused = true else if (focused) finish()
                },
            decorationBox = { field -> Box(Modifier.fillMaxSize().padding(horizontal = 12.dp), contentAlignment = Alignment.Center) { field() } },
        )
    }
}

/** How far a swiped artwork fades back under its actions. */
private const val SWIPED_FADE = 0.64f

/** How faint an artwork's cell stays while it is dragged. */
private const val DRAGGED_ALPHA = 0.3f

/** The blue over an artwork (or stack) a dragged artwork would be stacked with. */
private val DropWash = Color(0x800064DC)

/** How long a dragged artwork rests on a stack (or a stack's way back) before it opens (the gallery): the shared core's. */
private val SPRING_MS = io.github.artcraftandroid.procraft.core.gallerySpringMs()

/** Where the gallery's own drags land: the grid showing (its state, and its place and height in the root), and a stack's way back. */
private class DropPlaces {
    var grid: androidx.compose.foundation.lazy.grid.LazyGridState? = null
    var gridAt = Offset.Zero
    var gridHeight = 0f
    var back: androidx.compose.ui.geometry.Rect? = null
}

/** How near the grid's top or bottom a drag scrolls it, and how far each frame. */
private val DragScrollEdge = 60.dp
private val DragScrollStep = 12.dp

/** Artwork [a]'s picture as it sits in its thumbnail's [box]: fitted, standing on the box's bottom. */
private fun fitted(box: androidx.compose.ui.geometry.Rect, a: Artwork): androidx.compose.ui.geometry.Rect = fittedIn(box, a.ratio)

/** A picture [ratio] wide to its height as it sits in a thumbnail's [box]: fitted, standing on the box's bottom. */
fun fittedIn(box: androidx.compose.ui.geometry.Rect, ratio: Float): androidx.compose.ui.geometry.Rect {
    val w = if (ratio <= box.width / box.height) box.height * ratio else box.width
    val h = w / ratio
    return androidx.compose.ui.geometry.Rect(box.center.x - w / 2f, box.bottom - h, box.center.x + w / 2f, box.bottom)
}

/** Where a drag over the gallery's grid is: the cell it would be stacked onto, or else the slot it would go in. */
private data class DropAt(val onto: String?, val slot: Int)

/**
 * Where point [p] (the grid's pixels) is over [entries] laid out in [grid]: over another's picture
 * (the thumbnail as it sits in its box, or a stack's box) it is that one, when [stacking]; anywhere
 * else the slot between cells it is nearest, before a cell's middle or after it.
 */
private fun dropAt(grid: androidx.compose.foundation.lazy.grid.LazyGridState, entries: List<GalleryEntry>, dragged: String, p: Offset, top: Float, box: androidx.compose.ui.geometry.Size, stacking: Boolean): DropAt? {
    val items = grid.layoutInfo.visibleItemsInfo
    for (info in items) {
        val x = info.offset.x.toFloat()
        val y = info.offset.y.toFloat()
        if (p.x < x || p.x >= x + info.size.width || p.y < y || p.y >= y + info.size.height) continue
        val e = entries.getOrNull(info.index) ?: return null
        val left = x + (info.size.width - box.width) / 2f
        val inBox = androidx.compose.ui.geometry.Rect(left, y + top, left + box.width, y + top + box.height)
        val picture = if (e is Artwork) fitted(inBox, e) else inBox
        if (stacking && e.dir.name != dragged && picture.contains(p)) return DropAt(e.dir.name, info.index)
        return DropAt(null, if (p.x < x + info.size.width / 2f) info.index else info.index + 1)
    }
    // past the last cell: last
    val last = items.lastOrNull() ?: return null
    return if (last.index == entries.size - 1 && (p.y >= last.offset.y + last.size.height || (p.y >= last.offset.y && p.x >= last.offset.x + last.size.width))) DropAt(null, entries.size) else null
}

/**
 * The gallery taking its own drags: let go over another artwork's picture (or a stack's), the
 * dragged artwork is stacked with it ([onOver] names it meanwhile), anywhere else on the grid it
 * goes where it is let go. Near the grid's top or bottom the grid scrolls. An artwork resting on a
 * stack opens it ([onOpen]) and, in a stack, on the way back ([onBackLit] meanwhile) opens the
 * gallery ([onBack]), the drag going on, so it can be put in a stack where it is let go, or taken
 * out of one; let go on the way back at once, it is taken out to the gallery's front ([onTakeOut]).
 */
@Composable
private fun galleryDrop(
    places: DropPlaces,
    entries: List<GalleryEntry>,
    cell: CellSize,
    stacking: Boolean,
    onBack: () -> Unit,
    onOpen: (io.github.artcraftandroid.procraft.gallery.Stack) -> Unit,
    onBackLit: (Boolean) -> Unit,
    onOver: (String?) -> Unit,
    onEnded: () -> Unit,
    onMove: (GalleryEntry, Int) -> Unit,
    onTakeOut: (GalleryEntry) -> Unit,
    onStack: (Artwork, GalleryEntry) -> Unit,
    onFiles: (List<android.net.Uri>) -> Unit,
): Modifier {
    val now = androidx.compose.runtime.rememberUpdatedState(entries)
    val inGallery = androidx.compose.runtime.rememberUpdatedState(stacking)
    val back = androidx.compose.runtime.rememberUpdatedState(onBack)
    val open = androidx.compose.runtime.rememberUpdatedState(onOpen)
    val backLit = androidx.compose.runtime.rememberUpdatedState(onBackLit)
    val over = androidx.compose.runtime.rememberUpdatedState(onOver)
    val ended = androidx.compose.runtime.rememberUpdatedState(onEnded)
    val move = androidx.compose.runtime.rememberUpdatedState(onMove)
    val takeOut = androidx.compose.runtime.rememberUpdatedState(onTakeOut)
    val stack = androidx.compose.runtime.rememberUpdatedState(onStack)
    // files dragged in from another app are imported, as Import's
    val files = androidx.compose.runtime.rememberUpdatedState(onFiles)
    val activity = androidx.compose.ui.platform.LocalContext.current.activity()
    val density = androidx.compose.ui.platform.LocalDensity.current
    val sizes = androidx.compose.runtime.rememberUpdatedState(
        with(density) { Triple(39.dp.toPx(), androidx.compose.ui.geometry.Size(cell.width.toPx(), cell.thumb.toPx()), DragScrollEdge.toPx()) },
    )
    val scope = rememberCoroutineScope()
    // -1 scrolling up, 1 down
    var edge by remember { mutableIntStateOf(0) }
    LaunchedEffect(edge) {
        val step = with(density) { DragScrollStep.toPx() }
        while (edge != 0) {
            places.grid?.scrollBy(edge * step)
            androidx.compose.runtime.withFrameNanos { }
        }
    }
    val target = remember {
        object : androidx.compose.ui.draganddrop.DragAndDropTarget {
            var at: DropAt? = null
            var spring: kotlinx.coroutines.Job? = null

            // what it rests on: "" the way back, else a stack (by folder)
            var springOn: String? = null

            // over the way back out of the stack open
            var onBackNow = false

            fun stopSpring() {
                spring?.cancel()
                spring = null
                springOn = null
                backLit.value(false)
            }

            /** After a moment resting on [on] (the same each time it moves), [then]. */
            fun springOn(on: String, then: () -> Unit) {
                if (springOn == on) return
                stopSpring()
                springOn = on
                backLit.value(on.isEmpty())
                spring = scope.launch {
                    kotlinx.coroutines.delay(SPRING_MS)
                    stopSpring()
                    then()
                }
            }

            fun dragged(e: androidx.compose.ui.draganddrop.DragAndDropEvent) = (e.toAndroidDragEvent().localState as? io.github.artcraftandroid.procraft.gallery.GalleryDrag)?.entry

            fun track(e: androidx.compose.ui.draganddrop.DragAndDropEvent) {
                val d = e.toAndroidDragEvent()
                val entry = dragged(e) ?: return
                val r = Offset(d.x, d.y)
                onBackNow = !inGallery.value && places.back?.contains(r) == true
                if (onBackNow) {
                    at = null
                    edge = 0
                    over.value(null)
                    springOn("") { back.value() }
                    return
                }
                val p = r - places.gridAt
                val (top, box, near) = sizes.value
                edge = when {
                    p.y < near -> -1
                    p.y > places.gridHeight - near -> 1
                    else -> 0
                }
                at = places.grid?.let { dropAt(it, now.value, entry.dir.name, p, top, box, inGallery.value && entry is Artwork) }
                over.value(at?.onto)
                val stack = at?.onto?.let { name -> now.value.firstOrNull { it.dir.name == name } } as? io.github.artcraftandroid.procraft.gallery.Stack
                if (stack != null) springOn(stack.dir.name) { open.value(stack) } else stopSpring()
            }

            override fun onEntered(event: androidx.compose.ui.draganddrop.DragAndDropEvent) = track(event)

            override fun onMoved(event: androidx.compose.ui.draganddrop.DragAndDropEvent) = track(event)

            override fun onExited(event: androidx.compose.ui.draganddrop.DragAndDropEvent) {
                at = null
                onBackNow = false
                edge = 0
                stopSpring()
                over.value(null)
            }

            override fun onDrop(event: androidx.compose.ui.draganddrop.DragAndDropEvent): Boolean {
                val e = dragged(event) ?: run {
                    val uris = event.droppedFiles(activity)
                    if (uris.isNotEmpty()) files.value(uris)
                    return uris.isNotEmpty()
                }
                // let go on the way back before it opened the gallery: out to the gallery's front
                if (onBackNow && !inGallery.value) {
                    takeOut.value(e)
                    return true
                }
                val drop = at ?: return true
                val list = now.value
                val onto = drop.onto?.let { name -> list.firstOrNull { it.dir.name == name } }
                if (onto != null && e is Artwork) {
                    stack.value(e, onto)
                } else {
                    // from a stack it comes in at the slot; from here, the slot counted without it
                    val from = list.indexOfFirst { it.dir.name == e.dir.name }
                    val to = if (from >= 0 && drop.slot > from) drop.slot - 1 else drop.slot
                    if (from < 0 || to != from) move.value(e, to)
                }
                return true
            }

            override fun onEnded(event: androidx.compose.ui.draganddrop.DragAndDropEvent) {
                at = null
                onBackNow = false
                edge = 0
                stopSpring()
                ended.value()
            }
        }
    }
    return Modifier.dragAndDropTarget(
        shouldStartDragAndDrop = { it.toAndroidDragEvent().localState is io.github.artcraftandroid.procraft.gallery.GalleryDrag || it.fromElsewhere() },
        target = target,
    )
}
private val SwipePillWidth = 94.dp
private val SwipePillHeight = 56.dp
// in the ProShop theme the actions stand in a column over the card (the row of
// three pills is wider than a card and spills past the screen's edge)
private val SwipeMenuWidth = 150.dp
private val SwipeMenuRowHeight = 46.dp
private val SwipeMenuGap = 6.dp
private val SwipeActionsHeight get() = if (Pc.proShop) SwipeMenuRowHeight * 3 + SwipeMenuGap * 2 else SwipePillHeight
private val SwipePillFill get() = if (Pc.light) Color(0xFFF5F5F5) else if (Pc.proShop) Color(0xDB1B2432) else Color(0xDB1C1C1C)
private val SwipePillInk get() = if (Pc.light) Color(0xFF575757) else if (Pc.proShop) Color(0xFF9FAFC4) else Color(0xFFA9A9A9)
private val SwipeDeleteFill = Color(0xFFFE604D)

/**
 * An artwork's actions, Share, Duplicate and Delete, over it: they grow in as it is
 * swiped open ([open], 0..1, springing), and shrink back as it closes. The original
 * style lays the three pills in a row from the right; the ProShop theme stands them
 * in a column over the card, no wider than the card itself.
 */
@Composable
private fun SwipeActions(open: Float, modifier: Modifier, onShare: (androidx.compose.ui.geometry.Rect) -> Unit, onDuplicate: () -> Unit, onDelete: () -> Unit) {
    var shareAt by remember { mutableStateOf(androidx.compose.ui.geometry.Rect.Zero) }
    val actions = listOf(Triple("Share", false, { onShare(shareAt) }), Triple("Duplicate", false, onDuplicate), Triple("Delete", true, onDelete))
    @Composable
    fun pill(label: String, delete: Boolean, action: () -> Unit, size: Modifier) {
        Box(
            size
                .then(if (label == "Share") Modifier.onGloballyPositioned { shareAt = it.boundsInWindow() } else Modifier)
                .clip(RoundedCornerShape(12.dp))
                .background(if (delete) SwipeDeleteFill else SwipePillFill).clickable(onClick = action),
            contentAlignment = Alignment.Center,
        ) {
            Text(tr(label), color = if (delete) Color.White else SwipePillInk, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
        }
    }
    if (Pc.proShop) {
        Column(
            modifier.requiredWidth(SwipeMenuWidth).height(SwipeActionsHeight).graphicsLayer {
                val k = 0.2f + 0.8f * open
                scaleX = k
                scaleY = k
                alpha = open.coerceIn(0f, 1f)
                transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0.5f, 0.5f)
            },
            verticalArrangement = Arrangement.spacedBy(SwipeMenuGap),
        ) {
            for ((label, delete, action) in actions) pill(label, delete, action, Modifier.fillMaxWidth().height(SwipeMenuRowHeight))
        }
    } else {
        Row(
            modifier.requiredWidth(SwipePillWidth * 3 + 6.dp).height(SwipePillHeight).graphicsLayer {
                val k = 0.2f + 0.8f * open
                scaleX = k
                scaleY = k
                alpha = open.coerceIn(0f, 1f)
                transformOrigin = androidx.compose.ui.graphics.TransformOrigin(1f, 0.5f)
            },
            horizontalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            for ((label, delete, action) in actions) pill(label, delete, action, Modifier.size(SwipePillWidth, SwipePillHeight))
        }
    }
}

/**
 * Artworks to share, the swiped Share button's place (window pixels; none from Select), and what
 * several of them shared as one PDF are named.
 */
private class GalleryShare(val artworks: List<Artwork>, val from: androidx.compose.ui.geometry.Rect?, val group: String)

private val FormatsWidth = 260.dp
private val FormatsTitleHeight = 55.dp
private val FormatsRow = 40.dp
private val FormatsHeight = FormatsTitleHeight + FormatsRow * CanvasViewModel.SHARE_FORMATS.size + (CanvasViewModel.SHARE_FORMATS.size - 1).dp + 10.dp

/** Where Share's formats go: their top left, the arrow's side and place, and where they grow from. */
private class FormatsPlace(val left: Dp, val top: Dp, val side: ArrowSide, val arrowAt: Dp, val origin: androidx.compose.ui.graphics.TransformOrigin)

/** Select's Share button's centre: left of Delete and More, in the capsule 77 from the right. */
private fun selectShareCentre(screenWidth: Dp): Dp = screenWidth - 20.dp - 44.dp - 13.dp - 61.dp - 70.dp - 65.dp / 2

/**
 * Beside a swiped artwork's Share ([from], dp), pointing at it, on its right where they fit and
 * else on its left, kept 2 inside the screen; with no button, under Select's Share, centred on it
 * and 15 below it, kept 4 inside.
 */
private fun formatsPlace(from: androidx.compose.ui.geometry.Rect?, screenWidth: Dp, screenHeight: Dp, selectShare: Dp): FormatsPlace {
    if (from == null) {
        val left = (selectShare - FormatsWidth / 2).coerceIn(4.dp, (screenWidth - 4.dp - FormatsWidth).coerceAtLeast(4.dp))
        return FormatsPlace(left, 69.dp, ArrowSide.NONE, 0.dp, androidx.compose.ui.graphics.TransformOrigin((selectShare - left) / FormatsWidth, 0f))
    }
    val gap = 2.dp
    val centreY = from.center.y.dp
    val top = (centreY - FormatsHeight / 2).coerceIn(2.dp, (screenHeight - 2.dp - FormatsHeight).coerceAtLeast(2.dp))
    // (on a screen shorter than they are, as tall as it leaves them: see [formatsMost])
    val tall = minOf(FormatsHeight, formatsMost(screenHeight, top))
    val arrowAt = (centreY - top).coerceIn(Pc.PopoverCorner + Pc.ArrowHeight, (tall - Pc.PopoverCorner - Pc.ArrowHeight).coerceAtLeast(Pc.PopoverCorner + Pc.ArrowHeight))
    val total = FormatsWidth + Pc.ArrowHeight
    val y = arrowAt / tall
    // on the side of the pill with more room (right of a pill left of the middle), the other if
    // that side is too narrow
    val roomRight = screenWidth - 2.dp - from.right.dp - gap
    val roomLeft = from.left.dp - gap - 2.dp
    val right = if (roomRight >= roomLeft) roomRight >= total || roomLeft < total else roomLeft < total && roomRight >= total
    return if (right) {
        FormatsPlace(from.right.dp + gap, top, ArrowSide.LEFT, arrowAt, androidx.compose.ui.graphics.TransformOrigin(0f, y))
    } else {
        FormatsPlace((from.left.dp - gap - total).coerceAtLeast(2.dp), top, ArrowSide.RIGHT, arrowAt, androidx.compose.ui.graphics.TransformOrigin(1f, y))
    }
}

/** Share's formats, the animated ones last: a tap on one shares in it. Held shorter than they are ([modifier]), they scroll. */
@Composable
private fun ImageFormats(modifier: Modifier, side: ArrowSide, arrowAt: Dp, onPick: (String) -> Unit) {
    Popover(FormatsWidth, arrowAt, modifier, fill = Pc.GalleryPopover, side = side) {
        Box(Modifier.height(FormatsTitleHeight).padding(start = 22.dp), contentAlignment = Alignment.CenterStart) {
            Text(tr("Image Format"), color = Pc.PanelTitle, fontSize = 24.sp, fontWeight = FontWeight.Bold)
        }
        Column(
            Modifier.weight(1f, fill = false).padding(start = 10.dp, end = 10.dp, bottom = 10.dp).clip(RoundedCornerShape(18.dp)).background(Pc.ActionsGroup)
                .kineticVerticalScroll(rememberScrollState()),
        ) {
            for ((i, format) in CanvasViewModel.SHARE_FORMATS.withIndex()) {
                if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(Pc.ActionsSeparator))
                Box(Modifier.fillMaxWidth().height(FormatsRow).clickable { onPick(format) }.padding(start = 16.dp), contentAlignment = Alignment.CenterStart) {
                    Text(format, color = Pc.PanelTitle, fontSize = 17.sp)
                }
            }
        }
    }
}

/** A row of More's list: its name, whether it can act now (else greyed), and what it does. */
private class MoreRow(val label: String, val enabled: Boolean, val onClick: () -> Unit)

/**
 * More's list, of what the title row has no room for: selecting, Preview, Stack (two or more;
 * none in a stack) and Duplicate, and in a narrow window Share and Delete too; else Import and
 * Photo, and in a narrow window Select too.
 */
@Composable
private fun MoreOptions(modifier: Modifier, arrowX: Dp, rows: List<MoreRow>) {
    Popover(250.dp, arrowX, modifier, fill = Pc.GalleryPopover) {
        Text(tr("More Options"), color = Pc.PanelTitle, fontSize = 24.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 24.dp, top = 14.dp, bottom = 12.dp))
        Column(Modifier.padding(start = 10.dp, end = 10.dp, bottom = 12.dp).clip(RoundedCornerShape(18.dp)).background(Pc.ActionsGroup)) {
            for ((i, row) in rows.withIndex()) {
                if (i > 0) Box(Modifier.fillMaxWidth().height(1.dp).background(Pc.ActionsSeparator))
                Box(Modifier.fillMaxWidth().height(44.dp).clickable(enabled = row.enabled, onClick = row.onClick).padding(start = 16.dp), contentAlignment = Alignment.CenterStart) {
                    Text(row.label, color = if (row.enabled) Pc.PanelTitle else Pc.ActionsDisabled, fontSize = 17.sp)
                }
            }
        }
    }
}

/**
 * A stack: its newest artwork on two more cards, the name, and how many it holds; a tap opens it.
 * While selecting ([chosen] not null) its top card has an artwork's mark, filled when picked.
 */
@Composable
private fun StackCell(
    s: io.github.artcraftandroid.procraft.gallery.Stack,
    version: Int,
    chosen: Boolean?,
    wash: Boolean,
    modifier: Modifier,
    onPlaced: (androidx.compose.ui.geometry.Rect) -> Unit,
    onSwipe: (Float, Float) -> Unit,
    onDrag: (Offset) -> Unit,
    onRename: () -> Unit,
    onOpen: () -> Unit,
) {
    val top = s.artworks.firstOrNull() ?: return
    val cell = LocalCell.current
    val view = LocalView.current
    // where the cell is in the window, for where the drag picture is held
    val cellAt = remember { arrayOf(Offset.Zero) }
    Column(
        modifier.height(cell.height).then(
            if (Pc.proShop && !Pc.light) Modifier.drawBehind {
                val inset = 8.dp.toPx()
                val top = (cell.top - 6.dp).coerceAtLeast(4.dp).toPx()
                drawRoundRect(
                    Color(0xFF222B38),
                    topLeft = Offset(inset, top),
                    size = androidx.compose.ui.geometry.Size(size.width - inset * 2, size.height - top - 8.dp.toPx()),
                    cornerRadius = CornerRadius(16.dp.toPx()),
                )
                drawRoundRect(
                    Color(0x2EFFFFFF),
                    topLeft = Offset(inset, top),
                    size = androidx.compose.ui.geometry.Size(size.width - inset * 2, size.height - top - 8.dp.toPx()),
                    cornerRadius = CornerRadius(16.dp.toPx()),
                    style = androidx.compose.ui.graphics.drawscope.Stroke(1.dp.toPx()),
                )
            } else Modifier,
        ).onGloballyPositioned {
            onPlaced(it.boundsInWindow())
            cellAt[0] = it.positionInWindow()
        }.pointerInput(s, chosen) {
            // a tap opens it (on its name, renames it); moved across, it is swiped ([onSwipe], how
            // far across and down); held and moved, it is dragged ([onDrag], with the finger's
            // place in the window)
            awaitEachGesture {
                val down = awaitFirstDown()
                var up: androidx.compose.ui.input.pointer.PointerInputChange? = null
                var moved: Offset? = null
                val held = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                    while (up == null && moved == null) {
                        val c = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                        val d = c.position - down.position
                        if (!c.pressed) up = c else if (d.getDistance() > viewConfiguration.touchSlop) moved = d
                    }
                    false
                } ?: true
                moved?.let { d ->
                    onSwipe(d.x, d.y)
                    return@awaitEachGesture
                }
                if (!held) {
                    up?.let {
                        it.consume()
                        if (it.position.y > (cell.top + cell.thumb + 8.dp).toPx()) onRename() else onOpen()
                    }
                    return@awaitEachGesture
                }
                view.performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
                while (true) {
                    val c = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                    c.consume()
                    if (!c.pressed) break
                    if ((c.position - down.position).getDistance() > viewConfiguration.touchSlop) {
                        onDrag(cellAt[0] + c.position)
                        break
                    }
                }
            }
        },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.padding(top = cell.top).size(cell.width, cell.thumb), contentAlignment = Alignment.BottomCenter) {
            // the top artwork drawn again on two cards under it, a little turned (none for one)
            if (s.artworks.size > 1) {
                for (turn in listOf(5f, -4f)) {
                    Box(Modifier.graphicsLayer { rotationZ = turn }, contentAlignment = Alignment.BottomCenter) { Thumbnail(top, version) }
                }
            }
            Thumbnail(top, version, chosen, wash = wash)
        }
        if (Pc.proShop && !Pc.light) {
            Text(s.name, color = if (chosen == true) Color.White else Color(0xFFE8EEF6), fontSize = 14.sp, lineHeight = 18.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 10.dp, top = 10.dp))
            Text(tr("{0} artworks", s.artworks.size), color = Pc.GallerySize, fontSize = 11.sp, lineHeight = 14.sp, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, top = 2.dp))
            Text(galleryDateLabel(s.modified), color = Pc.GallerySize, fontSize = 11.sp, lineHeight = 14.sp, modifier = Modifier.fillMaxWidth().padding(start = 16.dp, top = 2.dp))
        } else {
            Text(s.name, color = if (chosen == true) Color.White else Pc.GalleryText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, modifier = Modifier.padding(top = 12.dp))
            Text(tr("{0} artworks", s.artworks.size), color = Pc.GallerySize, fontSize = 10.sp)
        }
    }
}

/**
 * An artwork two fingers are spreading open: its thumbnail where it showed (window pixels), how far
 * the fingers have spread it and moved, and whether they have let go.
 */
private class PinchOpening(val artwork: Artwork, val from: androidx.compose.ui.geometry.Rect) {
    var scale by mutableFloatStateOf(1f)
    var moved by mutableStateOf(Offset.Zero)
    var letGo by mutableStateOf(false)
}

/** Pinched in, an artwork being spread open shrinks no further than this. */
private const val PINCH_LEAST = 0.6f

/**
 * An artwork spread open by two fingers ([o]): its picture follows them out of its thumbnail's
 * place, the gallery darkening behind it as it nears the whole screen; let go, it settles fitted
 * over black and [done] is told true (Preview takes over), or, spread too little, back into its
 * place and [done] is told false.
 */
@Composable
private fun PinchOpeningOverlay(o: PinchOpening, version: Int, done: (Boolean) -> Unit) {
    val image by produceState<ImageBitmap?>(null, o.artwork.dir.path, version) {
        value = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(o.artwork.thumbnail.path)?.asImageBitmap() }
    }
    // after the fingers let go: from where they left it (0) to where it settles (1)
    val settle = remember { androidx.compose.animation.core.Animatable(0f) }
    var held by remember { mutableStateOf<androidx.compose.ui.geometry.Rect?>(null) }
    var opens by remember { mutableStateOf(false) }
    val density = LocalDensity.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val screen = with(density) { androidx.compose.ui.geometry.Size(maxWidth.toPx(), maxHeight.toPx()) }
        val from = o.from
        // fitted to the screen, as Preview shows it
        val fit = minOf(screen.width / from.width, screen.height / from.height)
        val full = androidx.compose.ui.geometry.Rect(
            Offset((screen.width - from.width * fit) / 2f, (screen.height - from.height * fit) / 2f),
            androidx.compose.ui.geometry.Size(from.width * fit, from.height * fit),
        )
        // following the fingers: grown about the thumbnail's middle and moved with them
        val following = androidx.compose.ui.geometry.Rect(
            from.center + o.moved - Offset(from.width * o.scale / 2f, from.height * o.scale / 2f),
            androidx.compose.ui.geometry.Size(from.width * o.scale, from.height * o.scale),
        )
        LaunchedEffect(o.letGo) {
            if (!o.letGo) return@LaunchedEffect
            held = following
            opens = o.scale >= Motion.ARTWORK_PINCH_OPEN
            settle.animateTo(1f, Motion.pinchSettle())
            done(opens)
        }
        val rect = held?.let { start -> androidx.compose.ui.geometry.lerp(start, if (opens) full else from, settle.value) } ?: following
        // how near the whole screen it is: the gallery darkens as far
        val near = ((rect.width - from.width) / (full.width - from.width).coerceAtLeast(1f)).coerceIn(0f, 1f)
        Box(Modifier.fillMaxSize().graphicsLayer { alpha = near }.background(Color.Black))
        Box(
            Modifier.offset { IntOffset(rect.left.roundToInt(), rect.top.roundToInt()) }
                .size(with(density) { rect.width.toDp() }, with(density) { rect.height.toDp() })
                .clip(RoundedCornerShape(8.dp * (1f - near))),
        ) {
            image?.let { ThumbnailImage(it, o.artwork.name, ContentScale.FillBounds) }
        }
    }
}

/**
 * Artworks one at a time over the whole screen, from the one at [start]: the picked ones, or the
 * gallery's from a thumbnail spread open; swiped through, closed by its cross (pinching in doesn't
 * close it, as measured).
 */
@Composable
private fun ArtworkPreview(list: List<Artwork>, version: Int, start: Int, playing: Boolean, onClose: () -> Unit) {
    var index by remember(list, start) { mutableIntStateOf(start) }
    // a tap shows (or hides) the close button and the arrows to the other picked artworks
    var controls by remember { mutableStateOf(false) }
    val a = list.getOrNull(index) ?: return onClose()
    BackHandler(onBack = onClose)
    // the screen's pixels Preview fills
    var box by remember { mutableStateOf(IntSize.Zero) }
    Box(
        Modifier.fillMaxSize().background(Color.Black).onSizeChanged { box = it }.pointerInput(list) {
            var moved = 0f
            detectHorizontalDragGestures(
                onDragStart = { moved = 0f },
                onDragEnd = {
                    if (moved < -60f && index < list.size - 1) index++ else if (moved > 60f && index > 0) index--
                },
            ) { c, dx ->
                c.consume()
                moved += dx
            }
        }.pointerInput(Unit) { detectTapGestures { controls = !controls } },
        contentAlignment = Alignment.Center,
    ) {
        val image by produceState<ImageBitmap?>(null, a.dir.path, version) {
            value = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(a.thumbnail.path)?.asImageBitmap() }
        }
        // the artwork itself, as large as it shows: drawn whole on a thread of its own (the
        // thumbnail, 512 pixels, enlarged till then)
        val sharp by produceState<ImageBitmap?>(null, a.dir.path, version, box) {
            value = null
            if (box.width > 0 && box.height > 0) value = withContext(Dispatchers.Default) { previewPicture(a, box) }
        }
        // an animated artwork plays as its settings say, its thumbnail showing until its frames are read
        val side = androidx.compose.ui.platform.LocalConfiguration.current.let { with(androidx.compose.ui.platform.LocalDensity.current) { maxOf(it.screenWidthDp, it.screenHeightDp).dp.roundToPx() } }
        val played by produceState<PlayedFrames?>(null, a.dir.path, version) {
            value = null
            value = withContext(Dispatchers.Default) { readFrames(a.dir.path, side) }
        }
        var frame by remember(played) { mutableStateOf<ImageBitmap?>(null) }
        // (held while the app is away)
        androidx.compose.runtime.LaunchedEffect(played, playing) {
            val p = played ?: return@LaunchedEffect
            var at = 0u
            var step = 1
            while (playing) {
                frame = p.pictures.getOrNull(p.order.getOrElse(at.toInt()) { 0 })
                kotlinx.coroutines.delay(1000L / p.fps.coerceAtLeast(1))
                // round again, turned back, or (a single pass) staying on its last frame
                val next = io.github.artcraftandroid.procraft.core.animationNextStep(p.playback, p.order.size.toUInt(), at, step) ?: break
                at = next.at
                step = next.step
            }
        }
        // (the thumbnail enlarged smoothly while the artwork is drawn, not in squares)
        (frame ?: sharp ?: image)?.let { ThumbnailImage(it, a.name, ContentScale.Fit, smooth = it === image && previewLoads(a, box)) }
        androidx.compose.animation.AnimatedVisibility(controls, Modifier.fillMaxSize(), enter = androidx.compose.animation.fadeIn(), exit = androidx.compose.animation.fadeOut()) {
            Box(Modifier.fillMaxSize()) {
                // a light disc with a black cross, 41 in from the top right
                Box(
                    Modifier.align(Alignment.TopEnd).offset(x = (-41).dp + 22.dp, y = 22.dp - 22.dp).size(44.dp).clickable(onClick = onClose),
                    contentAlignment = Alignment.Center,
                ) {
                    Box(Modifier.size(23.5.dp).clip(CircleShape).background(PreviewClose), contentAlignment = Alignment.Center) {
                        Icon(PcIcons.Cross, contentDescription = tr("Close"), tint = Color.Black, modifier = Modifier.size(15.dp))
                    }
                }
                PreviewArrow(left = true, Modifier.align(Alignment.CenterStart)) { if (index > 0) index-- }
                PreviewArrow(left = false, Modifier.align(Alignment.CenterEnd)) { if (index < list.size - 1) index++ }
            }
        }
    }
}

/** The gallery thumbnail's longest side (the shared core's project.rs): an artwork shown no larger has its thumbnail to show. */
private const val THUMBNAIL_SIDE = 512u

/** The longest side [a] is drawn at for Preview filling [box] (pixels), turned as it shows. */
private fun previewSide(a: Artwork, box: IntSize): UInt {
    val (w, h) = if (a.turns % 2 != 0) a.height to a.width else a.width to a.height
    return io.github.artcraftandroid.procraft.core.previewSide(w.coerceAtLeast(1).toUInt(), h.coerceAtLeast(1).toUInt(), box.width.toUInt(), box.height.toUInt())
}

/** Whether Preview would draw [a] whole for [box]: it shows larger than its thumbnail. */
private fun previewLoads(a: Artwork, box: IntSize): Boolean = box.width > 0 && box.height > 0 && previewSide(a, box) > THUMBNAIL_SIDE

/**
 * [a] as Preview shows it filling [box] (pixels): the whole picture at a pixel of its own a screen
 * pixel, as its thumbnail is made (the shared core's `artwork_preview_png`), never larger than the
 * screen. None where its thumbnail shows as much, it plays, opening it ended the app before (it
 * isn't opened again unasked), or it can't be drawn. Slow: the artwork is opened whole, then let go.
 */
private fun previewPicture(a: Artwork, box: IntSize): ImageBitmap? {
    val dir = a.dir.path
    if (!previewLoads(a, box)) return null
    if (io.github.artcraftandroid.procraft.core.artworkPlays(dir) || io.github.artcraftandroid.procraft.core.openingEndedApp(dir)) return null
    val png = io.github.artcraftandroid.procraft.core.artworkPreviewPng(dir, previewSide(a, box)) ?: return null
    return BitmapFactory.decodeByteArray(png, 0, png.size)?.asImageBitmap()
}

/** An artwork's frames as read for Preview, and how they play. */
private class PlayedFrames(val pictures: List<ImageBitmap>, val order: List<Int>, val fps: Int, val playback: io.github.artcraftandroid.procraft.core.AnimationPlayback)

/** The most memory (bytes) an animation's frames take in Preview: past it they are smaller. */
private const val PLAYED_MOST = 256e6

/** The frames of the artwork in [dir] if it is animated, at no more than [side] pixels. Slow. */
private fun readFrames(dir: String, side: Int): PlayedFrames? {
    if (!io.github.artcraftandroid.procraft.core.artworkPlays(dir)) return null
    val s = runCatching { io.github.artcraftandroid.procraft.core.CanvasSession.open(dir) }.getOrNull() ?: return null
    try {
        if (s.modelInfo() != null) return readTurntable(s, side)
        val settings = s.animationSettings()?.takeIf { !it.pages } ?: return null
        if (!s.drawWithoutWindow()) return null
        val count = s.animationFrameCount()
        val fit = kotlin.math.sqrt(PLAYED_MOST / 4.0 / count.coerceAtLeast(1u).toDouble()).toInt()
        val pictures = (0u until count).mapNotNull { i ->
            s.animationFrame(i, false, minOf(side, fit).toUInt())?.let { t ->
                val bitmap = CanvasSpace.tag(android.graphics.Bitmap.createBitmap(t.width.toInt(), t.height.toInt(), android.graphics.Bitmap.Config.ARGB_8888))
                bitmap.copyPixelsFromBuffer(java.nio.ByteBuffer.wrap(t.rgba))
                bitmap.asImageBitmap()
            }
        }
        return PlayedFrames(pictures, s.animationPlayOrder().map { it.toInt() }, settings.fps.toInt(), settings.playback)
    } finally {
        s.destroy()
    }
}

/** A model going round, opened in [s], at no more than [side] pixels. */
private fun readTurntable(s: io.github.artcraftandroid.procraft.core.CanvasSession, side: Int): PlayedFrames? {
    if (!s.drawWithoutWindow()) return null
    val count = s.modelPreviewFrames()
    val fit = kotlin.math.sqrt(PLAYED_MOST / 4.0 / count.coerceAtLeast(1u).toDouble()).toInt()
    val pictures = (0u until count).mapNotNull { i ->
        s.modelPreviewPicture(i, minOf(side, fit).toUInt())?.let { t ->
            val bitmap = CanvasSpace.tag(android.graphics.Bitmap.createBitmap(t.width.toInt(), t.height.toInt(), android.graphics.Bitmap.Config.ARGB_8888))
            bitmap.copyPixelsFromBuffer(java.nio.ByteBuffer.wrap(t.rgba))
            bitmap.asImageBitmap()
        }
    }
    return PlayedFrames(pictures, pictures.indices.toList(), s.modelPreviewFps().toInt(), io.github.artcraftandroid.procraft.core.AnimationPlayback.LOOP)
}

private val PreviewClose get() = if (Pc.proShop && !Pc.light) Color(0xFFDFE7F1) else Color(0xFFD7D7D7)
private val PreviewArrowInk get() = if (Pc.proShop && !Pc.light) Color(0xFFB3C0D3) else Color(0xFFB4B4B4)
/** One of Preview's arrows: a 13.5 x 23.5 chevron 40 in from its side, in a 44 wide touch area. */
@Composable
private fun PreviewArrow(left: Boolean, modifier: Modifier, onClick: () -> Unit) {
    Box(
        modifier.padding(start = if (left) 18.dp else 0.dp, end = if (left) 0.dp else 18.dp).size(44.dp, 60.dp).clickable(onClick = onClick)
            .drawBehind {
                // drawn a little larger than the 13.5 x 23.5 it shows (the stroke's edges soften)
                val w = 14.5.dp.toPx()
                val h = 25.5.dp.toPx()
                val stroke = 4.dp.toPx()
                val cx = size.width / 2f
                val tip = if (left) cx - w / 2f + stroke / 2f else cx + w / 2f - stroke / 2f
                val back = if (left) cx + w / 2f - stroke / 2f else cx - w / 2f + stroke / 2f
                val top = size.height / 2f - h / 2f + stroke / 2f
                val bottom = size.height / 2f + h / 2f - stroke / 2f
                val path = androidx.compose.ui.graphics.Path().apply {
                    moveTo(back, top)
                    lineTo(tip, size.height / 2f)
                    lineTo(back, bottom)
                }
                drawPath(path, PreviewArrowInk, style = androidx.compose.ui.graphics.drawscope.Stroke(stroke, join = androidx.compose.ui.graphics.StrokeJoin.Miter))
            },
    )
}

/**
 * How a thumbnail drawn [shown] pixels wide is filtered: at 100% or more (each of its pixels a
 * point or larger) a square of its own colour, as the canvas shows them; smaller, smoothed.
 */
private fun thumbnailFilter(image: ImageBitmap, shown: Float, density: Float) =
    if (shown >= image.width * density * 0.999f) FilterQuality.None else FilterQuality.Low

/** An artwork's thumbnail fitted in its box (or filling it, by [scale]), filtered by [thumbnailFilter] (or [smooth]ly). */
@Composable
private fun ThumbnailImage(image: ImageBitmap, name: String, scale: ContentScale, smooth: Boolean = false) {
    val density = LocalDensity.current.density
    var shown by remember { mutableFloatStateOf(0f) }
    // made again when the filter changes (Image(bitmap) keeps its first)
    val filter = if (smooth) FilterQuality.Low else thumbnailFilter(image, shown, density)
    val painter = remember(image, filter) { androidx.compose.ui.graphics.painter.BitmapPainter(image, filterQuality = filter) }
    Image(
        painter,
        contentDescription = name,
        contentScale = scale,
        modifier = Modifier.fillMaxSize().onSizeChanged {
            // fitted, as wide as the box lets its height
            shown = minOf(it.width.toFloat(), it.height * image.width / image.height.coerceAtLeast(1).toFloat())
        },
    )
}

// as measured: a thumbnail's shadow dropped below it, and the rim round it
private val ThumbShadowDrop get() = if (Pc.proShop && !Pc.light) 10.dp else 5.dp
private val ThumbShadow get() = if (Pc.light) Color(0x1D000000) else if (Pc.proShop) Color(0x66000000) else Color(0x45000000)
private val ThumbRim get() = if (Pc.light) Color(0xFFBEBEBE) else if (Pc.proShop) Color(0xFF3D5578) else Color(0xFF424242)
private val ThumbCorner get() = if (Pc.proShop && !Pc.light) 16.dp else 8.dp

/** The thumbnails last decoded, by file: shown while one loads again. */
private val ThumbnailsShown = android.util.LruCache<String, ImageBitmap>(64)

/** [picture] shown as the thumbnail in file [path] until the file is read: an artwork's canvas as it was just left. */
internal fun showThumbnailMeanwhile(path: String, picture: ImageBitmap) {
    ThumbnailsShown.put(path, picture)
}

/**
 * An artwork's thumbnail, as large as fits in its cell's box, with a soft shadow; while selecting,
 * a circle at its top right ([chosen]: filled blue with a tick).
 */
@Composable
private fun Thumbnail(a: Artwork, version: Int, chosen: Boolean? = null, wash: Boolean = false, onPlaced: (androidx.compose.ui.geometry.Rect) -> Unit = {}) {
    // the last one decoded shows while it loads again (an artwork opened or closed, saved meanwhile),
    // so a canvas of another colour never flashes white
    val image by produceState(ThumbnailsShown.get(a.thumbnail.path), a.dir.path, a.modified, version) {
        val decoded = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(a.thumbnail.path)?.asImageBitmap() }
        if (decoded != null) ThumbnailsShown.put(a.thumbnail.path, decoded)
        value = decoded ?: value
    }
    val ratio = a.ratio
    val cell = LocalCell.current
    val tall = ratio <= cell.width / cell.thumb
    Box(
        Modifier.then(if (tall) Modifier.fillMaxHeight() else Modifier.fillMaxWidth())
            .aspectRatio(ratio, matchHeightConstraintsFirst = tall)
            .onGloballyPositioned { onPlaced(it.boundsInWindow()) }
            .drawBehind {
                drawIntoCanvas { canvas ->
                    val shadow = Paint().apply {
                        color = ThumbShadow
                        // a Gaussian 2 across (the blur's radius as the framework takes it)
                        asFrameworkPaint().maskFilter = BlurMaskFilter((2.dp.toPx() - 0.5f) / 0.57735f, BlurMaskFilter.Blur.NORMAL)
                    }
                    val drop = ThumbShadowDrop.toPx()
                    canvas.drawRoundRect(0f, drop, size.width, size.height + drop, ThumbCorner.toPx(), ThumbCorner.toPx(), shadow)
                }
            }
            .clip(RoundedCornerShape(ThumbCorner))
            // a picture with its background hidden shows the gallery through it (white while it loads)
            .background(if (image == null) Color.White else Pc.GalleryBackground)
            .border(1.dp, ThumbRim, RoundedCornerShape(ThumbCorner)),
    ) {
        image?.let { ThumbnailImage(it, a.name, ContentScale.FillBounds) }
        // blue while an artwork dragged over it would be stacked with it
        if (wash) Box(Modifier.matchParentSize().background(DropWash))
        // the marks fade in as Select starts, and out as it ends
        FadingValue(chosen, Motion.selectMode()) { chosen, shown ->
            Box(
                Modifier.align(Alignment.TopEnd).padding(top = 12.dp, end = 12.dp).size(14.dp).graphicsLayer { alpha = shown }.clip(CircleShape)
                    // unpicked, a thin light ring
                    .background(if (chosen) Color(0xFF0F7EFD) else Color.Transparent)
                    .then(if (chosen) Modifier else Modifier.border(1.dp, Color(0xFFCCCCCC), CircleShape)),
                contentAlignment = Alignment.Center,
            ) {
                if (chosen) Icon(PcIcons.MenuTick, contentDescription = tr("Picked"), tint = Color.White, modifier = Modifier.size(10.dp))
            }
        }
    }
}

/**
 * The new-canvas list: the screen's size first, and under it, while the system's clipboard holds a
 * picture, Clipboard (an artwork of that picture, its size); then the presets, each with its colour
 * profile and size; a preset row swiped left shows Edit and Delete. Under them, a row for each kind
 * of artwork a plugin on makes, the screen's size.
 */
@Composable
private fun NewCanvasPanel(
    modifier: Modifier,
    arrowX: Dp,
    presets: List<CanvasPreset>,
    onCustom: () -> Unit,
    onEdit: (Int) -> Unit,
    onDelete: (Int) -> Unit,
    onPick: (CanvasPreset) -> Unit,
    kinds: List<io.github.artcraftandroid.procraft.core.PluginKind> = emptyList(),
    onKind: (io.github.artcraftandroid.procraft.core.PluginKind, Int, Int) -> Unit = { _, _, _ -> },
    clipboard: io.github.artcraftandroid.procraft.canvas.CanvasViewModel.ClipboardPicture? = null,
    onClipboard: () -> Unit = {},
    onScreenSize: (Int, Int) -> Unit,
) {
    // the screen as it is turned now (2560 x 1600 in landscape, 1600 x 2560 upright)
    val root = LocalView.current.rootView
    val (sw, sh) = root.width.coerceAtLeast(1) to root.height.coerceAtLeast(1)
    // the row swiped open, if one is
    var opened by remember { mutableStateOf<Int?>(null) }
    Popover(NewCanvasWidth, arrowX, modifier, fill = Pc.LightPanel, corner = 32.dp) {
        Box(Modifier.fillMaxWidth()) {
            Text(
                tr("New canvas"),
                color = Pc.LightText,
                fontSize = 26.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(start = 23.dp, top = 21.dp, bottom = 20.dp),
            )
            // the button that makes a custom canvas
            Box(
                Modifier.align(Alignment.TopEnd).padding(top = 18.dp, end = 13.dp).size(44.dp, 34.dp).clickable(onClick = onCustom),
                contentAlignment = Alignment.Center,
            ) {
            Box(
                Modifier.size(27.dp, 16.dp).drawBehind {
                    drawRoundRect(Pc.LightText, cornerRadius = CornerRadius(4.dp.toPx()))
                    val w = 1.6.dp.toPx()
                    val c = Offset(8.dp.toPx(), size.height / 2f)
                    val arm = 3.6.dp.toPx()
                    drawLine(Pc.LightPanel, c - Offset(arm, 0f), c + Offset(arm, 0f), w, StrokeCap.Round)
                    drawLine(Pc.LightPanel, c - Offset(0f, arm), c + Offset(0f, arm), w, StrokeCap.Round)
                },
            )
            }
        }
        PresetRow(tr("Screen Size"), "$sw × ${sh}px", CanvasPreset.chip(CanvasPreset.P3), Modifier.padding(horizontal = 9.dp).height(38.dp).clip(CircleShape).background(Pc.LightRowStrong)) { onScreenSize(sw, sh) }
        // 1 under it, as tall: the picture on the clipboard, its size and profile
        if (clipboard != null) {
            PresetRow(
                tr("Clipboard"), "${clipboard.width} × ${clipboard.height}px", CanvasPreset.chip(if (clipboard.p3) CanvasPreset.P3 else CanvasPreset.SRGB),
                Modifier.padding(start = 9.dp, end = 9.dp, top = 1.dp).height(38.dp).clip(CircleShape).background(Pc.LightRowStrong),
                onClipboard,
            )
        }
        // the presets scroll past 376 tall, or past the room the panel has left after the kinds under them
        Column(
            Modifier.weight(1f, fill = false).padding(start = 9.dp, end = 9.dp, top = 9.5.dp, bottom = if (kinds.isEmpty()) 30.dp else 0.dp).heightIn(max = 376.dp).clip(RoundedCornerShape(24.dp)).background(Pc.LightRow)
                .kineticVerticalScroll(rememberScrollState()),
        ) {
            presets.forEachIndexed { i, p ->
                if (i > 0) Box(Modifier.padding(start = 16.dp).fillMaxWidth().height(1.dp).background(Pc.LightSeparator))
                PresetSwipeRow(
                    p.name, p.label, CanvasPreset.chip(p.profile), Modifier.height(if (i > 0) 44.dp else 45.dp), open = opened == i, onOpen = { opened = if (it) i else null },
                    onEdit = {
                        opened = null
                        onEdit(i)
                    },
                    onDelete = {
                        opened = null
                        onDelete(i)
                    },
                ) {
                    if (opened != null) opened = null else onPick(p)
                }
            }
        }
        // the plugins' kinds of artwork, each the screen's size
        kinds.forEachIndexed { k, kind ->
            val bottom = if (k == kinds.lastIndex) 30.dp else 0.dp
            PresetRow(
                kind.label, "$sw × ${sh}px", CanvasPreset.chip(CanvasPreset.P3),
                Modifier.padding(start = 9.dp, end = 9.dp, top = 9.5.dp, bottom = bottom).height(38.dp).clip(CircleShape).background(Pc.LightRowStrong),
            ) { onKind(kind, sw, sh) }
        }
    }
}

/**
 * What the app is, over the gallery (blurred and dimmed under it): its icon 300 across, its name,
 * its version; a round button at the top right closes it, as back does. The version held shares the
 * app's log ([onShareLog]): the gallery's way to it with no canvas open, and nothing added to see.
 */
@Composable
private fun AboutApp(onRecover: () -> Unit, onShareLog: () -> Unit, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    val context = androidx.compose.ui.platform.LocalContext.current
    val version = remember {
        runCatching {
            val info = context.packageManager.getPackageInfo(context.packageName, 0)
            "Version ${io.github.artcraftandroid.procraft.shownVersion(info.versionName)} Build ${androidx.core.content.pm.PackageInfoCompat.getLongVersionCode(info)}"
        }.getOrDefault("")
    }
    Box(Modifier.fillMaxSize().background(AboutVeil).pointerInput(Unit) { awaitEachGesture { awaitFirstDown().consume() } }) {
        // it all scrolls on a screen shorter than it (a phone on its side: Recovery and the version out of reach)
        Box(Modifier.fillMaxSize().kineticVerticalScroll(rememberScrollState())) {
        Box(Modifier.fillMaxWidth().height(AboutButtonTop + 38.dp + 24.dp)) {
        Column(Modifier.fillMaxWidth().padding(top = 95.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            // the launcher icon: its field, and its picture drawn at the adaptive icon's full size
            Box(Modifier.size(300.dp).clip(RoundedCornerShape(67.dp)).background(AboutIconField), contentAlignment = Alignment.Center) {
                androidx.compose.foundation.Image(
                    androidx.compose.ui.res.painterResource(io.github.artcraftandroid.procraft.R.drawable.procraft_mark),
                    contentDescription = null,
                    modifier = Modifier.requiredSize(300.dp),
                )
            }
            ProShopWordmark(fontSize = 64.sp, modifier = Modifier.padding(top = 12.dp))
            Text(
                version,
                color = AboutInk,
                fontSize = 13.sp,
                maxLines = 1,
                modifier = Modifier.padding(top = 14.dp).pointerInput(Unit) { detectTapGestures(onLongPress = { onShareLog() }) },
            )
        }
        Box(
            Modifier.align(Alignment.TopCenter).padding(top = AboutButtonTop).size(220.dp, 38.dp).clip(RoundedCornerShape(8.dp))
                .background(AboutButtonFill).clickable(onClick = onRecover),
            contentAlignment = Alignment.Center,
        ) {
            Text(tr("Start Gallery Recovery"), color = AboutButtonInk, fontSize = 15.sp, maxLines = 1)
        }
        // ProShop is a fork: say whose open-source work it is built on, and under what licence
        Text(
            tr("ProShop C (the C stands for Craft) is a modified version based on the official ProCraft 0.0.9-beta release. It is not an official ProCraft release.\n\nOriginal project: ProCraft by Mewtewpew, https://github.com/bearcraft-studios/procraft\nLicence: MIT OR Apache-2.0 (at your option).\n\nApp icon: a brush stroke curved into a C, made for this modified version.\n\nPhotoshop-style features were added to this modified version by reference to PhotoCraft (https://github.com/storytold/photocraft), a separate project by a different developer.\n\nChanges in this modified version: Traditional and Simplified Chinese localisation; a ProShop C interface style (with the original interface kept); a new app icon; and added features, including Photoshop-style layer effects, smart and vector layers, a pen tool, content-aware fill, a filter gallery, guides and keyboard shortcuts.\n\nThis modified version was made with AI assistance.\n\nThe full MIT and Apache-2.0 licence texts are under Licences.") + "\n\n" + tr("Added features and changes: PSD settings convert on open into editable text and layer settings, its fonts matched and selected where they are on the device (a missing font is named, with a substitute used); vertical and turned text editing; a Move button that puts the keyboard away to drag text into place; the glyph sheet shows the text's own size, spacing, leading, colour and stroke; a plump, rounded leaf on the top bar switches Lasso fill for every stroke in one tap, effect colours open the app's own smaller colour panel, and a Theme button in the gallery switches the interface style in one tap.") + " " + io.github.artcraftandroid.procraft.cloud.qtr("Opening a stack keeps the same ProShop gallery layout, with its name and the way back in the head, the new-canvas panel matches it in deep navy, and the layer-effect stroke follows a true distance field from the paint's edge.", "點開堆疊也是同樣的 ProShop 作品庫佈局，標題列有堆疊名與返回，新建畫布面板也是同樣的深藍風格，fx 描邊按眞距離場跟著畫面邊緣走。", "点开堆叠也是同样的 ProShop 作品库布局，标题栏有堆叠名与返回，新建画布面板也是同样的深蓝风格，fx 描边按真距离场跟着画面边缘走。") + " " + io.github.artcraftandroid.procraft.cloud.qtr("It now also carries the official nightly v0.0.9-beta-nightly.20261219.1 fixes for brush lag, memory and the layer panel.", "現在也帶有官方 nightly v0.0.9-beta-nightly.20261219.1 對筆刷延遲、記憶體與圖層面板的修復。", "现在也带有官方 nightly v0.0.9-beta-nightly.20261219.1 对笔刷延迟、内存与图层面板的修复。") + " " + io.github.artcraftandroid.procraft.cloud.qtr("Layers also sits on the ProShop top bar, beside the colour, with the dock entry kept.", "圖層入口也放在 ProShop 頂欄、色盤旁邊，底部 Dock 的入口保留。", "图层入口也放在 ProShop 顶栏、色盘旁边，底部 Dock 的入口保留。") + " " + io.github.artcraftandroid.procraft.cloud.qtr("Text editing works like an ordinary text field — blinking caret, long-press and mouse-drag selection, draggable handles, Cut / Copy / Paste / Select All over the choice — two fingers outside the text box move the canvas with the edit still open, tapping blank canvas cancels typing and gives the canvas its keys back, vertical Chinese punctuation stands as vertical writing has it, English words, numbers and English punctuation stand horizontal in a vertical column, and Vertical acts on the chosen letters alone, Add text stands in the bottom dock's main row, and Content-Aware Fill has a sampling area — Auto, Rectangular, or painted by hand.", "文字編輯和普通輸入框一樣——游標閃爍、長按與滑鼠拖動選字、手柄可拖、選取上方有剪下／複製／貼上／全選——雙指在文字框外能移動畫布且編輯不中斷，點擊空白處取消輸入並把快捷鍵還給畫布，豎排中文標點按豎排書寫站好，英文單詞、數字、英文標點在豎排欄裏水平正置，垂直只作用於選取的文字，「添加文字」直接放在底部工具欄主列，內容感知填充有了取樣區——自動、矩形，或自己塗。", "文字编辑和普通输入框一样——光标闪烁、长按与鼠标拖动选字、手柄可拖、选区上方有剪切／复制／粘贴／全选——双指在文字框外能移动画布且编辑不中断，点击空白处取消输入并把快捷键还给画布，竖排中文标点按竖排书写站好，英文单词、数字、英文标点在竖排栏里水平正置，垂直只作用于选中的文字，“添加文字”直接放在底部工具栏主行，内容感知填充有了采样区——自动、矩形，或自己涂。"),
            color = AboutInk,
            fontSize = 13.sp,
            lineHeight = 19.sp,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            modifier = Modifier.align(Alignment.BottomCenter).widthIn(max = 560.dp).heightIn(max = 500.dp).kineticVerticalScroll(rememberScrollState()).padding(start = 32.dp, end = 32.dp, bottom = 28.dp),
        )
        Box(
            Modifier.align(Alignment.TopEnd).padding(top = 31.dp, end = 31.5.dp).size(22.5.dp).clip(CircleShape).background(AboutClose)
                .clickable(onClick = onClose),
            contentAlignment = Alignment.Center,
        ) {
            androidx.compose.foundation.Canvas(Modifier.size(8.dp)) {
                val w = 1.8.dp.toPx()
                drawLine(AboutCloseInk, androidx.compose.ui.geometry.Offset.Zero, androidx.compose.ui.geometry.Offset(size.width, size.height), w, cap = androidx.compose.ui.graphics.StrokeCap.Round)
                drawLine(AboutCloseInk, androidx.compose.ui.geometry.Offset(size.width, 0f), androidx.compose.ui.geometry.Offset(0f, size.height), w, cap = androidx.compose.ui.graphics.StrokeCap.Round)
            }
        }
        }
        }
    }
}

// as measured: the gallery under a near-black veil, the light round close button
private val AboutVeil get() = if (Pc.proShop) Color(0xD90E1B2E) else Color(0xD90B0B0B)
private val AboutIconField = Color(0xFF122E5E)
private val AboutInk get() = if (Pc.proShop && !Pc.light) Color(0xFFC4CFDF) else Color(0xFFBDBDBD)
private val AboutClose get() = if (Pc.proShop && !Pc.light) Color(0xFFEAF0F7) else Color(0xFFE3E3E3)
private val AboutCloseInk = Color(0xFF1C1C1C)
// the button 520 under the icon's top, 220 x 38
private val AboutButtonTop = 615.dp
private val AboutButtonFill get() = if (Pc.proShop) Pc.ProCard else Color(0xFF1A1A1A)
private val AboutButtonInk get() = if (Pc.proShop && !Pc.light) Color(0xFFEAF0F7) else Color(0xFFC4C4C4)
private const val RECOVERY_SEARCH_MS = 700
private const val RECOVERY_DONE_MS = 900L
