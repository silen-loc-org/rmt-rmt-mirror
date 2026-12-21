fun wrapped() {
    System.setProperty("rmt.s", "2")
    val p = Integer.getInteger("rmt.s")
    println(p < 3L)
    println(p <= 3L)
    println(p > 1L)
    println(3L < p)
    println(p < 3.0)
    println(p >= 1.5f)
    println(3.0 < p)
    println(p < 3)
    val missing = Integer.getInteger("rmt.nope")
    try {
        println(missing < 3L)
    } catch (e: NullPointerException) {
        println("npe " + e.message)
    }
    try {
        println(3.0f > missing)
    } catch (e: NullPointerException) {
        println("npe " + e.message)
    }
}

fun main() {
    wrapped()
}
