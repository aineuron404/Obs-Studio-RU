// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.port;

import static org.junit.Assert.*;

import android.content.Context;
import android.database.sqlite.SQLiteDatabase;
import androidx.test.platform.app.InstrumentationRegistry;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;

/**
 * On-device Android instrumentation tests covering all supported Bible import formats,
 * encrypted .bib fast rejection, version switching, search, LiveGraphicsManager integration,
 * and deletion protection of built-in RV1909.
 */
public class BibleDatabaseInstrumentedTest {
    private Context ctx;
    private File tmpDir;
    private final List<String> createdVersionIds = new ArrayList<>();

    private static final int[] BOOKS = {0, 0, 0, 18, 18, 18, 42, 42, 42, 44, 49, 65};
    private static final int[] CHAPS = {1, 1, 1, 23, 23, 23, 3, 3, 3, 8, 4, 21};
    private static final int[] VERSES = {1, 2, 3, 1, 2, 3, 16, 17, 18, 28, 13, 4};
    private static final String[] TEXTS = {
        "En el principio creó Dios los cielos y la tierra.",
        "Y la tierra estaba desordenada y vacía.",
        "Y dijo Dios: Sea la luz; y fue la luz.",
        "Jehová es mi pastor; nada me faltará.",
        "En lugares de delicados pastos me hará descansar.",
        "Confortará mi alma; me guiará por sendas de justicia.",
        "Porque de tal manera amó Dios al mundo, que ha dado a su Hijo unigénito.",
        "Porque no envió Dios a su Hijo al mundo para condenar al mundo.",
        "El que en él cree, no es condenado.",
        "A los que aman a Dios, todas las cosas les ayudan a bien.",
        "Todo lo puedo en Cristo que me fortalece.",
        "Enjugará Dios toda lágrima de los ojos de ellos."
    };
    private static final String[] BOOK_ES = {
        "Génesis", "Génesis", "Génesis", "Salmos", "Salmos", "Salmos",
        "Juan", "Juan", "Juan", "Romanos", "Filipenses", "Apocalipsis"
    };
    private static final String[] BOOK_USFM = {
        "GEN", "GEN", "GEN", "PSA", "PSA", "PSA",
        "JHN", "JHN", "JHN", "ROM", "PHP", "REV"
    };
    private static final String[] BOOK_OSIS = {
        "Gen", "Gen", "Gen", "Ps", "Ps", "Ps",
        "John", "John", "John", "Rom", "Phil", "Rev"
    };
    private static final int[] BOOK_MYB = {
        10, 10, 10, 230, 230, 230, 500, 500, 500, 520, 570, 730
    };

    @Before
    public void setUp() {
        ctx = InstrumentationRegistry.getInstrumentation().getTargetContext();
        tmpDir = new File(ctx.getCacheDir(), "bible_test_" + System.nanoTime());
        assertTrue(tmpDir.mkdirs());
        BibleDatabase.setActiveVersion(ctx, BibleDatabase.BUILTIN_ID);
    }

    @After
    public void tearDown() {
        for (String id : createdVersionIds) {
            BibleDatabase.deleteVersion(ctx, id);
        }
        createdVersionIds.clear();
        BibleDatabase.setActiveVersion(ctx, BibleDatabase.BUILTIN_ID);
        deleteRecursive(tmpDir);
    }

    private void deleteRecursive(File f) {
        if (f == null || !f.exists()) return;
        if (f.isDirectory()) {
            File[] kids = f.listFiles();
            if (kids != null) for (File k : kids) deleteRecursive(k);
        }
        f.delete();
    }

    private File writeBytes(String name, byte[] data) throws Exception {
        File f = new File(tmpDir, name);
        try (FileOutputStream fos = new FileOutputStream(f)) {
            fos.write(data);
        }
        return f;
    }

    private void assertImportWorks(File file, String expectedAbbr, String expectedPrefix) {
        BibleDatabase.ImportResult r = BibleDatabase.importBible(ctx, file.getAbsolutePath(), "", "");
        assertTrue("Import failed for " + file.getName() + ": " + r.message, r.ok);
        createdVersionIds.add(r.id);
        assertEquals("Unexpected verse count for " + file.getName(), 12, r.verseCount);
        if (expectedAbbr != null && !expectedAbbr.isEmpty()) {
            assertEquals("Abbr mismatch for " + file.getName(), expectedAbbr, r.abbr);
        }
        String jn316 = BibleDatabase.getRangeText(ctx, 42, 3, 16, 16);
        assertTrue("John 3:16 mismatch for " + file.getName() + ": " + jn316,
            jn316.contains(expectedPrefix) && jn316.contains("amó Dios al mundo"));
        String rev214 = BibleDatabase.getRangeText(ctx, 65, 21, 4, 4);
        assertTrue("Rev 21:4 accent mismatch for " + file.getName() + ": " + rev214,
            rev214.contains("lágrima"));
    }

