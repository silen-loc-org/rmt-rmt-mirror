fun main() {
    val x = 3
    println(when (x) {
        1, 2 -> "low"
        in 3..5 -> "mid"
        else -> "high"
    })
}
