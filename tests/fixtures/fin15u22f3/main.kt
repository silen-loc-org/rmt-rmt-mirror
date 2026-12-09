fun k(s: String): Int {
    try {
        return s.toInt()
    } catch (e: NumberFormatException) {
        println("bad")
        return -1
    } finally {
        println("fin")
    }
}

fun main() {
    println(k("4"))
    println(k("x"))
}