    @Test
    public void test01_builtinRv1909AndDeleteProtection() {
        BibleDatabase.setActiveVersion(ctx, BibleDatabase.BUILTIN_ID);
        String jn = BibleDatabase.getRangeText(ctx, 42, 3, 16, 16);
        assertTrue("RV1909 John 3:16 missing: " + jn, jn.toLowerCase().contains("amó dios al mundo"));
        assertFalse("Built-in RV1909 must never be deletable",
            BibleDatabase.deleteVersion(ctx, BibleDatabase.BUILTIN_ID));
    }

    @Test
    public void test02_openSongXmmAndOpenBibXml() throws Exception {
        StringBuilder sb = new StringBuilder();
        sb.append("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<bible name=\"Reina-Valera 1960\" abbr=\"RVR60\">\n");
        int lastB = -1, lastC = -1;
        for (int i = 0; i < BOOKS.length; ++i) {
            if (BOOKS[i] != lastB) {
                if (lastC != -1) sb.append("</c>");
                if (lastB != -1) sb.append("</b>");
                sb.append("<b n=\"").append(BOOK_ES[i]).append("\">");
                lastB = BOOKS[i]; lastC = -1;
            }
            if (CHAPS[i] != lastC) {
                if (lastC != -1) sb.append("</c>");
                sb.append("<c n=\"").append(CHAPS[i]).append("\">");
                lastC = CHAPS[i];
            }
            sb.append("<v n=\"").append(VERSES[i]).append("\">[OS] ").append(TEXTS[i]).append("</v>");
        }
        sb.append("</c></b></bible>");
        File xmm = writeBytes("rvr60_opensong.xmm", sb.toString().getBytes(StandardCharsets.UTF_8));
        assertImportWorks(xmm, "RVR60", "[OS]");

        // Same unencrypted XML saved with .bib extension must also import cleanly
        File openBib = writeBytes("rvr60_open.bib", sb.toString().getBytes(StandardCharsets.UTF_8));
        assertImportWorks(openBib, "RVR60", "[OS]");
    }

    @Test
    public void test03_zefaniaXmlWindows1252Encoding() throws Exception {
        StringBuilder sb = new StringBuilder();
        sb.append("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<XMLBIBLE biblename=\"Nueva Versión Internacional\" abbr=\"NVI\">\n");
        int lastB = -1, lastC = -1;
        for (int i = 0; i < BOOKS.length; ++i) {
            if (BOOKS[i] != lastB) {
                if (lastC != -1) sb.append("</CHAPTER>");
                if (lastB != -1) sb.append("</BIBLEBOOK>");
                sb.append("<BIBLEBOOK bnumber=\"").append(BOOKS[i] + 1).append("\">");
                lastB = BOOKS[i]; lastC = -1;
            }
            if (CHAPS[i] != lastC) {
                if (lastC != -1) sb.append("</CHAPTER>");
                sb.append("<CHAPTER cnumber=\"").append(CHAPS[i]).append("\">");
                lastC = CHAPS[i];
            }
            sb.append("<VERS vnumber=\"").append(VERSES[i]).append("\">[NVI] ").append(TEXTS[i]).append("</VERS>");
        }
        sb.append("</CHAPTER></BIBLEBOOK></XMLBIBLE>");
        Charset cp1252 = Charset.forName("windows-1252");
        File f = writeBytes("nvi_zefania.xml", sb.toString().getBytes(cp1252));
        assertImportWorks(f, "NVI", "[NVI]");
    }

