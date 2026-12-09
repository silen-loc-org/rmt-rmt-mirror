fun reversed(n: Int) {
    for (i in (0 until n).reversed()) print(i)
}

fun valueRange(n: Int) {
    val r = 0..n
    for (i in r) print(i)
}

fun main() {
    reversed(3)
    valueRange(2)
}
