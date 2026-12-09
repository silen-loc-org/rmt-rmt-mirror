// A platform `Int!`/`Long!` Java call as the receiver of an operator, a comparison or a conversion is read with
// its wrapper's accessor and no check (row 15r35aq17). Run with a set property (non-null) and an unset one (null).

fun r1(p: String): Int = Integer.getInteger(p) + 1
fun r2(p: String): Int = 1 + Integer.getInteger(p)
fun r3(p: String): Int = Integer.getInteger(p) + Integer.getInteger("rmt.sweep.none")
fun r4(p: String): Int = Integer.getInteger(p) * 2
fun r5(p: String): Int = -Integer.getInteger(p)
fun r6(p: String): Boolean = Integer.getInteger(p) > 2
fun r7(p: String): Double = Integer.getInteger(p).toDouble()
fun r8(p: String): Int = Integer.getInteger(p).compareTo(2)
fun r9(p: String): Long = java.lang.Long.getLong(p) + 1L
fun r10(p: String): Long = -java.lang.Long.getLong(p)
fun r11(p: String): Boolean = java.lang.Long.getLong(p) < 4L

fun main() {
    System.setProperty("rmt.sweep.p", "5")
    for (p in listOf("rmt.sweep.none", "rmt.sweep.p")) {
        try { println(r1(p)) } catch (e: NullPointerException) { println("npe r1") }
        try { println(r2(p)) } catch (e: NullPointerException) { println("npe r2") }
        try { println(r3(p)) } catch (e: NullPointerException) { println("npe r3") }
        try { println(r4(p)) } catch (e: NullPointerException) { println("npe r4") }
        try { println(r5(p)) } catch (e: NullPointerException) { println("npe r5") }
        try { println(r6(p)) } catch (e: NullPointerException) { println("npe r6") }
        try { println(r7(p)) } catch (e: NullPointerException) { println("npe r7") }
        try { println(r8(p)) } catch (e: NullPointerException) { println("npe r8") }
        try { println(r9(p)) } catch (e: NullPointerException) { println("npe r9") }
        try { println(r10(p)) } catch (e: NullPointerException) { println("npe r10") }
        try { println(r11(p)) } catch (e: NullPointerException) { println("npe r11") }
    }
}
