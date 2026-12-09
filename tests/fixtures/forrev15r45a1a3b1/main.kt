fun g(): Long = 1L
fun main() {
    val n = 4L
    for (x in (g()..n).reversed()) print(x)
    println()
    for (x in (g()..4L).reversed()) print(x)
    println()
}
