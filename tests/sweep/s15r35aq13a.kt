// A `when` over a platform `Int!` local or Java call with constant checks (row 15r35aq13a), run with a set
// property (non-null) and an unset one (null, which takes the `else` branch).

fun ai(n: Int) = Integer.valueOf(n)

fun w1(n: Int): Int {
    val x = ai(n)
    return when (x) { 1 -> 10; else -> 20 }
}

fun w2(n: Int): Int {
    val x = ai(n)
    return when (x) { 1 -> 10; 2 -> 30; else -> 20 }
}

fun w3(p: String): Int = when (Integer.getInteger(p)) { 1 -> 10; else -> 20 }

fun w4(p: String): Int {
    val x = Integer.getInteger(p)
    return when (x) { 1 -> 10; else -> 20 }
}

fun w5(p: String): Int {
    val x = Integer.getInteger(p)
    return when (x) { 1 -> 10; 2 -> 30; else -> 20 }
}

fun w6(p: String): Long {
    val x = java.lang.Long.getLong(p)
    return when (x) { 1L -> 10L; 2L -> 30L; else -> 20L }
}

fun main() {
    System.setProperty("rmt.sweep.p", "2")
    for (p in listOf("rmt.sweep.none", "rmt.sweep.p")) {
        println(w1(1)); println(w1(2)); println(w2(1)); println(w2(2))
        println(w3(p)); println(w4(p)); println(w5(p)); println(w6(p))
    }
}
