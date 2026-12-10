// Comparator lambdas over boxed type parameters: the parameters are the wrappers (`Integer`, `Long`) in the lambda's method.
fun main() {
    val cmp = Comparator<Int> { a, b -> if (a > b) 1 else -1 }
    println(listOf(1, 5, 3).sortedWith(cmp))
    val c2 = Comparator<Long> { a, b -> 0 }
    println(c2.compare(1L, 2L))
    val n = Comparator<Int?> { a, b -> 0 }
    println(n.compare(1, 2))
}