    @Test
    public void test04_osisMilestonesAndFootnoteStripping() throws Exception {
        StringBuilder sb = new StringBuilder();
        sb.append("<?xml version=\"1.0\" encoding=\"UTF-8\"?><osis><osisText><header><work>");
        sb.append("<title>Nueva Traducción Viviente</title><identifier>NTV</identifier></work></header>");
        for (int i = 0; i < BOOKS.length; ++i) {
            String oid = BOOK_OSIS[i] + "." + CHAPS[i] + "." + VERSES[i];
            sb.append("<verse osisID=\"").append(oid).append("\" sID=\"").append(oid).append("\"/>");
            sb.append("[NTV] ").append(TEXTS[i]).append("<note>Nota ignorada</note>");
            sb.append("<verse eID=\"").append(oid).append("\"/>\n");
        }
        sb.append("</osisText></osis>");
        File f = writeBytes("ntv_osis.xml", sb.toString().getBytes(StandardCharsets.UTF_8));
        assertImportWorks(f, "NTV", "[NTV]");
        assertFalse("Footnote must be stripped",
            BibleDatabase.getRangeText(ctx, 42, 3, 16, 16).contains("Nota ignorada"));
    }

    @Test
    public void test05_freeShowJsonAndVideoPsalmVpc() throws Exception {
        // FreeShow .fsb (uses "value" key)
        JSONObject fsb = new JSONObject();
        fsb.put("name", "La Biblia de las Américas");
        fsb.put("abbreviation", "LBLA");
        JSONArray booksArr = new JSONArray();
        for (int i = 0; i < BOOKS.length; ++i) {
            JSONObject bk = new JSONObject();
            bk.put("number", BOOKS[i] + 1);
            bk.put("name", BOOK_ES[i]);
            JSONArray chArr = new JSONArray();
            JSONObject ch = new JSONObject();
            ch.put("number", CHAPS[i]);
            JSONArray vsArr = new JSONArray();
            JSONObject v = new JSONObject();
            v.put("number", VERSES[i]);
            v.put("value", "[LBLA] " + TEXTS[i]);
            vsArr.put(v);
            ch.put("verses", vsArr);
            chArr.put(ch);
            bk.put("chapters", chArr);
            booksArr.put(bk);
        }
        fsb.put("books", booksArr);
        File fsbFile = writeBytes("lbla_freeshow.fsb", fsb.toString().getBytes(StandardCharsets.UTF_8));
        assertImportWorks(fsbFile, "LBLA", "[LBLA]");

        // VideoPsalm .vpc (ZIP with UTF-16LE BOM + PascalCase + trailing commas!)
        StringBuilder vp = new StringBuilder();
        vp.append("{\n  \"Text\": \"Dios Habla Hoy\",\n  \"Abbreviation\": \"DHH\",\n  \"Books\": [\n");
        for (int i = 0; i < BOOKS.length; ++i) {
            vp.append("    {\"ID\": ").append(BOOKS[i] + 1).append(", \"Text\": \"").append(BOOK_ES[i])
              .append("\", \"Chapters\": [{\"ID\": ").append(CHAPS[i])
              .append(", \"Verses\": [{\"ID\": ").append(VERSES[i])
              .append(", \"Text\": \"[DHH] ").append(TEXTS[i]).append("\"},],},],},\n");
        }
        vp.append("  ],\n}\n");
        File vpc = new File(tmpDir, "dhh_videopsalm.vpc");
        try (ZipOutputStream zos = new ZipOutputStream(new FileOutputStream(vpc))) {
            zos.putNextEntry(new ZipEntry("DHH.json"));
            zos.write(new byte[]{(byte) 0xFF, (byte) 0xFE});
            zos.write(vp.toString().getBytes(StandardCharsets.UTF_16LE));
            zos.closeEntry();
        }
        assertImportWorks(vpc, "DHH", "[DHH]");
    }

