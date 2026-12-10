// Row 15u36ac2: the `z27` shape (`acc[i] = acc.getOrElse(i - 1) { 1L } * 5L`) in a loop, and with a constant operand
// after it. Runs with the same output as kotlinc.
fun main() {
    val acc = LongArray(4)
    for (i in 0 until 4) {
        acc[i] = acc.getOrElse(i - 1) { 1L } * 5L
    }
    println(acc.toList())
    val k = 2
    acc[k] = acc.getOrElse(k - 1) { 2L } * 3L
    println(acc.toList())
}
