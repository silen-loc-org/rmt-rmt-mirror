fun main() {
    val xs = listOf(1, 2, 3)
    println(xs.runningReduce { a, b -> a * 10 + b })
    println(xs.reduceIndexed { i, a, b -> a + b * i })
}
