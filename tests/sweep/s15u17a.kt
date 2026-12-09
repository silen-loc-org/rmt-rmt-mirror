fun main() {
    val xs = listOf(1, 2, 3)
    println(xs.reduce { a, b -> a * b })
    println(xs.reduceOrNull { a, b -> a + b })
    println(xs.runningReduce { a, b -> a * 10 + b })
    println(xs.reduceIndexed { i, a, b -> a + b * i })
}
