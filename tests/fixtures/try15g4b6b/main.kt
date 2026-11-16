fun safe(s: String): Int {
    val r = try {
        s.length
    } catch (e: RuntimeException) {
        -1
    } finally {
        println("done")
    }
    return r
}

fun main() {
    println(safe("abcd"))
}
