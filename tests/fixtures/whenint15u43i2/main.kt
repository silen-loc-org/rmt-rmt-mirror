fun main() {
    val v: Any = 12
    val w = when (v) {
        is Int -> v * 2
        else -> 0
    }
    println(w)
}
