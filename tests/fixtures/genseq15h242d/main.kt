fun main() {
    val fib = generateSequence(Pair(0, 1)) { p -> Pair(p.second, p.first + p.second) }.take(3).map { it.first }.toList()
    println(fib)
}