    @Test
    public void test06_sqliteMyBibleESwordAndOpenLp() throws Exception {
        // 1. MyBible SQLite
        File myb = new File(tmpDir, "test_mybible.sqlite");
        SQLiteDatabase db = SQLiteDatabase.openOrCreateDatabase(myb, null);
        db.execSQL("CREATE TABLE info (name TEXT, value TEXT)");
        db.execSQL("CREATE TABLE verses (book_number INT, chapter INT, verse INT, text TEXT)");
        db.execSQL("INSERT INTO info VALUES ('description','MyBible Español'),('abbreviation','MYB')");
        for (int i = 0; i < BOOKS.length; ++i) {
            db.execSQL("INSERT INTO verses VALUES (?,?,?,?)", new Object[]{BOOK_MYB[i], CHAPS[i], VERSES[i], "[MYB] " + TEXTS[i]});
        }
        db.close();
        assertImportWorks(myb, "MYB", "[MYB]");

        // 2. e-Sword .bbli with RTF & Strong tags
        File esw = new File(tmpDir, "test_esword.bbli");
        db = SQLiteDatabase.openOrCreateDatabase(esw, null);
        db.execSQL("CREATE TABLE Details (Title TEXT, Abbreviation TEXT, Description TEXT)");
        db.execSQL("CREATE TABLE Bible (Book INT, Chapter INT, Verse INT, Scripture TEXT)");
        db.execSQL("INSERT INTO Details VALUES ('e-Sword Español','ESW','Test')");
        for (int i = 0; i < BOOKS.length; ++i) {
            db.execSQL("INSERT INTO Bible VALUES (?,?,?,?)",
                new Object[]{BOOKS[i] + 1, CHAPS[i], VERSES[i], "\\cf15 [ESW] " + TEXTS[i] + " <WG2316><RF>Nota<Rf>"});
        }
        db.close();
        assertImportWorks(esw, "ESW", "[ESW]");
        String eswJn = BibleDatabase.getRangeText(ctx, 42, 3, 16, 16);
        assertFalse("RTF/Strong tags must be stripped: " + eswJn, eswJn.contains("\\cf15") || eswJn.contains("WG2316"));

        // 3. OpenLP SQLite (relational book + verse + metadata)
        File olp = new File(tmpDir, "test_openlp.sqlite");
        db = SQLiteDatabase.openOrCreateDatabase(olp, null);
        db.execSQL("CREATE TABLE metadata (key TEXT, value TEXT)");
        db.execSQL("CREATE TABLE book (id INT, book_reference_id INT, name TEXT)");
        db.execSQL("CREATE TABLE verse (id INT, book_id INT, chapter INT, verse INT, text TEXT)");
        db.execSQL("INSERT INTO metadata VALUES ('name','OpenLP Test'),('abbreviation','OLP')");
        for (int i = 0; i < BOOKS.length; ++i) {
            db.execSQL("INSERT OR IGNORE INTO book VALUES (?,?,?)", new Object[]{100 + BOOKS[i], BOOKS[i] + 1, BOOK_ES[i]});
            db.execSQL("INSERT INTO verse VALUES (?,?,?,?,?)", new Object[]{i + 1, 100 + BOOKS[i], CHAPS[i], VERSES[i], "[OLP] " + TEXTS[i]});
        }
        db.close();
        assertImportWorks(olp, "OLP", "[OLP]");
    }

    @Test
    public void test07_multiBookUsfmZipTheWordAndDelimitedText() throws Exception {
        // 1. Multi-book USFM ZIP
        File zip = new File(tmpDir, "ebible_usfm.zip");
        try (ZipOutputStream zos = new ZipOutputStream(new FileOutputStream(zip))) {
            int[] uniqueBooks = {0, 18, 42, 44, 49, 65};
            for (int b : uniqueBooks) {
                String code = "";
                StringBuilder usfm = new StringBuilder();
                int lastC = -1;
                for (int i = 0; i < BOOKS.length; ++i) {
                    if (BOOKS[i] != b) continue;
                    if (code.isEmpty()) {
                        code = BOOK_USFM[i];
                        usfm.append("\\id ").append(code).append(" Test\n");
                    }
                    if (CHAPS[i] != lastC) {
                        usfm.append("\\c ").append(CHAPS[i]).append("\n\\p\n");
                        lastC = CHAPS[i];
                    }
                    usfm.append("\\v ").append(VERSES[i]).append(" [USFM] ").append(TEXTS[i]).append(" \\f + nota\\f*\n");
                }
                zos.putNextEntry(new ZipEntry(String.format("%02d%s.usfm", b + 1, code)));
                zos.write(usfm.toString().getBytes(StandardCharsets.UTF_8));
                zos.closeEntry();
            }
        }
        assertImportWorks(zip, "", "[USFM]");

        // 2. TheWord .nt (7,957 NT lines + metadata)
        StringBuilder tw = new StringBuilder();
        for (int i = 0; i < 7957; ++i) {
            tw.append("[TW] Versículo NT ").append(i + 1).append(" <RF>nota<Rf>\n");
        }
        tw.append("title=TheWord NT Prueba\nshort.title=TWNT\n");
        File ntFile = writeBytes("prueba.nt", tw.toString().getBytes(StandardCharsets.UTF_8));
        BibleDatabase.ImportResult twRes = BibleDatabase.importBible(ctx, ntFile.getAbsolutePath(), "", "");
        assertTrue("TheWord .nt import failed: " + twRes.message, twRes.ok);
        createdVersionIds.add(twRes.id);
        assertEquals(7957, twRes.verseCount);
        assertEquals("TWNT", twRes.abbr);
        String mt11 = BibleDatabase.getRangeText(ctx, 39, 1, 1, 1);
        assertTrue("Matthew 1:1 mismatch: " + mt11, mt11.startsWith("[TW] Versículo NT 1"));
        assertFalse("TheWord footnote must be stripped", mt11.contains("nota"));

        // 3. Semicolon CSV & Pipe TXT
        StringBuilder csv = new StringBuilder();
        StringBuilder pipe = new StringBuilder();
        for (int i = 0; i < BOOKS.length; ++i) {
            csv.append(BOOK_ES[i]).append(';').append(CHAPS[i]).append(';').append(VERSES[i]).append(";\"[CSV] ").append(TEXTS[i]).append("\"\n");
            pipe.append(BOOK_USFM[i]).append('|').append(CHAPS[i]).append('|').append(VERSES[i]).append("|[PIPE] ").append(TEXTS[i]).append('\n');
        }
        assertImportWorks(writeBytes("spanish_excel.csv", csv.toString().getBytes(StandardCharsets.UTF_8)), "", "[CSV]");
        assertImportWorks(writeBytes("pipe_format.txt", pipe.toString().getBytes(StandardCharsets.UTF_8)), "", "[PIPE]");
    }

