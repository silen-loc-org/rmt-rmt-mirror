// `toString` of a platform `Int!` Java call or local, read as its wrapper (row 15s4i17b): kotlinc passes it
// to `String.valueOf(Object)` unchecked, so a `null` is "null" and not a NullPointerException.

fun ai(n: Int) = Integer.valueOf(n)

fun s1(p: String): String = Integer.getInteger(p).toString()

fun s2(p: String): String {
    val x = Integer.getInteger(p)
    return x.toString()
}

fun s3(n: Int): String = ai(n).toString()

fun s4(p: String): Int = Integer.getInteger(p).hashCode()

fun main() {
    System.setProperty("rmt.sweep.p", "7")
    for (p in listOf("rmt.sweep.none", "rmt.sweep.p")) {
        println(s1(p))
        println(s2(p))
        println(s4(p))
    }
    println(s3(3))
}
