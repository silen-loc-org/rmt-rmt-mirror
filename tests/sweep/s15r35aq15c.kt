// Null tests on platform `Int!`/`Long!` locals and Java call results (row 15r35aq15c), run with a set
// property (non-null) and an unset one (null).

fun e1(p: String): Int {
    val x = Integer.getInteger(p)
    return if (x == null) 1 else 2
}

fun e2(p: String): Int {
    val x = Integer.getInteger(p)
    return if (x != null) 1 else 2
}

fun e3(p: String): Int {
    val x = Integer.getInteger(p)
    return if (x === null) 1 else 2
}

fun e4(p: String): Int {
    val x = Integer.getInteger(p)
    return if (x !== null) 1 else 2
}

fun e5(p: String): Int {
    val x = Integer.getInteger(p)
    return if (null == x) 1 else 2
}

fun e6(p: String): Int {
    val x = Integer.getInteger(p)
    return if (null != x) 1 else 2
}

fun e7(p: String): Int = if (Integer.getInteger(p) == null) 1 else 2

fun e8(p: String): Int = if (Integer.getInteger(p) != null) 1 else 2

fun e9(p: String): Int {
    val x = Integer.getInteger(p)
    val b = x == null
    return if (b) 1 else 2
}

fun e10(p: String): Int {
    val x = java.lang.Long.getLong(p)
    return if (x == null) 1 else 2
}

fun e11(p: String): Int {
    val x = Integer.getInteger(p)
    if (x == null) return 5
    return 6
}

fun e12(p: String): Int {
    var x = Integer.getInteger(p)
    return if (x == null) 1 else 2
}

fun e13(p: String): Int {
    val x = Integer.getInteger(p)
    println(x == null)
    return 0
}

fun e14(p: String): Int {
    println(Integer.getInteger(p) == null)
    return 0
}

fun e15(p: String): Int {
    val x = Integer.getInteger(p)
    return if (x == null || x > 0) 1 else 2
}

fun e16(p: String): Int {
    val x = Integer.getInteger(p)
    val y = x
    return if (y == null) 1 else 2
}

fun e17(p: String): Int {
    val x: Int? = Integer.getInteger(p)
    return if (x == null) 1 else 2
}

fun e18(p: String): Int {
    return if (Integer.getInteger(p) != null && Integer.getInteger("rmt.sweep.none") == null) 1 else 2
}

fun e19(p: String): Int {
    val x = Integer.getInteger(p)
    return if (x != null) x + 1 else 0
}

fun e20(p: String): Int {
    val x = Integer.getInteger(p)
    return if (x == null) 1 else x
}

fun main() {
    System.setProperty("rmt.sweep.p", "5")
    for (p in listOf("rmt.sweep.none", "rmt.sweep.p")) {
        println(e1(p)); println(e2(p)); println(e3(p)); println(e4(p)); println(e5(p)); println(e6(p))
        println(e7(p)); println(e8(p)); println(e9(p)); println(e10(p)); println(e11(p)); println(e12(p))
        println(e13(p)); println(e14(p)); println(e15(p)); println(e16(p)); println(e17(p)); println(e18(p))
        println(e19(p)); println(e20(p))
    }
}