    @Test
    public void test08_encryptedBibFastRejectionAndLiveGraphicsFlow() throws Exception {
        // Simulate 1.4 MB AES-encrypted .bib file (like Holyrics es_rv.bib)
        byte[] encrypted = new byte[1418960];
        new SecureRandom().nextBytes(encrypted);
        File encBib = writeBytes("7720a28e6f44_es_rv.bib", encrypted);

        long t0 = System.nanoTime();
        BibleDatabase.ImportResult encRes = BibleDatabase.importBible(ctx, encBib.getAbsolutePath(), "", "");
        long elapsedMs = (System.nanoTime() - t0) / 1_000_000L;
        assertFalse("Encrypted .bib must fail cleanly", encRes.ok);
        assertTrue("Encrypted .bib rejection took too long: " + elapsedMs + " ms", elapsedMs < 500);
        assertTrue("Error message must explain encrypted format: " + encRes.message,
            encRes.message.toLowerCase().contains("cifrado"));

        // Verify LiveGraphicsManager action flow end-to-end (import -> switch -> search -> delete)
        StringBuilder tsv = new StringBuilder();
        for (int i = 0; i < BOOKS.length; ++i) {
            tsv.append(BOOKS[i]).append('\t').append(CHAPS[i]).append('\t').append(VERSES[i]).append("\t[GFX] ").append(TEXTS[i]).append('\n');
        }
        File tsvFile = writeBytes("gfx_flow.tsv", tsv.toString().getBytes(StandardCharsets.UTF_8));

        JSONObject impReq = new JSONObject();
        impReq.put("action", "bb_import");
        impReq.put("path", tsvFile.getAbsolutePath());
        impReq.put("name", "Biblia Flujo Vivo");
        impReq.put("abbr", "BFV");
        JSONObject impResp = new JSONObject(LiveGraphicsManager.executeActionJson(ctx, impReq.toString()));
        assertTrue("LiveGraphics bb_import failed: " + impResp, impResp.optBoolean("ok"));
        String newId = impResp.getJSONObject("importResult").getString("id");
        createdVersionIds.add(newId);

        JSONObject bbState = impResp.getJSONObject("graphics").getJSONObject("bible");
        assertEquals(newId, bbState.getString("version"));
        assertEquals("BFV", bbState.getString("versionAbbr"));
        assertTrue("versions list must include imported version", bbState.getJSONArray("versions").length() >= 2);

        // Search in active imported version
        JSONArray searchHits = new JSONArray(LiveGraphicsManager.searchBibleJson(ctx, "fortalece"));
        assertTrue("Search in imported version should find Phil 4:13", searchHits.length() >= 1);
        assertTrue(searchHits.getJSONObject(0).getString("text").contains("[GFX]"));

        // Delete via LiveGraphicsManager action and verify fallback to RV1909
        JSONObject delReq = new JSONObject();
        delReq.put("action", "bb_delete_version");
        delReq.put("version", newId);
        JSONObject delResp = new JSONObject(LiveGraphicsManager.executeActionJson(ctx, delReq.toString()));
        assertTrue(delResp.optBoolean("ok"));
        createdVersionIds.remove(newId);
        assertEquals(BibleDatabase.BUILTIN_ID,
            delResp.getJSONObject("graphics").getJSONObject("bible").getString("version"));
    }

