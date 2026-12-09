fun main() {
    val x = 3
    val r = when {
        x < 0 -> "neg"
        x == 0 -> "zero"
        else -> "pos"
    }
    println(r)
}