    @Test
    public void test09_deuterocanonical73BooksAndDeviceDiagnostics() throws Exception {
        // Catholic 73-book XML Bible including all 7 deuterocanonical books
        String xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
            + "<bible name=\"Biblia Católica 73 Libros\" abbr=\"BJ73\">\n"
            + "  <b n=\"Génesis\"><c n=\"1\"><v n=\"1\">En el principio creó Dios.</v></c></b>\n"
            + "  <b n=\"Tobías\"><c n=\"1\"><v n=\"1\">Libro de la historia de Tobías.</v></c></b>\n"
            + "  <b n=\"Judit\"><c n=\"1\"><v n=\"1\">Año doce del reinado de Nabucodonosor.</v></c></b>\n"
            + "  <b n=\"1 Macabeos\"><c n=\"1\"><v n=\"1\">Después de derrotar Alejandro de Macedonia.</v></c></b>\n"
            + "  <b n=\"2 Macabeos\"><c n=\"1\"><v n=\"1\">A los hermanos judíos de Egipto.</v></c></b>\n"
            + "  <b n=\"Sabiduría\"><c n=\"1\"><v n=\"1\">Amad la justicia los que gobernáis la tierra.</v></c></b>\n"
            + "  <b n=\"Eclesiástico\"><c n=\"1\"><v n=\"1\">Toda sabiduría viene del Señor.</v></c></b>\n"
            + "  <b n=\"Baruc\"><c n=\"1\"><v n=\"1\">Estas son las palabras del libro que escribió Baruc.</v></c></b>\n"
            + "  <b n=\"Juan\"><c n=\"3\"><v n=\"16\">Tanto amó Dios al mundo.</v></c></b>\n"
            + "  <b n=\"Apocalipsis\"><c n=\"21\"><v n=\"4\">Enjugará toda lágrima.</v></c></b>\n"
            + "</bible>\n";
        File f = writeBytes("catolica_73.xmm", xml.getBytes(StandardCharsets.UTF_8));
        BibleDatabase.ImportResult r = BibleDatabase.importBible(ctx, f.getAbsolutePath(), "", "");
        assertTrue("73-book import failed: " + r.message, r.ok);
        createdVersionIds.add(r.id);
        assertEquals(10, r.verseCount);
        assertTrue("Expected deuterocanonical books detected", BibleDatabase.hasDeuterocanonical(ctx));
        assertEquals(73, BibleDatabase.getActiveBookNames(ctx).length);
        assertTrue(BibleDatabase.getRangeText(ctx, 66, 1, 1, 1).contains("Tobías"));
        assertTrue(BibleDatabase.getRangeText(ctx, 70, 1, 1, 1).contains("Amad la justicia"));
        assertTrue(BibleDatabase.getRangeText(ctx, 72, 1, 1, 1).contains("Baruc"));

        // Verify DeviceDiagnostics hardware MediaCodec, RAM, Replay budget, network, and runtimes
        JSONObject diag = new JSONObject(DeviceDiagnostics.getDiagnosticsJson(ctx));
        assertTrue("RAM total must be positive", diag.getLong("ramTotalMb") > 512);
        int budget = diag.getInt("replayBudgetMb");
        assertTrue("Replay budget out of range: " + budget, budget >= 64 && budget <= 256);
        JSONArray codecs = diag.getJSONArray("codecs");
        assertTrue("Expected codec probes", codecs.length() >= 4);
        assertTrue("H.264 encoder must be supported on Android", codecs.getJSONObject(0).getBoolean("supported"));
        assertNotNull(diag.getJSONObject("network"));
        assertNotNull(diag.getJSONObject("audio"));
        assertNotNull(diag.getJSONObject("runtimes"));
        assertNotNull(diag.getJSONArray("omtMdnsSources"));
    }
}
